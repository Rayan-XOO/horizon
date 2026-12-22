package dev.horizonlab.horizon;

import android.app.NativeActivity;
import android.content.Context;
import android.os.Bundle;
import android.text.InputType;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;

/**
 * NativeActivity plus a text bridge: an invisible view takes the soft
 * keyboard's text (any script, not only what maps to key codes) and hands it
 * to the game (libhorizon's nativeText/nativeKey). The game calls
 * showKeyboard while a text field has focus, and setPointerCapture while a
 * mouse plays. The window draws under the display cutout.
 */
public class HorizonActivity extends NativeActivity {
    static {
        // Rust threads (the game's main loop included) take their stack size from
        // RUST_MIN_STACK, read once before the first thread starts. The default 2 MiB
        // is too small for starting the game (desktops give the main thread 8 MiB).
        try {
            android.system.Os.setenv("RUST_MIN_STACK",
                    android.os.Process.is64Bit() ? "33554432" : "8388608", false);
        } catch (Exception e) {
            // keep the default
        }
        System.loadLibrary("horizon");
    }

    static native void nativeText(String text);
    /** 1 = backspace, 2 = enter. */
    static native void nativeKey(int key);
    /** The saved Microsoft account was renewed (Msa.refresh). */
    static native void nativeAccountRefreshed();
    /** The soft keyboard's height in window pixels, 0 when hidden. */
    static native void nativeImeInset(int px);

