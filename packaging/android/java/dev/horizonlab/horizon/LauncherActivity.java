package dev.horizonlab.horizon;

import android.app.Activity;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.os.Handler;
import android.os.SystemClock;
import android.view.KeyEvent;
import android.view.WindowManager;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.widget.FrameLayout;

/**
 * The launcher: the mock's screen (docs/0.4.9-mockup) in a WebView, loading
 * file:///android_asset/launcher/index.html. Everything the page does for real goes through
 * {@link HorizonBridge} (the page's `Horizon` object); the page draws itself.
 *
 * The first-run download stays native (android_setup.rs): while it runs, this activity polls
 * its status and pushes the progress into the page (HorizonUI.setup).
 */
public class LauncherActivity extends Activity {
    static final int SIGN_IN = 9;
    static final int PICK_FILE = 11;
    static final int ALL_FILES = 12;
    static final int PICK_FOLDER = 13;

    private WebView web;
    private ValueCallback<Uri[]> pending;
    private final Handler handler = new Handler();
    private HorizonBridge bridge;
    private long lastStatus = -1;
    private boolean waitingAllFiles;
    /** The all-files screen was opened once to put the user folders in /sdcard/Horizon. */
    private boolean waitingPublicDirs;
    private static final String PUBLIC_ASKED = "public-dirs-asked";

    /**
     * First start without all-files access: opens the system screen once, so saves, resourcepacks,
     * shaderpacks, mods and logs can live in /sdcard/Horizon next to Download. Declining keeps
     * them in the app folder; the settings' game folder choice can ask again.
     */
    private void askPublicDirsOnce() {
        java.io.File asked = new java.io.File(getFilesDir(), PUBLIC_ASKED);
        if (asked.isFile() || Storage.granted(this) || Storage.keepPrivate(this) || Storage.inShared(this)) return;
        try {
            asked.createNewFile();
        } catch (Exception ignored) {
        }
        Intent i = Storage.permissionIntent(this);
        waitingPublicDirs = true;
        try {
            if (i != null) startActivityForResult(i, ALL_FILES);
            else requestPermissions(new String[] {android.Manifest.permission.WRITE_EXTERNAL_STORAGE}, ALL_FILES);
        } catch (Exception e) {
            waitingPublicDirs = false;
        }
    }
    /** The picker's MIME types for the kind the page asked for. */
    private String[] pickTypes;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        Ui.immersive(this);
        getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE
                | WindowManager.LayoutParams.SOFT_INPUT_STATE_HIDDEN);
        FrameLayout root = new FrameLayout(this);
        root.setBackgroundColor(0xff181716);
        web = new WebView(this);
        web.setBackgroundColor(0xff181716);
        WebSettings s = web.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setUseWideViewPort(true);
        s.setAllowFileAccess(true);
        s.setAllowContentAccess(true);
        s.setSupportZoom(false);
        s.setBuiltInZoomControls(false);
        s.setDisplayZoomControls(false);
        s.setTextZoom(100);
        s.setMediaPlaybackRequiresUserGesture(true);
        s.setCacheMode(WebSettings.LOAD_NO_CACHE);
        web.setVerticalScrollBarEnabled(false);
        bridge = new HorizonBridge(this);
        web.addJavascriptInterface(bridge, HorizonBridge.NAME);
        web.setWebViewClient(new android.webkit.WebViewClient() {
            @Override
            public boolean shouldOverrideUrlLoading(WebView v, android.webkit.WebResourceRequest r) {
                return open(r.getUrl());
            }

            @Override
            @SuppressWarnings("deprecation")
            public boolean shouldOverrideUrlLoading(WebView v, String url) {
                return open(Uri.parse(url));
            }

            @Override
            public void onPageFinished(WebView v, String url) {
                bridge.pushState();
                openRequestedPage();
            }
        });
        web.setWebChromeClient(new WebChromeClient() {
            @Override
            public boolean onShowFileChooser(WebView v, ValueCallback<Uri[]> cb, FileChooserParams params) {
                if (pending != null) pending.onReceiveValue(null);
                pending = cb;
                Intent i = params.createIntent();
                if (pickTypes != null) {
                    i.putExtra(Intent.EXTRA_MIME_TYPES, pickTypes);
                    i.setType("*/*");
                }
                try {
                    startActivityForResult(i, PICK_FILE);
                    return true;
                } catch (Exception e) {
                    pending = null;
                    return false;
                }
            }
        });
        web.loadUrl("file:///android_asset/launcher/index.html");
        root.addView(web, new FrameLayout.LayoutParams(-1, -1));
        setContentView(root);
        applyCutout();
        Storage.prepareUserDirs(this);
    }

    /** Links (the changelog's GitHub link) open in the browser; the page itself stays. */
    private boolean open(Uri uri) {
        String scheme = uri == null ? "" : uri.getScheme();
        if (uri != null && !"file".equals(scheme) && !"about".equals(scheme) && !"data".equals(scheme)) {
            try {
                startActivity(new Intent(Intent.ACTION_VIEW, uri));
            } catch (Exception ignored) {
            }
            return true;
        }
        return false;
    }

    /** Called by the bridge: evaluate JavaScript on the page. */
    void js(final String code) {
        runOnUiThread(new Runnable() {
            public void run() {
                if (web != null) web.evaluateJavascript(code, null);
            }
        });
    }

    /** Calls `HorizonUI.<name>(<json args>)` on the page. */
    void call(String name, String argsJson) {
        js("window.HorizonUI && HorizonUI." + name + "(" + argsJson + ")");
    }

    /** A bridge action that takes a while: answers `HorizonUI.onResult(id, json)`. */
    void respond(String id, String json) {
        call("onResult", org.json.JSONObject.quote(id) + "," + json);
    }

    /** Opens the system picker for the page's `pick` action; its result goes to the bridge. */
    void pickFile(String kind) {
        pickTypes = null;
        Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        i.addCategory(Intent.CATEGORY_OPENABLE);
        switch (kind) {
            case "skin":
            case "buttonImage":
                i.setType("image/png");
                break;
            case "layout":
                i.setType("application/json");
                pickTypes = new String[] {"application/json", "text/plain", "application/octet-stream"};
                break;
            case "font":
                i.setType("*/*");
                pickTypes = new String[] {"font/ttf", "font/otf", "font/woff", "font/woff2", "application/octet-stream"};
                break;
            case "derived":
            case "world":
            case "mod":
            case "pack":
            default:
                i.setType("*/*");
                pickTypes = new String[] {"application/zip", "application/x-zip-compressed", "application/octet-stream", "application/java-archive"};
                break;
        }
        try {
            startActivityForResult(i, PICK_FILE);
        } catch (Exception e) {
            bridge.picked(null);
        }
    }

    void pickFolder(String kind) {
        Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE);
        i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION);
        try {
            startActivityForResult(i, PICK_FOLDER);
        } catch (Exception e) {
            bridge.picked(null);
        }
    }

    /** The all-files screen (the shared Horizon folder), then {@link #onResume} moves the folder. */
    void askAllFiles() {
        waitingAllFiles = true;
        Intent i = Storage.permissionIntent(this);
        try {
            if (i != null) startActivityForResult(i, ALL_FILES);
            else requestPermissions(new String[] {android.Manifest.permission.WRITE_EXTERNAL_STORAGE}, ALL_FILES);
        } catch (Exception e) {
            waitingAllFiles = false;
            android.widget.Toast.makeText(this, Ui.t("Нет доступа ко всем файлам.", "All-files access is unavailable."), android.widget.Toast.LENGTH_LONG).show();
        }
    }

    /** Moves the game folder between Android/data and the shared Horizon folder (Storage.move). */
    /** Android refused the folder: a missing permission, not a broken file. */
    static boolean noAccess(String err) {
        if (err == null) return false;
        String e = err.toLowerCase(java.util.Locale.ROOT);
        return e.contains("permission denied") || e.contains("eacces") || e.contains("eperm") || e.contains("operation not permitted")
                || e.contains("read-only file system") || e.contains("can't create");
    }

    void moveGameFolder(final boolean shared) {
        final android.app.ProgressDialog wait = new android.app.ProgressDialog(this);
        wait.setCancelable(false);
        wait.setMessage(Ui.t("Переносим файлы…", "Moving the files…"));
        wait.show();
        new Thread(new Runnable() {
            public void run() {
                String error = null;
                try {
                    Storage.setKeepPrivate(LauncherActivity.this, !shared);
                    // Back to the app folder: linked folders are brought back first, so the move
                    // below never copies a folder into itself through its link.
                    if (!shared) Storage.prepareUserDirs(LauncherActivity.this);
                    if (shared) {
                        java.io.File to = Storage.sharedDir();
                        if (!Storage.usable(to)) throw new java.io.IOException("can't create " + to);
                        Storage.choose(LauncherActivity.this, to);
                        Storage.move(Storage.appDir(LauncherActivity.this), to, (n, name) -> runOnUiThread(() ->
                                wait.setMessage(Ui.t("Переносим файлы… ", "Moving the files… ") + n + "\n" + name)));
                    } else {
                        java.io.File to = Storage.appDir(LauncherActivity.this);
                        Storage.move(Storage.home(LauncherActivity.this), to, (n, name) -> runOnUiThread(() ->
                                wait.setMessage(Ui.t("Переносим файлы… ", "Moving the files… ") + n + "\n" + name)));
                        Storage.choose(LauncherActivity.this, null);
                    }
                } catch (Exception e) {
                    error = e.getMessage();
                }
                Storage.prepareUserDirs(LauncherActivity.this);
                final String err = error;
                runOnUiThread(new Runnable() {
                    public void run() {
                        wait.dismiss();
                        android.widget.Toast.makeText(LauncherActivity.this, err == null
                                ? Ui.t("Готово. Папка игры: ", "Done. The game folder: ") + Storage.home(LauncherActivity.this)
                                : noAccess(err) ? Ui.t("Нет доступа к папке. Выдайте Horizon доступ ко всем файлам в настройках Android или оставьте папку Android/data. Файлы не потеряны.", "No access to the folder. Give Horizon all files access in Android settings or keep the Android/data folder. No files were lost.")
                                : Ui.t("Перенос прерван (", "The move stopped (") + err + ")",
                                android.widget.Toast.LENGTH_LONG).show();
                        bridge.pushState();
                    }
                });
            }
        }, "horizon-move").start();
    }

    /** Reads the game's setup status, for the Play tab. */
    void startProgress() {
        handler.removeCallbacks(poll);
        handler.post(poll);
    }

    private final Runnable poll = new Runnable() {
        public void run() {
            String raw;
            try {
                raw = SetupActivity.nativeStatus();
            } catch (Throwable t) {
                return;
            }
            String[] p = raw.split("\t", -1);
            if (p.length < 7) {
                handler.postDelayed(this, 700);
                return;
            }
            long now = SystemClock.elapsedRealtime();
            if (now - lastStatus < 400) {
                handler.postDelayed(this, 250);
                return;
            }
            lastStatus = now;
            long files = Long.parseLong(p[1]), filesTotal = Long.parseLong(p[2]);
            long bytes = Long.parseLong(p[3]), bytesTotal = Long.parseLong(p[4]);
            int permille = 0;
            if (bytesTotal > 0) permille = (int) (1000 * bytes / Math.max(1, bytesTotal));
            else if (filesTotal > 0) permille = (int) (1000 * files / Math.max(1, filesTotal));
            org.json.JSONObject o = new org.json.JSONObject();
            try {
                o.put("stage", p[0]);
                o.put("permille", permille);
                o.put("files", files);
                o.put("filesTotal", filesTotal);
                o.put("bytes", bytes);
                o.put("bytesTotal", bytesTotal);
                o.put("state", p[5]);
                o.put("error", p[6]);
            } catch (Exception ignored) {
            }
            call("setup", o.toString());
            handler.postDelayed(this, "run".equals(p[5]) ? 700 : 3000);
        }
    };

    /** Immersive is off here: the page keeps its own margins; only the cutout mode follows the game's setting. */
    private void applyCutout() {
        if (android.os.Build.VERSION.SDK_INT < 28) return;
        int mode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
        try {
            String t = new String(java.nio.file.Files.readAllBytes(new java.io.File(getFilesDir(), "cutout.txt").toPath()), java.nio.charset.StandardCharsets.UTF_8).trim();
            if (t.equals("never")) mode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_NEVER;
            else if (t.equals("always") && android.os.Build.VERSION.SDK_INT >= 30) mode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS;
        } catch (Exception ignored) {
        }
        WindowManager.LayoutParams lp = getWindow().getAttributes();
        lp.layoutInDisplayCutoutMode = mode;
        getWindow().setAttributes(lp);
    }

    /** The game's Profile button and its folder fallback open this screen on a page. */
    private void openRequestedPage() {
        Intent intent = getIntent();
        String page = intent == null ? null : intent.getStringExtra("page");
        if (page == null || page.isEmpty()) return;
        intent.removeExtra("page");
        if (page.matches("[a-z]+")) call("go", org.json.JSONObject.quote(page));
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        openRequestedPage();
    }

    @Override
    protected void onResume() {
        super.onResume();
        CrashActivity.showIfPending(this);
        if (waitingPublicDirs) {
            waitingPublicDirs = false;
            Storage.prepareUserDirs(this);
            bridge.pushState();
        } else if (waitingAllFiles) {
            waitingAllFiles = false;
            if (Storage.granted(this)) moveGameFolder(true);
            else android.widget.Toast.makeText(this, Ui.t("Доступа нет, файлы остаются в Android/data.",
                    "No access: the files stay in Android/data."), android.widget.Toast.LENGTH_LONG).show();
        } else {
            Storage.prepareUserDirs(this);
        }
        askPublicDirsOnce();
        bridge.pushState();
        startProgress();
    }

    @Override
    protected void onPause() {
        handler.removeCallbacks(poll);
        super.onPause();
    }

    @Override
    public void onRequestPermissionsResult(int request, String[] permissions, int[] results) {
        if (request == ALL_FILES) {
            if (waitingPublicDirs) {
                waitingPublicDirs = false;
                Storage.prepareUserDirs(this);
                return;
            }
            waitingAllFiles = false;
            if (Storage.granted(this)) moveGameFolder(true);
        }
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (request == SIGN_IN) {
            String code = data == null ? null : data.getStringExtra("code");
            if (result == RESULT_OK && code != null && !code.isEmpty()) {
                Msa.startWithCode(this, code, new Msa.Listener() {
                    public void onCode(String userCode, String uri) {
                    }

                    public void onDone(String name) {
                        bridge.pushState();
                        call("signedIn", org.json.JSONObject.quote(name));
                    }

                    public void onError(String error) {
                        call("signInFailed", org.json.JSONObject.quote(error));
                    }
                });
            } else {
                String error = data == null ? null : data.getStringExtra("error");
                if (error != null && !error.isEmpty()) call("signInFailed", org.json.JSONObject.quote(error));
            }
            return;
        }
        if (request == ALL_FILES) {
            if (waitingPublicDirs) {
                waitingPublicDirs = false;
                Storage.prepareUserDirs(this);
                bridge.pushState();
                return;
            }
            waitingAllFiles = false;
            if (Storage.granted(this)) moveGameFolder(true);
            return;
        }
        if (request != PICK_FILE && request != PICK_FOLDER) return;
        Uri[] out = null;
        if (result == RESULT_OK && data != null) {
            if (data.getClipData() != null) {
                int n = data.getClipData().getItemCount();
                out = new Uri[n];
                for (int i = 0; i < n; i++) out[i] = data.getClipData().getItemAt(i).getUri();
            } else if (data.getData() != null) {
                out = new Uri[] {data.getData()};
            }
        }
        if (request == PICK_FOLDER && out != null && out.length > 0) {
            try {
                getContentResolver().takePersistableUriPermission(out[0], Intent.FLAG_GRANT_READ_URI_PERMISSION);
            } catch (Exception ignored) {
            }
        }
        if (pending != null) {
            pending.onReceiveValue(out);
            pending = null;
        } else if (out != null && out.length > 0) {
            bridge.picked(out[0]);
        } else {
            bridge.picked(null);
        }
    }

    @Override
    public void onBackPressed() {
        if (web != null) {
            web.evaluateJavascript("window.HorizonUI && HorizonUI.back()", null);
            return;
        }
        super.onBackPressed();
    }

    @Override
    public boolean onKeyDown(int code, KeyEvent e) {
        if (code == KeyEvent.KEYCODE_BACK) {
            onBackPressed();
            return true;
        }
        return super.onKeyDown(code, e);
    }

    @Override
    protected void onDestroy() {
        handler.removeCallbacks(poll);
        if (web != null) {
            web.removeJavascriptInterface(HorizonBridge.NAME);
            web.destroy();
            web = null;
        }
        super.onDestroy();
    }

    @Override
    public void onWindowFocusChanged(boolean focus) {
        super.onWindowFocusChanged(focus);
        if (focus) Ui.immersive(this);
    }
}