    private TextSink sink;
    private volatile boolean quitting;
    /** Held while the game is on screen: many phones drop Wi-Fi broadcasts and multicast without it,
     * and Bedrock's LAN discovery (UDP 7551) and LAN world listings come that way. */
    private android.net.wifi.WifiManager.MulticastLock lanLock;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        // The game is its own process (":game"): the launcher survives a crash and shows it.
        CrashInfo.install(getApplicationContext());
        CrashInfo.begin(getApplicationContext());
        applyCutout(this);
        sink = new TextSink(this);
        sink.setFocusable(false);
        sink.setFocusableInTouchMode(false);
        addContentView(sink, new ViewGroup.LayoutParams(1, 1));
        renewAccount();
        hideSystemBars();
        watchKeyboard();
        // The game reads the button style once, at start: the launcher compares this record with
        // the style on disk when Play is pressed and restarts a game that has an older one.
        try {
            String home = SetupActivity.home(this);
            java.io.FileOutputStream out = new java.io.FileOutputStream(new java.io.File(home, HorizonBridge.SKIN_LOADED));
            out.write(HorizonBridge.skinHash(new java.io.File(home)).getBytes("UTF-8"));
            out.close();
        } catch (Exception ignored) {
        }
    }

    /** Tells the game how tall the soft keyboard is, so the chat can sit above it. */
    @SuppressWarnings("deprecation")
    private void watchKeyboard() {
        getWindow().getDecorView().setOnApplyWindowInsetsListener(new View.OnApplyWindowInsetsListener() {
            public android.view.WindowInsets onApplyWindowInsets(View v, android.view.WindowInsets in) {
                int ime;
                if (android.os.Build.VERSION.SDK_INT >= 30) {
                    ime = in.getInsets(android.view.WindowInsets.Type.ime()).bottom;
                } else {
                    ime = Math.max(0, in.getSystemWindowInsetBottom() - in.getStableInsetBottom());
                }
                // The bars came back (a swipe, a dialog, the keyboard closing) while playing:
                // hidden again after a moment, as immersive sticky mode does.
                if (android.os.Build.VERSION.SDK_INT >= 30 && ime == 0 && navHidden()
                        && in.isVisible(android.view.WindowInsets.Type.navigationBars())) {
                    v.removeCallbacks(rehide);
                    v.postDelayed(rehide, 1500);
                }
                try {
                    nativeImeInset(ime);
                } catch (UnsatisfiedLinkError e) {
                    // An older library: the chat stays where it is.
                }
                return v.onApplyWindowInsets(in);
            }
        });
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) hideSystemBars();
    }

    private final Runnable rehide = new Runnable() {
        public void run() {
            if (hasWindowFocus()) hideSystemBars();
        }
    };

    /** Full screen: the navigation and status bars stay hidden; a swipe from the edge shows them for a moment. */
    @SuppressWarnings("deprecation")
    /** A one-word setting the launcher writes in the app's files (navbar.txt, cutout.txt). */
    static String screenFile(Context c, String name, String def) {
        try {
            String t = new String(java.nio.file.Files.readAllBytes(new java.io.File(c.getFilesDir(), name).toPath()), java.nio.charset.StandardCharsets.UTF_8).trim();
            return t.isEmpty() ? def : t;
        } catch (Exception e) {
            return def;
        }
    }

    private boolean navHidden() {
        return !"show".equals(screenFile(this, "navbar.txt", "hide"));
    }

    private void hideSystemBars() {
        android.view.Window window = getWindow();
        window.addFlags(WindowManager.LayoutParams.FLAG_FULLSCREEN);
        if (android.os.Build.VERSION.SDK_INT >= 30) {
            window.setDecorFitsSystemWindows(false);
            android.view.WindowInsetsController c = window.getDecorView().getWindowInsetsController();
            if (c == null) c = window.getInsetsController();
            if (c != null) {
                c.setSystemBarsBehavior(android.view.WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
                if (navHidden()) {
                    c.hide(android.view.WindowInsets.Type.systemBars());
                } else {
                    c.hide(android.view.WindowInsets.Type.statusBars());
                    c.show(android.view.WindowInsets.Type.navigationBars());
                }
            }
        }
        // Some skins (MIUI, older One UI) still read the old flags: set them as well.
        if (navHidden()) {
            window.getDecorView().setSystemUiVisibility(
                android.view.View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                    | android.view.View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                    | android.view.View.SYSTEM_UI_FLAG_FULLSCREEN
                    | android.view.View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                    | android.view.View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                    | android.view.View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN);
        }
    }

    /** Keeps the Microsoft sign-in alive: renews it in the background when it is about to expire. */
    private static volatile boolean renewing;

    private void renewAccount() {
        if (renewing || !Msa.needsRefresh(this)) return;
        renewing = true;
        final android.content.Context app = getApplicationContext();
        new Thread(new Runnable() {
            public void run() {
                try {
                    Msa.refresh(app);
                } finally {
                    renewing = false;
                }
            }
        }, "horizon-msa-refresh").start();
    }

    @Override
    protected void onResume() {
        super.onResume();
        // The setting may have just changed on the profile screen.
        applyCutout(this);
        renewAccount();
        hideSystemBars();
        holdLanLock(true);
    }

    @Override
    protected void onPause() {
        holdLanLock(false);
        super.onPause();
    }

    private void holdLanLock(boolean hold) {
        try {
            if (lanLock == null) {
                android.net.wifi.WifiManager wifi = (android.net.wifi.WifiManager)
                        getApplicationContext().getSystemService(Context.WIFI_SERVICE);
                if (wifi == null) return;
                lanLock = wifi.createMulticastLock("horizon-lan");
                lanLock.setReferenceCounted(false);
            }
            if (hold) lanLock.acquire(); else lanLock.release();
        } catch (RuntimeException e) {
            // No Wi-Fi service or permission: LAN worlds are then added by address.
        }
    }

    /** 0 short edges, 1 never (letterbox past the camera), 2 always. */
    static void applyCutout(android.app.Activity a) {
        if (android.os.Build.VERSION.SDK_INT < 28) return;
        int mode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
        try {
            String t = new String(java.nio.file.Files.readAllBytes(new java.io.File(a.getFilesDir(), "cutout.txt").toPath()), java.nio.charset.StandardCharsets.UTF_8).trim();
            if (t.equals("never")) mode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_NEVER;
            else if (t.equals("always") && android.os.Build.VERSION.SDK_INT >= 30) mode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS;
        } catch (Exception ignored) {
        }
        WindowManager.LayoutParams lp = a.getWindow().getAttributes();
        if (lp.layoutInDisplayCutoutMode == mode) return;
        lp.layoutInDisplayCutoutMode = mode;
        a.getWindow().setAttributes(lp);
    }

    /** Called from the game thread for the perf line: 0 none .. 6 shutdown, -1 unknown. */
    public int thermalStatus() {
        if (android.os.Build.VERSION.SDK_INT < 29) return -1;
        try {
            android.os.PowerManager pm = (android.os.PowerManager) getSystemService(Context.POWER_SERVICE);
            return pm == null ? -1 : pm.getCurrentThermalStatus();
        } catch (Throwable t) {
            return -1;
        }
    }

    /** Called from the game thread for the perf line: the battery's temperature in tenths of a degree, -1 unknown. */
    public int batteryTenthsC() {
        try {
            android.content.Intent b = registerReceiver(null, new android.content.IntentFilter(android.content.Intent.ACTION_BATTERY_CHANGED));
            return b == null ? -1 : b.getIntExtra(android.os.BatteryManager.EXTRA_TEMPERATURE, -1);
        } catch (Throwable t) {
            return -1;
        }
    }

    /**
     * Called from the game thread: the launcher's layout editor over the game, no need to leave
     * it; the editor's Done brings the game back, which takes the saved layout at once.
     */
    public void openLayoutEditor() {
        android.content.Intent i = new android.content.Intent(this, LauncherActivity.class);
        i.putExtra("page", "studio");
        i.addFlags(android.content.Intent.FLAG_ACTIVITY_REORDER_TO_FRONT);
        startActivity(i);
    }

    /** Called from the game thread: the launcher's profile page (name, skin, account). */
    public void openProfile() {
        android.content.Intent i = new android.content.Intent(this, LauncherActivity.class);
        i.putExtra("page", "profile");
        i.addFlags(android.content.Intent.FLAG_ACTIVITY_REORDER_TO_FRONT);
        startActivity(i);
    }

    /**
     * Called from the game thread once the native loop has exited (Quit Game, or the game could
     * not go on). NativeActivity can't run the game twice in one process, so the task is removed
     * and the process ends; the next launch starts clean instead of on a dead black window.
     * Only this explicit path ends the process: opening Profile or Files, or the system
     * recreating the activity, never does.
     */
    public void quit() {
        quitting = true;
        // A crash report (crash-last.txt) stays for the launcher; a clean exit leaves nothing.
        CrashInfo.clean(getApplicationContext());
        // Only this activity ends; the launcher, in its own task, comes back.
        runOnUiThread(new Runnable() {
            public void run() {
                android.content.Intent launcher = new android.content.Intent(HorizonActivity.this, LauncherActivity.class);
                launcher.addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK);
                try {
                    startActivity(launcher);
                } catch (Exception ignored) {
                }
                finishAndRemoveTask();
            }
        });
        endProcess(300);
    }

    /**
     * Ends this process after {@code delayMs}. System.exit runs the exit handlers, and with the
     * native threads still about it can hang on a lock for good (seen after swiping the game away
     * in Recents): the process then stayed, and the launcher waited on "still closing". If it has
     * not ended 2 s later, it is killed.
     */
    private static void endProcess(final long delayMs) {
        final Thread exit = new Thread(new Runnable() {
            public void run() {
                try {
                    Thread.sleep(delayMs);
                } catch (InterruptedException ignored) {
                }
                System.exit(0);
            }
        }, "horizon-quit");
        exit.start();
        Thread kill = new Thread(new Runnable() {
            public void run() {
                try {
                    Thread.sleep(delayMs + 2000);
                } catch (InterruptedException ignored) {
                }
                android.os.Process.killProcess(android.os.Process.myPid());
            }
        }, "horizon-quit-watchdog");
        kill.setDaemon(true);
        kill.start();
    }

    @Override
    protected void onDestroy() {
        super.onDestroy();
        // The window went away for good while the game still ran in this process (swiped away,
        // or finished by the system). The native side can't start again here: end the process
        // so the next launch is a fresh one. A configuration change is not an end.
        if (isFinishing() && !isChangingConfigurations() && !quitting) {
            // The player closed it: not a failed start, however short (android_main.rs).
            new java.io.File(getFilesDir(), "launch.pending").delete();
            new java.io.File(getFilesDir(), "vulkan-driver.pending").delete();
            CrashInfo.clean(getApplicationContext());
            endProcess(0);
        }
    }

    /**
     * Called from the game thread: the Files app on {@code rel}, a folder inside the game folder
     * ("" for the game folder itself). Falls back to the game folder's root, then to Profile.
     */
    public void openGameFolder(final String rel) {
        runOnUiThread(new Runnable() {
            public void run() {
                String authority = "dev.horizonlab.horizon.documents";
                android.net.Uri root = android.provider.DocumentsContract.buildRootUri(authority, "horizon");
                java.util.List<android.content.Intent> tries = new java.util.ArrayList<>();
                if (rel != null && !rel.isEmpty() && !rel.contains("..")) {
                    android.content.Intent dir = new android.content.Intent(android.content.Intent.ACTION_VIEW);
                    dir.setDataAndType(android.provider.DocumentsContract.buildDocumentUri(authority, "root:" + rel),
                            android.provider.DocumentsContract.Document.MIME_TYPE_DIR);
                    tries.add(dir);
                }
                android.content.Intent top = new android.content.Intent(android.content.Intent.ACTION_VIEW);
                top.setData(root);
                tries.add(top);
                for (android.content.Intent i : tries) {
                    i.addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK
                            | android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION);
                    try {
                        startActivity(i);
                        return;
                    } catch (Exception ignored) {
                    }
                }
                android.content.Intent launcher = new android.content.Intent(HorizonActivity.this, LauncherActivity.class);
                launcher.putExtra("page", "settings");
                startActivity(launcher);
            }
        });
    }

    /**
     * Called from the game thread: capture the mouse while playing (relative movement turns the
     * view, no pointer is drawn) and let it go in menus.
     */
    public void setPointerCapture(final boolean on) {
        runOnUiThread(new Runnable() {
            public void run() {
                View v = getWindow().getDecorView();
                if (on) {
                    v.requestPointerCapture();
                } else if (v.hasPointerCapture()) {
                    v.releasePointerCapture();
                }
            }
        });
    }

    /** Called from the game thread while a text field has the focus. */
    public void showKeyboard(final boolean show) {
        runOnUiThread(new Toggle(this, show));
    }

    static class Toggle implements Runnable {
        private final HorizonActivity a;
        private final boolean show;

        Toggle(HorizonActivity a, boolean show) {
            this.a = a;
            this.show = show;
        }

        public void run() {
            TextSink sink = a.sink;
            {
                InputMethodManager imm = (InputMethodManager) a.getSystemService(Context.INPUT_METHOD_SERVICE);
                if (show) {
                    sink.setFocusable(true);
                    sink.setFocusableInTouchMode(true);
                    sink.requestFocus();
                    imm.restartInput(sink);
                    imm.showSoftInput(sink, InputMethodManager.SHOW_FORCED);
                } else {
                    imm.hideSoftInputFromWindow(sink.getWindowToken(), 0);
                    // Not focusable again: a focused text view keeps an input connection, and
                    // with a hardware keyboard the keyboard app then takes every key (WASD typed
                    // into a text bar, Esc and Shift never reach the game).
                    sink.setFocusable(false);
                    sink.setFocusableInTouchMode(false);
                    sink.clearFocus();
                    imm.restartInput(sink);
                    a.hideSystemBars();
                }
            }
        }
    }

    static class TextSink extends View {
        TextSink(Context c) {
            super(c);
        }

        @Override
        public boolean onCheckIsTextEditor() {
            return isFocused();
        }

        @Override
        public InputConnection onCreateInputConnection(EditorInfo info) {
            // Only while a text field in the game wants the keyboard.
            if (!isFocusable()) return null;
            // Plain text: a password variation would lock some keyboards to Latin letters.
            info.inputType = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS;
            info.imeOptions = EditorInfo.IME_ACTION_DONE | EditorInfo.IME_FLAG_NO_FULLSCREEN
                    | EditorInfo.IME_FLAG_NO_EXTRACT_UI;
            return new Connection(this);
        }
    }

    static class Connection extends BaseInputConnection {
                private String composing = "";

                Connection(View view) {
                    super(view, false);
                }

                @Override
                public boolean commitText(CharSequence text, int pos) {
                    // The committed text takes the place of what was being composed.
                    replaceComposing(text.toString());
                    composing = "";
                    return true;
                }

                @Override
                public boolean setComposingText(CharSequence text, int pos) {
                    replaceComposing(text.toString());
                    return true;
                }

                /** Compose by sending the difference: deletes, one per character the game sees, then the new tail. */
                private void replaceComposing(String t) {
                    int common = 0;
                    while (common < t.length() && common < composing.length()) {
                        int c = t.codePointAt(common);
                        if (c != composing.codePointAt(common)) break;
                        common += Character.charCount(c);
                    }
                    int deletes = composing.codePointCount(common, composing.length());
                    for (int i = 0; i < deletes; i++) nativeKey(1);
                    if (common < t.length()) nativeText(t.substring(common));
                    composing = t;
                }

                @Override
                public boolean finishComposingText() {
                    composing = "";
                    return true;
                }

                @Override
                public boolean deleteSurroundingText(int before, int after) {
                    for (int i = 0; i < before; i++) nativeKey(1);
                    return true;
                }

                @Override
                public boolean performEditorAction(int action) {
                    composing = "";
                    nativeKey(2);
                    return true;
                }

                @Override
                public boolean sendKeyEvent(KeyEvent e) {
                    if (e.getAction() == KeyEvent.ACTION_DOWN) {
                        int code = e.getKeyCode();
                        if (code == KeyEvent.KEYCODE_DEL) {
                            nativeKey(1);
                        } else if (code == KeyEvent.KEYCODE_ENTER) {
                            nativeKey(2);
                        } else {
                            int ch = e.getUnicodeChar();
                            if (ch != 0) nativeText(new String(Character.toChars(ch)));
                        }
                    }
                    return true;
                }
    }
}
