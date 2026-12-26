package dev.horizonlab.horizon;

import android.content.Intent;
import android.net.Uri;
import android.webkit.JavascriptInterface;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;

/**
 * The page's `Horizon` object: everything the launcher page does for real goes through here
 * (the mock's own `native()` calls land in {@link #request}). The page keeps its own drawing
 * state; this side owns the files the game reads (horizon-player.txt, horizon-skin.png,
 * options.txt, horizon-graphics.txt, touch_layout_v2.json, touch_buttons.json, mods/...).
 */
public final class HorizonBridge {
    static final String NAME = "Horizon";
    private static final String PAD_FILE = "horizon-controller.txt";
    private static final String[] PAD_ACTIONS = {
        "key.jump", "key.drop", "key.swapOffhand", "key.inventory", "pad.hotbarPrevious",
        "pad.hotbarNext", "key.use", "key.attack", "key.sprint", "key.sneak",
        "key.togglePerspective", "key.pickItem", "key.chat", "pad.radial", "key.advancements",
        "key.playerlist", "key.command", "key.screenshot", "key.toggleGui", "key.smoothCamera",
        "key.emote", "key.fullscreen", "key.socialInteractions", "key.quickActions",
        "key.saveToolbarActivator", "key.loadToolbarActivator", "key.hotbar.1", "key.hotbar.2",
        "key.hotbar.3", "key.hotbar.4", "key.hotbar.5", "key.hotbar.6", "key.hotbar.7",
        "key.hotbar.8", "key.hotbar.9"
    };
    private static final String[] PAD_BUTTONS = {
        "none", "south", "east", "west", "north", "lb", "rb", "lt", "rt", "select",
        "ls", "rs", "up", "down", "left", "right"
    };

    private final LauncherActivity a;
    /** The page's id of the picker now open, and what it is for. */
    private String pickId;
    private String pickKind;

    HorizonBridge(LauncherActivity a) {
        this.a = a;
    }

    private File home() {
        return new File(SetupActivity.home(a));
    }

    private File data() {
        return Storage.privateHome(a);
    }

    private File internal() {
        return a.getFilesDir();
    }

    private android.content.SharedPreferences prefs() {
        return a.getSharedPreferences("launcher", android.app.Activity.MODE_PRIVATE);
    }

    private String version() {
        try {
            return a.getPackageManager().getPackageInfo(a.getPackageName(), 0).versionName;
        } catch (Exception e) {
            return "0.4.9.2";
        }
    }

    // ---- state -------------------------------------------------------------------------

    @JavascriptInterface
    public String state() {
        try {
            return stateJson().toString();
        } catch (Throwable e) {
            android.util.Log.e("HorizonBridge", "state", e);
            return "{}";
        }
    }

    void pushState() {
        a.call("state", state());
    }

    private JSONObject stateJson() throws Exception {
        JSONObject o = new JSONObject();
        o.put("version", version());
        o.put("home", Storage.displayDir(a).getAbsolutePath());
        o.put("shared", Storage.inShared(a));
        o.put("granted", Storage.granted(a));
        o.put("ready", setupReady());
        o.put("defaultUrl", SetupActivity.nativeDefaultUrl());
        o.put("derived", new File(data(), "horizon-derived.zip").isFile());
        o.put("nick", readName());
        o.put("licensed", Msa.signedIn(a));
        o.put("arms", readModel() ? "slim" : "classic");
        o.put("skin", skinDataUrl());
        o.put("settings", settingsJson());
        o.put("mods", modsJson());
        o.put("packs", packsJson());
        o.put("worlds", worldsJson());
        o.put("font", prefs().getString("font", "pixel"));
        o.put("fontFile", prefs().getString("fontFile", ""));
        o.put("language", prefs().getString("lang", ""));
        o.put("layoutName", prefs().getString("layoutName", ""));
        return o;
    }

    private boolean setupReady() {
        try {
            return SetupActivity.nativeReady(data().getAbsolutePath()) == 1;
        } catch (Throwable t) {
            android.util.Log.e("HorizonBridge", "ready", t);
            return false;
        }
    }

    private String readName() {
        try {
            for (String l : new String(Files.readAllBytes(new File(home(), "horizon-player.txt").toPath()), StandardCharsets.UTF_8).split("\n")) {
                if (l.startsWith("name:")) return l.substring(5).trim();
            }
        } catch (Exception ignored) {
        }
        return "";
    }

    private boolean readModel() {
        try {
            return new String(Files.readAllBytes(new File(home(), "horizon-skin.txt").toPath()), StandardCharsets.UTF_8).contains("model:slim");
        } catch (Exception e) {
            return false;
        }
    }

    private String skinDataUrl() {
        File f = new File(home(), "horizon-skin.png");
        if (!f.isFile() || f.length() > (4 << 20)) return "";
        try {
            return "data:image/png;base64," + android.util.Base64.encodeToString(
                    Files.readAllBytes(f.toPath()), android.util.Base64.NO_WRAP);
        } catch (Exception e) {
            return "";
        }
    }

    private JSONObject settingsJson() throws Exception {
        Map<String, String> options = readKeyFile(new File(home(), "options.txt"));
        Map<String, String> graphics = readKeyFile(new File(home(), "horizon-graphics.txt"));
        JSONObject s = new JSONObject();
        String api = graphics.getOrDefault("graphicsApi", "auto");
        s.put("renderer", api.equalsIgnoreCase("opengl") ? "opengl" : api.equalsIgnoreCase("vulkan") ? "vulkan" : "auto");
        s.put("distance", intOf(options.get("renderDistance"), 12));
        s.put("fps", intOf(options.get("maxFps"), 120));
        s.put("guiScale", intOf(options.get("guiScale"), 0));
        s.put("ao", !"false".equals(options.get("ao")));
        s.put("clouds", options.getOrDefault("renderClouds", "true"));
        s.put("particles", intOf(options.get("particles"), 0));
        s.put("vsync", !"false".equals(options.get("enableVsync")));
        s.put("resolution", intOf(graphics.get("resolutionScale"), 100));
        s.put("preset", graphics.getOrDefault("preset", "balanced"));
        s.put("lodDistance", intOf(graphics.get("lodDistance"), 0));
        s.put("targetFps", intOf(graphics.get("targetFps"), 0));
        s.put("frameGeneration", frameGeneration(graphics.get("frameGeneration")));
        s.put("dynamicResolution", "true".equals(graphics.get("dynamicResolution")));
        s.put("folder", Storage.inShared(a) ? "shared" : "private");
        s.put("hideNav", !"show".equals(HorizonActivity.screenFile(a, "navbar.txt", "hide")));
        s.put("cutout", HorizonActivity.screenFile(a, "cutout.txt", "short"));
        s.put("viaHorizon", new File(a.getFilesDir(), "viahorizon.txt").isFile());
        return s;
    }

    private static int intOf(String s, int def) {
        try {
            return Integer.parseInt(s == null ? "" : s.trim());
        } catch (Exception e) {
            return def;
        }
    }

    private JSONArray modsJson() {
        JSONArray out = new JSONArray();
        Map<String, String> list = modList();
        for (String[] row : modFiles()) {
            try {
                JSONObject m = new JSONObject();
                m.put("file", row[0]);
                m.put("folder", row[1]);
                String id = row[2].isEmpty() ? row[0].replaceAll("\\.[^.]+$", "") : row[2];
                m.put("id", id);
                m.put("name", row[3].isEmpty() ? id : row[3]);
                m.put("kind", row[4]);
                String line = list.get(id);
                boolean on = row[4].equals("native") ? !"false".equals(line) : "true".equals(line);
                m.put("enabled", on);
                out.put(m);
            } catch (Exception ignored) {
            }
        }
        return out;
    }

    /** The packs in shaderpacks/ and resourcepacks/. */
    private JSONArray packsJson() {
        JSONArray out = new JSONArray();
        for (String folder : new String[] {"shaderpacks", "resourcepacks"}) {
            File dir = Storage.userFile(a, folder);
            File[] files = dir.listFiles();
            if (files == null) continue;
            Arrays.sort(files, new Comparator<File>() {
                public int compare(File x, File y) {
                    return x.getName().compareToIgnoreCase(y.getName());
                }
            });
            for (File f : files) {
                if (!f.isFile()) continue;
                try {
                    JSONObject p = new JSONObject();
                    p.put("file", f.getName());
                    p.put("folder", folder);
                    p.put("size", f.length());
                    out.put(p);
                } catch (Exception ignored) {
                }
            }
        }
        return out;
    }

    private JSONArray worldsJson() {
        JSONArray out = new JSONArray();
        File[] dirs = Storage.userFile(a, "saves").listFiles();
        if (dirs == null) return out;
        Arrays.sort(dirs, new Comparator<File>() {
            public int compare(File x, File y) {
                return Long.compare(y.lastModified(), x.lastModified());
            }
        });
        for (File d : dirs) {
            if (!d.isDirectory() || d.getName().startsWith(".")) continue;
            try {
                JSONObject w = new JSONObject();
                w.put("name", d.getName());
                w.put("size", dirSize(d));
                w.put("modified", d.lastModified());
                out.put(w);
            } catch (Exception ignored) {
            }
        }
        return out;
    }

    private static long dirSize(File f) {
        if (f.isFile()) return f.length();
        long n = 0;
        File[] kids = f.listFiles();
        if (kids != null) for (File k : kids) n += dirSize(k);
        return n;
    }

    // ---- the page's requests -----------------------------------------------------------

    @JavascriptInterface
    public void request(String json) {
        String action = "";
        JSONObject payload = new JSONObject();
        String id = null;
        try {
            JSONObject o = new JSONObject(json);
            action = o.optString("action", "");
            payload = o.optJSONObject("payload");
            if (payload == null) payload = new JSONObject();
            id = o.optString("id", "");
            if (id.isEmpty()) id = null;
        } catch (Exception e) {
            return;
        }
        try {
            switch (action) {
                case "launch":
                    launch();
                    break;
                case "downloadResources":
                    download();
                    break;
                case "setProfile":
                    saveName(payload.optString("name", ""));
                    break;
                case "signInMicrosoft":
                    a.runOnUiThread(new Runnable() {
                        public void run() {
                            a.startActivityForResult(new Intent(a, MsaLoginActivity.class), LauncherActivity.SIGN_IN);
                        }
                    });
                    break;
                case "signOut":
                    Msa.cancel();
                    Msa.signOut(a);
                    MsaLoginActivity.forgetCookies();
                    break;
                case "setSkin":
                    saveSkin(payload.optString("png", ""), payload.optString("arms", "classic"));
                    break;
                case "setSetting":
                    setSetting(payload.optString("key", ""), String.valueOf(payload.opt("value")));
                    break;
                case "saveLayout":
                    saveLayout(payload.optString("name", ""), payload.optJSONObject("layout"));
                    break;
                case "saveTouchSkin":
                    saveTouchSkin(payload.optJSONObject("images"));
                    break;
                case "fetchTexture":
                    fetchTexture(payload.optString("path", ""), id);
                    return;
                case "getPadBinds":
                    if (id != null) a.respond(id, padBinds());
                    return;
                case "setPadBind":
                    setPadBind(payload.optString("action", ""), payload.optString("button", ""));
                    break;
                case "resetPadBinds":
                    new File(home(), PAD_FILE).delete();
                    break;
                case "toggleMod":
                    setMod(payload.optString("id", ""), payload.optBoolean("enabled", true));
                    break;
                case "removeFile":
                    removeFile(payload.optString("folder", ""), payload.optString("file", ""));
                    break;
                case "openGameFolder":
                    openFolder(payload.optString("rel", ""));
                    break;
                case "setFolder":
                    setFolder(payload.optString("kind", "private"));
                    break;
                case "pick":
                    final String pickKind = payload.optString("kind", "");
                    final String requestId = id;
                    a.runOnUiThread(new Runnable() {
                        public void run() {
                            pick(pickKind, requestId);
                        }
                    });
                    return;
                case "shareFile":
                    shareBytes(payload.optString("name", "horizon"), payload.optString("mime", "application/octet-stream"),
                            payload.optString("base64", ""), false, id);
                    return;
                case "saveFile":
                    shareBytes(payload.optString("name", "horizon"), payload.optString("mime", "application/octet-stream"),
                            payload.optString("base64", ""), true, id);
                    return;
                case "shareLogs":
                    a.runOnUiThread(new Runnable() {
                        public void run() {
                            try {
                                LogShare.share(a);
                            } catch (Exception e) {
                                toast(Ui.t("Не удалось собрать логи: ", "Could not collect the logs: ") + e.getMessage());
                            }
                        }
                    });
                    break;
                case "saveLogs":
                    try {
                        String where = LogShare.saveToDownloads(a);
                        toast(Ui.t("Сохранено: ", "Saved: ") + where);
                    } catch (Exception e) {
                        toast(Ui.t("Не удалось сохранить: ", "Could not save: ") + e.getMessage());
                    }
                    break;
                case "exportWorld":
                    exportWorld(payload.optString("name", ""), id);
                    return;
                case "deleteWorld":
                    deleteWorld(payload.optString("name", ""));
                    break;
                case "renameWorld":
                    renameWorld(payload.optString("name", ""), payload.optString("to", ""));
                    break;
                case "font":
                    fontData(id);
                    return;
                case "setPreference":
                    prefs().edit().putString(payload.optString("key", ""), payload.optString("value", "")).apply();
                    break;
                case "openUrl":
                    final String url = payload.optString("url", "");
                    a.runOnUiThread(new Runnable() {
                        public void run() {
                            try {
                                a.startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url)));
                            } catch (Exception ignored) {
                            }
                        }
                    });
                    break;
                case "refresh":
                    break;
                default:
                    break;
            }
        } catch (Exception e) {
            if (id != null) a.respond(id, errorJson(e.getMessage()));
            return;
        }
        pushState();
        if (id != null) a.respond(id, new JSONObject().toString());
    }

    private static String errorJson(String message) {
        try {
            return new JSONObject().put("error", message == null ? "failed" : message).toString();
        } catch (Exception e) {
            return "{\"error\":\"failed\"}";
        }
    }

    private void toast(final String text) {
        a.runOnUiThread(new Runnable() {
            public void run() {
                android.widget.Toast.makeText(a.getApplicationContext(), text, android.widget.Toast.LENGTH_LONG).show();
            }
        });
    }

    // ---- launching ---------------------------------------------------------------------

    private void launch() {
        if (!setupReady()) {
            toast(Ui.t("Сначала загрузите файлы игры.", "Download the game files first."));
            return;
        }
        final List<String[]> jars = missingJars();
        if (jars.isEmpty()) {
            startGame();
            return;
        }
        if (!fetchingJars.compareAndSet(false, true)) {
            toast(Ui.t("Файлы мода ещё скачиваются…", "The mod's files are still downloading…"));
            return;
        }
        new Thread(new Runnable() {
            public void run() {
                try {
                    for (String[] jar : jars) fetchJarOrSwitchOff(jar);
                } finally {
                    fetchingJars.set(false);
                }
                startGame();
            }
        }, "horizon-mod-jars").start();
    }

    private void startGame() {
        a.runOnUiThread(new Runnable() {
            public void run() {
                if (restartIfStyleChanged()) {
                    // The dying process needs a moment to go before the game starts again.
                    new android.os.Handler(android.os.Looper.getMainLooper()).postDelayed(new Runnable() {
                        public void run() {
                            startGameWhenFree(0);
                        }
                    }, 700);
                } else {
                    startGameWhenFree(0);
                }
            }
        });
    }

    /**
     * The game reads the button style (touch_skin/) once, when it starts, but picks up a new
     * layout while it runs. A game left open in the background therefore kept the style it
     * started with (the worded PC keys) under a layout picked later (Bedrock). When the style
     * on disk is not the one the running game loaded (HorizonActivity writes its hash at start),
     * the game process is ended so Play starts it again with the right one.
     */
    private boolean restartIfStyleChanged() {
        try {
            android.app.ActivityManager am = (android.app.ActivityManager) a.getSystemService(android.content.Context.ACTIVITY_SERVICE);
            List<android.app.ActivityManager.RunningAppProcessInfo> ps = am == null ? null : am.getRunningAppProcesses();
            if (ps == null) return false;
            String game = a.getPackageName() + ":game";
            for (android.app.ActivityManager.RunningAppProcessInfo p : ps) {
                if (!game.equals(p.processName)) continue;
                File mark = new File(home(), SKIN_LOADED);
                String loaded = mark.isFile() ? new String(readAll(mark), StandardCharsets.UTF_8).trim() : "";
                if (!loaded.equals(skinHash(home()))) {
                    toast(Ui.t("Стиль кнопок изменился: игра запускается заново.", "The button style changed: the game restarts."));
                    android.os.Process.killProcess(p.pid);
                    return true;
                }
                return false;
            }
        } catch (Exception ignored) {
        }
        return false;
    }

    /** The game process's record of the style it loaded (written by HorizonActivity). */
    static final String SKIN_LOADED = "touch_skin.loaded";

    /** A fingerprint of the button style folder: names and bytes of its PNGs, none when empty. */
    static String skinHash(File home) {
        try {
            File[] files = new File(home, TOUCH_SKIN).listFiles();
            if (files == null || files.length == 0) return "none";
            java.util.Arrays.sort(files);
            java.security.MessageDigest md = java.security.MessageDigest.getInstance("SHA-1");
            for (File f : files) {
                if (!f.getName().endsWith(".png")) continue;
                md.update(f.getName().getBytes(StandardCharsets.UTF_8));
                md.update(readAll(f));
            }
            StringBuilder out = new StringBuilder();
            for (byte b : md.digest()) out.append(String.format("%02x", b));
            return out.toString();
        } catch (Exception e) {
            return "none";
        }
    }

    private static byte[] readAll(File f) throws java.io.IOException {
        java.io.FileInputStream in = new java.io.FileInputStream(f);
        try {
            java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream();
            byte[] buf = new byte[8192];
            int n;
            while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
            return out.toByteArray();
        } finally {
            in.close();
        }
    }

    /**
     * The game runs in a task of its own (the launcher, singleTask, used to share one with it
     * and closed it whenever it came up). A game that is closing still has its process for a
     * moment, saving the world, and the native side can't start twice in one process: a game
     * started into it hung on a black screen. So it starts once that process is gone: it gets
     * 2 s to end by itself, then it is killed (its exit can hang), and the game starts at most
     * 5 s after the tap.
     */
    private void startGameWhenFree(final int tries) {
        int pid = closingGamePid();
        if (pid != 0 && tries < 20) {
            if (tries == 0) toast(Ui.t("Игра ещё закрывается…", "The game is still closing…"));
            if (tries == 8 || tries == 14) android.os.Process.killProcess(pid);
            new android.os.Handler(android.os.Looper.getMainLooper()).postDelayed(new Runnable() {
                public void run() {
                    startGameWhenFree(tries + 1);
                }
            }, 250);
            return;
        }
        Intent i = new Intent(a, HorizonActivity.class);
        i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        a.startActivity(i);
    }

    /** The game's process while it has no game screen (it is ending), else 0. */
    private int closingGamePid() {
        android.app.ActivityManager am = (android.app.ActivityManager) a.getSystemService(android.content.Context.ACTIVITY_SERVICE);
        if (am == null) return 0;
        try {
            for (android.app.ActivityManager.AppTask t : am.getAppTasks()) {
                android.content.ComponentName base = t.getTaskInfo().baseActivity;
                if (base != null && base.getClassName().endsWith(".HorizonActivity")) return 0;
            }
        } catch (RuntimeException ignored) {
        }
        List<android.app.ActivityManager.RunningAppProcessInfo> ps = am.getRunningAppProcesses();
        if (ps == null) return 0;
        String game = a.getPackageName() + ":game";
        for (android.app.ActivityManager.RunningAppProcessInfo p : ps) {
            if (game.equals(p.processName)) return p.pid;
        }
        return 0;
    }

    // ---- a mod's original jar --------------------------------------------------------------

    private final java.util.concurrent.atomic.AtomicBoolean fetchingJars = new java.util.concurrent.atomic.AtomicBoolean();

    /**
     * What a mod may not carry itself (Create's pictures and models) its manifest names as the original Java jar, by
     * SHA-512, in a [[jar]] table. The game reads it from jars/&lt;sha512&gt;.jar, and the launcher puts it there before the
     * start, as the desktop's does. Those not there yet, of the mods that are on: {mod id, mod name, sha512, url or ""}.
     */
    private List<String[]> missingJars() {
        List<String[]> out = new ArrayList<>();
        Map<String, String> on = modList();
        File[] files = Storage.userFile(a, "horizon-mods").listFiles();
        if (files == null) return out;
        for (File f : files) {
            if (!f.isFile() || !f.getName().toLowerCase(Locale.ROOT).endsWith(".hmod")) continue;
            try (java.util.zip.ZipFile zip = new java.util.zip.ZipFile(f)) {
                ZipEntry manifest = zip.getEntry("horizon-mod.toml");
                if (manifest == null) continue;
                String id = "";
                String name = "";
                String table = "";
                List<String[]> jars = new ArrayList<>();
                for (String line : readEntry(zip, manifest).split("\n")) {
                    String t = line.trim();
                    if (t.startsWith("[")) {
                        table = t;
                        if (t.startsWith("[[jar]]")) jars.add(new String[] {"", "", "", ""});
                    } else if (table.isEmpty() && t.matches("id\\s*=.*")) {
                        id = tomlValue(t);
                    } else if (table.isEmpty() && t.matches("name\\s*=.*")) {
                        name = tomlValue(t);
                    } else if (table.startsWith("[[jar]]") && t.matches("sha512\\s*=.*")) {
                        jars.get(jars.size() - 1)[2] = tomlValue(t).toLowerCase(Locale.ROOT);
                    } else if (table.startsWith("[[jar]]") && t.matches("url\\s*=.*")) {
                        jars.get(jars.size() - 1)[3] = tomlValue(t);
                    }
                }
                if (!"true".equals(on.get(id))) continue;
                for (String[] jar : jars) {
                    if (!jar[2].matches("[0-9a-f]{128}") || jarFile(jar[2]).isFile()) continue;
                    out.add(new String[] {id, name.isEmpty() ? id : name, jar[2], jar[3]});
                }
            } catch (Exception ignored) {
                // A file the game can't read either: it says why itself.
            }
        }
        return out;
    }

    private File jarFile(String sha512) {
        return new File(new File(home(), "jars"), sha512 + ".jar");
    }

    /** The jar is fetched, or its mod switched off and the player told: with the mod on and no jar the game can't start. */
    private void fetchJarOrSwitchOff(String[] jar) {
        if (jarFile(jar[2]).isFile()) return;
        toast(Ui.t("Скачиваю файлы мода «" + jar[1] + "». Это один раз, потом игра запустится сама.",
                "Downloading the files of \"" + jar[1] + "\". This happens once; the game starts by itself after it."));
        try {
            fetchJar(jar[2], jar[3]);
        } catch (Exception e) {
            android.util.Log.w("Horizon", "jar of " + jar[0] + ": " + e);
            setMod(jar[0], false);
            toast(Ui.t("Не удалось скачать файлы мода «" + jar[1] + "». Игра запустится без него; включите мод снова, когда будет интернет.",
                    "Could not download the files of \"" + jar[1] + "\". The game starts without it; switch the mod on again once you are online."));
        }
    }

    /** From `url`, else Modrinth's file of that SHA-512; kept only when the bytes have it. */
    private void fetchJar(String sha512, String url) throws Exception {
        if (url.isEmpty()) {
            JSONArray files;
            java.net.HttpURLConnection c = open("https://api.modrinth.com/v2/version_file/" + sha512 + "?algorithm=sha512");
            try (InputStream in = c.getInputStream()) {
                ByteArrayOutputStream text = new ByteArrayOutputStream();
                byte[] buf = new byte[8192];
                int n;
                while ((n = in.read(buf)) > 0 && text.size() < (1 << 20)) text.write(buf, 0, n);
                files = new JSONObject(new String(text.toByteArray(), StandardCharsets.UTF_8)).getJSONArray("files");
            } finally {
                c.disconnect();
            }
            for (int i = 0; i < files.length(); i++) {
                JSONObject file = files.getJSONObject(i);
                if (sha512.equalsIgnoreCase(file.getJSONObject("hashes").optString("sha512"))) url = file.getString("url");
            }
            if (url.isEmpty()) throw new java.io.IOException("no file of this hash");
        }
        File to = jarFile(sha512);
        File part = new File(to.getParentFile(), sha512 + ".part");
        if (!to.getParentFile().isDirectory() && !to.getParentFile().mkdirs()) throw new java.io.IOException("no jars folder");
        java.security.MessageDigest md = java.security.MessageDigest.getInstance("SHA-512");
        java.net.HttpURLConnection c = open(url);
        try (InputStream in = c.getInputStream(); java.io.OutputStream file = new java.io.FileOutputStream(part)) {
            byte[] buf = new byte[1 << 16];
            long size = 0;
            int n;
            while ((n = in.read(buf)) > 0) {
                size += n;
                if (size > (512L << 20)) throw new java.io.IOException("too big");
                md.update(buf, 0, n);
                file.write(buf, 0, n);
            }
        } catch (Exception e) {
            part.delete();
            throw e;
        } finally {
            c.disconnect();
        }
        StringBuilder hex = new StringBuilder();
        for (byte x : md.digest()) hex.append(String.format(Locale.ROOT, "%02x", x));
        if (!sha512.contentEquals(hex) || !part.renameTo(to)) {
            part.delete();
            throw new java.io.IOException("not the file asked for");
        }
    }

    /** A server that stops answering ends the wait: the player is looking at the launcher. */
    private static java.net.HttpURLConnection open(String url) throws java.io.IOException {
        java.net.HttpURLConnection c = (java.net.HttpURLConnection) new java.net.URL(url).openConnection();
        c.setConnectTimeout(10000);
        c.setReadTimeout(20000);
        c.setInstanceFollowRedirects(true);
        c.setRequestProperty("User-Agent", "Horizon (Android)");
        if (c.getResponseCode() != 200) {
            c.disconnect();
            throw new java.io.IOException("HTTP " + c.getResponseCode());
        }
        return c;
    }

    private void download() {
        final String home = data().getAbsolutePath();
        final String url = SetupActivity.nativeDefaultUrl();
        a.runOnUiThread(new Runnable() {
            public void run() {
                Intent service = new Intent(a, SetupService.class);
                service.putExtra("home", home);
                service.putExtra("url", url);
                if (android.os.Build.VERSION.SDK_INT >= 26) a.startForegroundService(service);
                else a.startService(service);
                a.startProgress();
            }
        });
    }

    private void saveName(String name) {
        String n = name == null ? "" : name.trim();
        if (n.isEmpty() || !ProfileActivity.validName(n)) return;
        try {
            writeFile(new File(home(), "horizon-player.txt"), ("name:" + n + "\n").getBytes(StandardCharsets.UTF_8));
        } catch (Exception e) {
            toast(Ui.t("Не удалось сохранить имя.", "Could not save the name."));
        }
    }

    private void saveSkin(String dataUrl, String arms) {
        int comma = dataUrl.indexOf(',');
        if (comma < 0) return;
        try {
            byte[] raw = android.util.Base64.decode(dataUrl.substring(comma + 1), android.util.Base64.DEFAULT);
            byte[] png = ProfileActivity.normalizeSkin(raw);
            if (png == null) {
                toast(Ui.t("Нужен скин PNG 64×64 или 64×32.", "A 64×64 or 64×32 PNG skin is needed."));
                return;
            }
            writeFile(new File(home(), "horizon-skin.png"), png);
            writeFile(new File(home(), "horizon-skin.txt"),
                    ("model:" + ("slim".equals(arms) ? "slim" : "classic") + "\n").getBytes(StandardCharsets.UTF_8));
        } catch (Exception e) {
            toast(Ui.t("Не удалось сохранить скин.", "Could not save the skin."));
        }
    }

    // ---- settings ----------------------------------------------------------------------

    private void applyPreset(File options, File graphics, String name) throws Exception {
        int distance = 12;
        int simulation = 8;
        String clouds = "fast";
        int particles = 1;
        boolean shadows = true;
        int blend = 1;
        int mipmaps = 2;
        String entityDistance = "0.75";
        boolean leaves = true;
        int weather = 5;
        int lod = 0;
        int resolution = 100;
        boolean opaqueIce = false;
        boolean fxaa = false;
        boolean dither = false;
        boolean dynRes = false;
        int targetFps = 0;
        switch (name == null ? "" : name) {
            case "mobile_balanced":
                distance = 10;
                simulation = 8;
                clouds = "fast";
                particles = 1;
                resolution = 70;
                dynRes = true;
                targetFps = 60;
                break;
            case "mobile_performance":
                distance = 8;
                simulation = 6;
                clouds = "false";
                particles = 2;
                shadows = false;
                blend = 0;
                mipmaps = 0;
                entityDistance = "0.5";
                leaves = false;
                weather = 3;
                resolution = 55;
                dynRes = true;
                targetFps = 60;
                break;
            case "full_performance":
                distance = 6;
                simulation = 5;
                clouds = "false";
                particles = 2;
                shadows = false;
                blend = 0;
                mipmaps = 0;
                entityDistance = "0.5";
                leaves = false;
                weather = 3;
                opaqueIce = true;
                resolution = 75;
                break;
            case "performance":
                distance = 8;
                simulation = 6;
                clouds = "false";
                particles = 2;
                shadows = false;
                blend = 0;
                mipmaps = 0;
                entityDistance = "0.5";
                leaves = false;
                weather = 3;
                break;
            case "balanced":
                break;
            case "quality":
                distance = 16;
                simulation = 12;
                clouds = "true";
                particles = 0;
                blend = 2;
                mipmaps = 4;
                entityDistance = "1.0";
                weather = 10;
                lod = 64;
                fxaa = true;
                break;
            case "ultra":
                distance = 24;
                simulation = 12;
                clouds = "true";
                particles = 0;
                blend = 3;
                mipmaps = 4;
                entityDistance = "1.5";
                weather = 10;
                lod = 128;
                fxaa = true;
                dither = true;
                break;
            case "custom":
                setKey(graphics, "preset", "custom");
                return;
            default:
                return;
        }
        setKey(graphics, "preset", name);
        setKey(options, "renderDistance", String.valueOf(distance));
        setKey(options, "simulationDistance", String.valueOf(simulation));
        setKey(options, "renderClouds", clouds);
        setKey(options, "particles", String.valueOf(particles));
        setKey(options, "entityShadows", String.valueOf(shadows));
        setKey(options, "biomeBlendRadius", String.valueOf(blend));
        setKey(options, "mipmapLevels", String.valueOf(mipmaps));
        setKey(options, "entityDistanceScaling", entityDistance);
        setKey(options, "cutoutLeaves", String.valueOf(leaves));
        setKey(options, "weatherRadius", String.valueOf(weather));
        setKey(graphics, "lodDistance", String.valueOf(lod));
        setKey(graphics, "caveCulling", "true");
        setKey(graphics, "gpuCulling", "auto");
        setKey(graphics, "entityCulling", "async");
        setKey(graphics, "particleCulling", "async");
        setKey(graphics, "opaqueIce", String.valueOf(opaqueIce));
        setKey(graphics, "blockEntityCache", "true");
        setKey(graphics, "chunkUpdates", "0");
        setKey(graphics, "uploadBudgetKiB", "0");
        setKey(graphics, "sky", "true");
        setKey(graphics, "fog", "true");
        setKey(graphics, "weather", "true");
        setKey(graphics, "animatedTextures", "true");
        setKey(graphics, "ditherCutoutMips", String.valueOf(dither));
        setKey(graphics, "resolutionScale", String.valueOf(resolution));
        setKey(graphics, "dynamicResolution", dynRes ? "true" : "false");
        if (targetFps > 0) setKey(graphics, "targetFps", String.valueOf(targetFps));
        setKey(graphics, "fxaa", String.valueOf(fxaa));
        setKey(graphics, "taa", "false");
        setKey(graphics, "upscaling", "native");
        // Frame generation is a launcher-only toggle; presets do not change it.
    }

    private void setSetting(String key, String value) {
        try {
            File options = new File(home(), "options.txt");
            File graphics = new File(home(), "horizon-graphics.txt");
            switch (key) {
                case "hideNav":
                    Files.write(new File(a.getFilesDir(), "navbar.txt").toPath(), ("true".equals(value) ? "hide\n" : "show\n").getBytes(StandardCharsets.UTF_8));
                    return;
                case "cutout":
                    Files.write(new File(a.getFilesDir(), "cutout.txt").toPath(), ((value.equals("never") || value.equals("always") ? value : "short") + "\n").getBytes(StandardCharsets.UTF_8));
                    a.runOnUiThread(new Runnable() { public void run() { HorizonActivity.applyCutout(a); } });
                    return;
                case "viaHorizon": {
                    // ViaHorizon (joining 1.20.2-26.2 servers): the game reads files/viahorizon.txt at start.
                    File via = new File(a.getFilesDir(), "viahorizon.txt");
                    if ("true".equals(value)) Files.write(via.toPath(), "on\n".getBytes(StandardCharsets.UTF_8));
                    else via.delete();
                    return;
                }
                case "renderer":
                    setKey(graphics, "graphicsApi", value.equals("opengl") ? "opengl" : value.equals("vulkan") ? "vulkan" : "auto");
                    break;
                case "distance":
                    setKey(options, "renderDistance", clamp(value, 2, 32));
                    break;
                case "fps": {
                    int fps = intOf(value, 120);
                    setKey(options, "maxFps", String.valueOf(Math.max(10, Math.min(260, fps))));
                    setKey(graphics, "targetFps", String.valueOf(Math.max(30, Math.min(240, fps))));
                    break;
                }
                case "resolution":
                    setKey(graphics, "resolutionScale", clamp(value, 50, 200));
                    break;
                case "preset":
                    applyPreset(options, graphics, value);
                    break;
                case "ao":
                    setKey(options, "ao", value);
                    break;
                case "clouds":
                    setKey(options, "renderClouds", value);
                    break;
                case "particles":
                    setKey(options, "particles", clamp(value, 0, 2));
                    break;
                case "guiScale":
                    setKey(options, "guiScale", clamp(value, 0, 4));
                    break;
                case "vsync":
                    setKey(options, "enableVsync", value);
                    break;
                case "lodDistance":
                    setKey(graphics, "lodDistance", clamp(value, 0, 4096));
                    break;
                case "frameGeneration":
                    setKey(graphics, "frameGeneration", frameGeneration(value));
                    break;
                case "dynamicResolution":
                    setKey(graphics, "dynamicResolution", "true".equals(value) ? "true" : "false");
                    break;
                case "targetFps":
                    setKey(graphics, "targetFps", clamp(value, 30, 240));
                    break;
                case "font":
                    prefs().edit().putString("font", value).apply();
                    break;
                case "language":
                    prefs().edit().putString("lang", value).apply();
                    break;
                default:
                    break;
            }
        } catch (Exception e) {
            toast(Ui.t("Не удалось записать настройку.", "Could not write the setting."));
        }
    }

    private static String clamp(String value, int lo, int hi) {
        return String.valueOf(Math.max(lo, Math.min(hi, intOf(value, lo))));
    }

    // ---- mods and packs ----------------------------------------------------------------

    /** The three folders' files: {file, folder, id, name, kind}. */
    private List<String[]> modFiles() {
        List<String[]> out = new ArrayList<>();
        String[][] dirs = {{"mods", "native"}, {"horizon-native-mods", "native"}, {"horizon-mods", "content"}};
        for (String[] d : dirs) {
            File dir = Storage.userFile(a, d[0]);
            File[] files = dir.listFiles();
            if (files == null) continue;
            Arrays.sort(files, new Comparator<File>() {
                public int compare(File x, File y) {
                    return x.getName().compareToIgnoreCase(y.getName());
                }
            });
            for (File f : files) {
                String lower = f.getName().toLowerCase(Locale.ROOT);
                if (!f.isFile() || !(lower.endsWith(".hnmod") || lower.endsWith(".hmod"))) continue;
                String id = "";
                String name = "";
                try {
                    Map<String, String> manifest = manifestOf(f);
                    id = manifest.getOrDefault("id", "");
                    name = manifest.getOrDefault("name", "");
                } catch (Exception ignored) {
                }
                out.add(new String[] {f.getName(), d[0], id, name, d[1]});
            }
        }
        return out;
    }

    /** The id/name of a mod file's manifest (native's JSON or content's TOML). */
    private static Map<String, String> manifestOf(File file) throws Exception {
        Map<String, String> out = new LinkedHashMap<>();
        try (java.util.zip.ZipFile zip = new java.util.zip.ZipFile(file)) {
            ZipEntry nativeManifest = zip.getEntry("horizon-native.json");
            if (nativeManifest != null) {
                JSONObject o = new JSONObject(readEntry(zip, nativeManifest));
                out.put("id", o.optString("id", ""));
            }
            ZipEntry contentManifest = zip.getEntry("horizon-mod.toml");
            if (contentManifest != null) {
                for (String line : readEntry(zip, contentManifest).split("\n")) {
                    String t = line.trim();
                    // The mod's own id and name come before the first table: a [[jar]] has an id too.
                    if (t.startsWith("[")) break;
                    if (t.startsWith("id")) out.put("id", tomlValue(t));
                    else if (t.startsWith("name")) out.put("name", tomlValue(t));
                }
            }
        }
        return out;
    }

    private static String tomlValue(String line) {
        int eq = line.indexOf('=');
        if (eq < 0) return "";
        String v = line.substring(eq + 1).trim();
        if (v.startsWith("\"")) {
            int end = v.indexOf('"', 1);
            return end > 0 ? v.substring(1, end) : "";
        }
        return v;
    }

    private static String readEntry(java.util.zip.ZipFile zip, ZipEntry e) throws Exception {
        try (InputStream in = zip.getInputStream(e)) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buf = new byte[8192];
            int n;
            while ((n = in.read(buf)) > 0) {
                out.write(buf, 0, n);
                if (out.size() > (1 << 20)) throw new Exception("manifest too big");
            }
            return new String(out.toByteArray(), StandardCharsets.UTF_8);
        }
    }

    /** `horizon-mods.txt` as id → "true"/"false". */
    private Map<String, String> modList() {
        Map<String, String> out = new LinkedHashMap<>();
        File f = new File(home(), "horizon-mods.txt");
        if (!f.isFile()) return out;
        try {
            for (String line : new String(Files.readAllBytes(f.toPath()), StandardCharsets.UTF_8).split("\n")) {
                int colon = line.indexOf(':');
                if (colon <= 0) continue;
                String key = line.substring(0, colon).trim();
                if (!key.startsWith("mod.")) continue;
                out.put(key.substring(4), line.substring(colon + 1).trim());
            }
        } catch (Exception ignored) {
        }
        return out;
    }

    private void setMod(String id, boolean enabled) {
        if (id.isEmpty()) return;
        File f = new File(home(), "horizon-mods.txt");
        List<String> lines = new ArrayList<>();
        boolean found = false;
        try {
            if (f.isFile()) {
                for (String line : new String(Files.readAllBytes(f.toPath()), StandardCharsets.UTF_8).split("\n")) {
                    if (line.trim().isEmpty()) continue;
                    if (line.startsWith("mod." + id + ":")) {
                        lines.add("mod." + id + ":" + enabled);
                        found = true;
                    } else {
                        lines.add(line);
                    }
                }
            }
            if (!found) lines.add("mod." + id + ":" + enabled);
            StringBuilder text = new StringBuilder();
            for (String line : lines) text.append(line).append('\n');
            writeFile(f, text.toString().getBytes(StandardCharsets.UTF_8));
        } catch (Exception e) {
            toast(Ui.t("Не удалось переключить мод.", "Could not switch the mod."));
        }
    }

    private void removeFile(String folder, String file) {
        if (file.isEmpty() || file.contains("/") || file.contains("..")) return;
        if (!Arrays.asList("mods", "horizon-mods", "horizon-native-mods", "shaderpacks", "resourcepacks").contains(folder)) return;
        File f = new File(Storage.userFile(a, folder), file);
        if (!f.isFile() || !f.delete()) {
            toast(Ui.t("Не удалось удалить файл.", "Could not delete the file."));
            throw new RuntimeException("delete failed");
        }
    }

    // ---- folders -----------------------------------------------------------------------

    private void openFolder(final String rel) {
        a.runOnUiThread(new Runnable() {
            public void run() {
                String authority = "dev.horizonlab.horizon.documents";
                Uri root = android.provider.DocumentsContract.buildRootUri(authority, "horizon");
                List<Intent> tries = new ArrayList<>();
                if (rel != null && !rel.isEmpty() && !rel.contains("..")) {
                    Intent dir = new Intent(Intent.ACTION_VIEW);
                    dir.setDataAndType(android.provider.DocumentsContract.buildDocumentUri(authority, "root:" + rel),
                            android.provider.DocumentsContract.Document.MIME_TYPE_DIR);
                    tries.add(dir);
                }
                Intent top = new Intent(Intent.ACTION_VIEW);
                top.setData(root);
                tries.add(top);
                for (Intent i : tries) {
                    i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_GRANT_READ_URI_PERMISSION);
                    try {
                        a.startActivity(i);
                        return;
                    } catch (Exception ignored) {
                    }
                }
                toast(Ui.t("Нет приложения «Файлы». Папка: ", "No Files app. The folder: ") + home());
            }
        });
    }

    /** Asks for all-files access (the shared Horizon folder), then moves the game folder there. */
    private void setFolder(String kind) {
        final boolean shared = "shared".equals(kind);
        a.runOnUiThread(new Runnable() {
            public void run() {
                if (shared && !Storage.granted(a)) {
                    a.askAllFiles();
                    return;
                }
                a.moveGameFolder(shared);
            }
        });
    }

    // ---- picking and installing files --------------------------------------------------

    private void pick(String kind, String id) {
        pickKind = kind;
        pickId = id;
        if ("worldFolder".equals(kind)) a.pickFolder(kind);
        else a.pickFile(kind);
    }

    /** The picker came back: install what was chosen and answer the page. */
    void picked(Uri uri) {
        String kind = pickKind;
        String id = pickId;
        pickKind = null;
        pickId = null;
        if (uri == null || kind == null) {
            if (id != null) a.respond(id, errorJson("cancelled"));
            return;
        }
        JSONObject result = new JSONObject();
        try {
            switch (kind) {
                case "mod":
                case "pack":
                    result = installPack(uri);
                    break;
                case "derived":
                    result = installDerived(uri);
                    break;
                case "skin": {
                    byte[] png = ProfileActivity.normalizeSkin(readBytes(uri, 4 << 20));
                    if (png == null) throw new Exception(Ui.t("Нужен PNG 64×64 или 64×32.", "A 64×64 or 64×32 PNG is needed."));
                    result.put("png", "data:image/png;base64," + android.util.Base64.encodeToString(png, android.util.Base64.NO_WRAP));
                    break;
                }
                case "layout": {
                    result.put("text", readAll(uri, 1 << 20));
                    break;
                }
                case "buttonImage": {
                    byte[] png = readBytes(uri, 1 << 20);
                    if (png.length < 8 || png[1] != 'P' || png[2] != 'N' || png[3] != 'G') throw new Exception(Ui.t("Нужен PNG.", "A PNG is needed."));
                    result.put("png", "data:image/png;base64," + android.util.Base64.encodeToString(png, android.util.Base64.NO_WRAP));
                    break;
                }
                case "font": {
                    byte[] bytes = readBytes(uri, 16 << 20);
                    String name = displayName(uri);
                    String lower = name.toLowerCase(Locale.ROOT);
                    String ext = lower.endsWith(".woff2") ? "woff2" : lower.endsWith(".woff") ? "woff" : lower.endsWith(".otf") ? "otf" : "ttf";
                    writeFile(new File(internal(), "launcher-font." + ext), bytes);
                    prefs().edit().putString("fontFile", "launcher-font." + ext).apply();
                    result.put("ok", true);
                    result.put("base64", android.util.Base64.encodeToString(bytes, android.util.Base64.NO_WRAP));
                    result.put("type", ext.equals("otf") ? "font/otf" : ext.equals("woff2") ? "font/woff2" : "font/ttf");
                    break;
                }
                case "world": {
                    result = importWorld(uri);
                    break;
                }
                case "worldFolder": {
                    result = importWorldFolder(uri);
                    break;
                }
                default:
                    throw new Exception("unknown pick");
            }
        } catch (Exception e) {
            result = new JSONObject();
            try {
                result.put("error", e.getMessage() == null ? "failed" : e.getMessage());
            } catch (Exception ignored) {
            }
        }
        if (id != null) a.respond(id, result.toString());
        pushState();
    }

    /** A mod or pack, by its name and what a zip holds (docs/mods.md, docs/shaders.md). */
    private JSONObject installPack(Uri uri) throws Exception {
        String name = displayName(uri);
        if (!safeName(name)) throw new Exception(Ui.t("плохое имя файла", "bad file name"));
        File staging = new File(home(), name + ".part");
        copy(uri, staging, 64L << 20);
        String lower = name.toLowerCase(Locale.ROOT);
        String folder;
        String message;
        if (lower.endsWith(".hnmod")) {
            folder = "mods";
            message = Ui.t("Мод установлен. Перезапустите игру.", "Mod installed. Restart the game.");
        } else if (lower.endsWith(".hmod")) {
            folder = "horizon-mods";
            message = Ui.t("Мод установлен. Включите его здесь.", "Mod installed. Turn it on here.");
        } else if (lower.endsWith(".hshader")) {
            folder = "shaderpacks";
            message = Ui.t("Шейдерпак установлен. Перезапустите игру.", "Shader pack installed. Restart the game.");
        } else if (isZip(staging)) {
            if (zipHas(staging, "horizon-shaders.toml") || zipHas(staging, "shaders/")) {
                folder = "shaderpacks";
                message = Ui.t("Шейдерпак установлен. Перезапустите игру.", "Shader pack installed. Restart the game.");
            } else if (zipHas(staging, "horizon-native.json") || zipHas(staging, "horizon-mod.toml")) {
                folder = "mods";
                message = Ui.t("Мод установлен. Перезапустите игру.", "Mod installed. Restart the game.");
            } else if (zipHas(staging, "pack.mcmeta")) {
                folder = "resourcepacks";
                message = Ui.t("Ресурспак установлен. Перезапустите игру.", "Resource pack installed. Restart the game.");
            } else {
                staging.delete();
                throw new Exception(Ui.t("в архиве нет мода, шейдера или ресурспака", "the zip holds no mod, shader or resource pack"));
            }
        } else {
            staging.delete();
            throw new Exception(Ui.t("это не .hnmod, .hmod, .hshader или zip", "not a .hnmod, .hmod, .hshader or zip"));
        }
        File dir = Storage.userFile(a, folder);
        dir.mkdirs();
        File out = new File(dir, name);
        if (!staging.renameTo(out)) {
            out.delete();
            if (!staging.renameTo(out)) {
                staging.delete();
                throw new Exception(Ui.t("не удалось записать файл", "could not write the file"));
            }
        }
        JSONObject o = new JSONObject();
        o.put("ok", true);
        o.put("folder", folder);
        o.put("message", message);
        return o;
    }

    private JSONObject installDerived(Uri uri) throws Exception {
        File tmp = new File(data(), "horizon-derived.zip.part");
        copy(uri, tmp, 4L << 30);
        File dst = new File(data(), "horizon-derived.zip");
        if (dst.exists() && !dst.delete()) throw new Exception("delete failed");
        if (!tmp.renameTo(dst)) throw new Exception("rename failed");
        JSONObject o = new JSONObject();
        o.put("ok", true);
        o.put("message", Ui.t("Архив на месте. Нажмите «Загрузить».", "The archive is in place. Tap Download."));
        return o;
    }

    private JSONObject importWorld(Uri uri) throws Exception {
        String name = displayName(uri);
        if (name.toLowerCase(Locale.ROOT).endsWith(".zip")) name = name.substring(0, name.length() - 4);
        File tmp = new File(internal(), ".import-" + System.nanoTime());
        tmp.mkdirs();
        try (ZipInputStream zip = new ZipInputStream(new FileInputStream(copyToTemp(uri)))) {
            ZipEntry e;
            while ((e = zip.getNextEntry()) != null) {
                String entry = e.getName().replace('\\', '/');
                if (entry.startsWith("/") || entry.contains("..")) continue;
                File out = new File(tmp, entry);
                if (!out.getCanonicalPath().startsWith(tmp.getCanonicalPath())) continue;
                if (e.isDirectory()) {
                    out.mkdirs();
                } else {
                    out.getParentFile().mkdirs();
                    try (OutputStream o = new FileOutputStream(out)) {
                        byte[] buf = new byte[1 << 16];
                        int n;
                        while ((n = zip.read(buf)) > 0) o.write(buf, 0, n);
                    }
                }
            }
        } catch (Exception e) {
            deleteTree(tmp);
            throw e;
        }
        return finishWorldImport(tmp, name);
    }

    private JSONObject importWorldFolder(Uri uri) throws Exception {
        String name = treeName(uri);
        File tmp = new File(internal(), ".import-folder-" + System.nanoTime());
        tmp.mkdirs();
        try {
            copyDocumentTree(uri, tmp, 4L << 30);
        } catch (Exception e) {
            deleteTree(tmp);
            throw e;
        }
        return finishWorldImport(tmp, name);
    }

    private JSONObject finishWorldImport(File tmp, String label) throws Exception {
        String name = label == null ? "" : label.trim();
        if (name.isEmpty()) name = "Imported world";
        name = name.replaceAll("[\\\\/:*?\"<>|\\x00-\\x1f]", "_");
        File saves = Storage.userFile(a, "saves");
        saves.mkdirs();
        File target = new File(saves, name);
        for (int i = 2; target.exists() && i < 100; i++) target = new File(saves, name + " (" + i + ")");
        File content = tmp;
        File[] kids = tmp.listFiles();
        if (kids != null && !new File(tmp, "level.dat").isFile()) {
            for (File k : kids) {
                if (k.isDirectory() && new File(k, "level.dat").isFile()) {
                    content = k;
                    break;
                }
            }
        }
        if (!new File(content, "level.dat").isFile()) {
            deleteTree(tmp);
            throw new Exception(Ui.t("выбранный файл не содержит мир (level.dat)", "the selection holds no world (level.dat)"));
        }
        if (!content.renameTo(target)) {
            copyTree(content, target);
            deleteTree(tmp);
        }
        JSONObject o = new JSONObject();
        o.put("ok", true);
        o.put("name", target.getName());
        o.put("message", Ui.t("Мир импортирован: ", "World imported: ") + target.getName());
        return o;
    }

    private String treeName(Uri uri) {
        try {
            String id = android.provider.DocumentsContract.getTreeDocumentId(uri);
            int colon = id.lastIndexOf(':');
            return colon >= 0 ? id.substring(colon + 1) : id;
        } catch (Exception e) {
            return displayName(uri);
        }
    }

    private void copyDocumentTree(Uri tree, File dst, long max) throws Exception {
        String root = android.provider.DocumentsContract.getTreeDocumentId(tree);
        copyDocumentChildren(tree, root, dst, max, new long[1]);
    }

    private void copyDocumentChildren(Uri tree, String id, File dst, long max, long[] total) throws Exception {
        Uri children = android.provider.DocumentsContract.buildChildDocumentsUriUsingTree(tree, id);
        String[] columns = new String[] {
                android.provider.DocumentsContract.Document.COLUMN_DOCUMENT_ID,
                android.provider.DocumentsContract.Document.COLUMN_DISPLAY_NAME,
                android.provider.DocumentsContract.Document.COLUMN_MIME_TYPE
        };
        android.database.Cursor c = a.getContentResolver().query(children, columns, null, null, null);
        if (c == null) throw new Exception(Ui.t("папка не открылась", "the folder did not open"));
        try {
            while (c.moveToNext()) {
                String childId = c.getString(0);
                String name = c.getString(1);
                String mime = c.getString(2);
                if (childId == null || name == null || !safeName(name)) continue;
                Uri child = android.provider.DocumentsContract.buildDocumentUriUsingTree(tree, childId);
                File out = new File(dst, name);
                if (android.provider.DocumentsContract.Document.MIME_TYPE_DIR.equals(mime)) {
                    out.mkdirs();
                    copyDocumentChildren(tree, childId, out, max, total);
                } else {
                    copy(child, out, max - total[0]);
                    total[0] += out.length();
                }
            }
        } finally {
            c.close();
        }
    }

    private File copyToTemp(Uri uri) throws Exception {
        File tmp = new File(internal(), "import-world.zip");
        copy(uri, tmp, 4L << 30);
        return tmp;
    }

    private File world(String name) throws Exception {
        if (name == null || !safeName(name) || name.contains("..")) {
            throw new Exception(Ui.t("Некорректное имя мира", "Invalid world name"));
        }
        File world = new File(Storage.userFile(a, "saves"), name);
        if (!world.isDirectory()) throw new Exception(Ui.t("Мир не найден", "World not found"));
        return world;
    }

    private void exportWorld(final String name, final String id) {
        final File world;
        try {
            world = world(name);
        } catch (Exception e) {
            if (id != null) a.respond(id, errorJson(e.getMessage()));
            return;
        }
        new Thread(new Runnable() {
            public void run() {
                JSONObject result = new JSONObject();
                try {
                    File zip = new File(a.getCacheDir(), "world-" + System.nanoTime() + ".zip");
                    zipTree(world, zip);
                    String zipName = safeName(name) ? name + ".zip" : "world.zip";
                    File saved = saveToDownloads(zipName, "application/zip", zip);
                    result.put("ok", true);
                    result.put("path", "Download/Horizon/" + saved.getName());
                    result.put("name", saved.getName());
                    result.put("message", Ui.t("Мир экспортирован: ", "World exported: ") + saved.getName());
                } catch (Exception e) {
                    try {
                        result.put("error", e.getMessage() == null ? "failed" : e.getMessage());
                    } catch (Exception ignored) {
                    }
                }
                if (id != null) a.respond(id, result.toString());
            }
        }, "horizon-world-zip").start();
    }

    private void deleteWorld(String name) throws Exception {
        File world = world(name);
        if (!deleteTree(world)) {
            throw new Exception(Ui.t("Не удалось удалить мир.", "Could not delete the world."));
        }
    }

    private void renameWorld(String name, String to) throws Exception {
        File from = world(name);
        if (to == null || !safeName(to) || to.contains("..")) {
            throw new Exception(Ui.t("Некорректное имя мира", "Invalid world name"));
        }
        File dst = new File(Storage.userFile(a, "saves"), to);
        if (dst.exists()) throw new Exception(Ui.t("Мир с таким именем уже есть.", "A world with that name already exists."));
        if (!from.renameTo(dst)) {
            throw new Exception(Ui.t("Не удалось переименовать мир.", "Could not rename the world."));
        }
    }

    private void fontData(final String id) {
        final String name = prefs().getString("fontFile", "");
        new Thread(new Runnable() {
            public void run() {
                JSONObject o = new JSONObject();
                try {
                    File f = new File(internal(), name);
                    if (name.isEmpty() || !f.isFile()) throw new Exception("none");
                    o.put("base64", android.util.Base64.encodeToString(Files.readAllBytes(f.toPath()), android.util.Base64.NO_WRAP));
                    o.put("type", name.endsWith(".otf") ? "font/otf" : name.endsWith(".woff2") ? "font/woff2" : "font/ttf");
                } catch (Exception e) {
                    try {
                        o.put("error", "none");
                    } catch (Exception ignored) {
                    }
                }
                if (id != null) a.respond(id, o.toString());
            }
        }, "horizon-font").start();
    }

    // ---- layout ------------------------------------------------------------------------

    private void saveLayout(String name, JSONObject layout) {
        if (layout == null) return;
        try {
            writeFile(new File(home(), TouchLayoutFile.FILE), TouchLayoutFile.toNative(layout).getBytes(StandardCharsets.UTF_8));
            writeFile(new File(home(), TouchLayoutFile.BUTTONS), TouchLayoutFile.buttons(layout).getBytes(StandardCharsets.UTF_8));
            prefs().edit().putString("layoutName", name).apply();
        } catch (Exception e) {
            toast(Ui.t("Не удалось сохранить раскладку: ", "Could not save the layout: ") + e.getMessage());
        }
    }


    /**
     * Bedrock's button textures for the launcher: downloads one PNG of Mojang's public
     * bedrock-samples (textures/ui or textures/gui/controls) on the app side, so the page does not
     * depend on the WebView being able to fetch and read cross-origin images. Answers
     * { png: base64 } or { error }. Nothing is bundled in the APK.
     */
    private void fetchTexture(String path, final String id) {
        final String p = path == null ? "" : path;
        new Thread(new Runnable() {
            public void run() {
                JSONObject result = new JSONObject();
                try {
                    if (!p.matches("(ui|gui/controls)/[A-Za-z0-9_-]{1,48}\\.png")) throw new java.io.IOException("bad path");
                    byte[] png = null;
                    Exception last = null;
                    String[] urls = {
                        "https://raw.githubusercontent.com/Mojang/bedrock-samples/main/resource_pack/textures/" + p,
                        "https://cdn.jsdelivr.net/gh/Mojang/bedrock-samples@main/resource_pack/textures/" + p
                    };
                    for (String u : urls) {
                        try {
                            java.net.HttpURLConnection c = (java.net.HttpURLConnection) new java.net.URL(u).openConnection();
                            c.setConnectTimeout(10000);
                            c.setReadTimeout(15000);
                            c.setInstanceFollowRedirects(true);
                            if (c.getResponseCode() != 200) throw new java.io.IOException("HTTP " + c.getResponseCode());
                            ByteArrayOutputStream bos = new ByteArrayOutputStream();
                            try (InputStream in = c.getInputStream()) {
                                byte[] buf = new byte[8192];
                                int n;
                                while ((n = in.read(buf)) > 0) {
                                    bos.write(buf, 0, n);
                                    if (bos.size() > 256 * 1024) throw new java.io.IOException("too big");
                                }
                            } finally {
                                c.disconnect();
                            }
                            png = bos.toByteArray();
                            break;
                        } catch (Exception e) {
                            last = e;
                        }
                    }
                    if (png == null) throw last != null ? last : new java.io.IOException("no data");
                    result.put("png", android.util.Base64.encodeToString(png, android.util.Base64.NO_WRAP));
                } catch (Exception e) {
                    try { result.put("error", String.valueOf(e.getMessage())); } catch (Exception ignored) { }
                }
                if (id != null) {
                    final String json = result.toString();
                    a.runOnUiThread(new Runnable() {
                        public void run() {
                            a.respond(id, json);
                        }
                    });
                }
            }
        }, "horizon-texture").start();
    }

    /** The game folder's button set (`touch_skin/`), read by the game when it starts. */
    static final String TOUCH_SKIN = "touch_skin";

    /**
     * Applies a button set: `images` maps a control's texture name (`jump`, `up`, ...) to a PNG
     * as base64. The folder is emptied first, so the standard set is an empty map.
     */
    private void saveTouchSkin(JSONObject images) {
        File dir = new File(home(), TOUCH_SKIN);
        try {
            File[] old = dir.listFiles();
            if (old != null) for (File f : old) f.delete();
            if (images == null || images.length() == 0) return;
            if (!dir.isDirectory() && !dir.mkdirs()) throw new java.io.IOException(dir.getPath());
            java.util.Iterator<String> names = images.keys();
            int written = 0;
            while (names.hasNext() && written < 64) {
                String name = names.next();
                if (!name.matches("[A-Za-z0-9_-]{1,32}")) continue;
                String text = images.optString(name, "");
                int comma = text.indexOf(',');
                if (text.startsWith("data:") && comma > 0) text = text.substring(comma + 1);
                byte[] png = android.util.Base64.decode(text, android.util.Base64.DEFAULT);
                // A PNG, at most 256 KB: the game checks the size again.
                if (png.length < 8 || png.length > 256 * 1024 || png[1] != 'P' || png[2] != 'N' || png[3] != 'G') continue;
                writeFile(new File(dir, name + ".png"), png);
                written++;
            }
        } catch (Exception e) {
            toast(Ui.t("Не удалось применить текстуры кнопок: ", "Could not apply the button textures: ") + e.getMessage());
        }
    }

    private String padBinds() {
        JSONArray out = new JSONArray();
        Map<String, String> saved = readKeyFile(new File(home(), PAD_FILE));
        for (String action : PAD_ACTIONS) {
            String button = saved.get("bind_" + action);
            if (button == null || !isPadButton(button)) continue;
            try {
                JSONObject row = new JSONObject();
                row.put("action", action);
                row.put("button", button);
                out.put(row);
            } catch (Exception ignored) {
            }
        }
        try {
            return new JSONObject().put("binds", out).toString();
        } catch (Exception e) {
            return "{}";
        }
    }

    private void setPadBind(String action, String button) throws Exception {
        boolean known = false;
        for (String a : PAD_ACTIONS) if (a.equals(action)) known = true;
        if (!known) throw new Exception("action");
        if (!isPadButton(button)) throw new Exception("button");
        if (action.equals("pad.radial") && button.equals("east")) throw new Exception("button");
        File file = new File(home(), PAD_FILE);
        setKey(file, "bindLayout", "2");
        setKey(file, "bind_" + action, button);
    }

    private static boolean isPadButton(String button) {
        for (String b : PAD_BUTTONS) if (b.equals(button)) return true;
        return false;
    }

    // ---- files -------------------------------------------------------------------------

    private static boolean safeName(String name) {
        if (name.isEmpty() || name.length() > 120) return false;
        if (name.equals(".") || name.equals("..")) return false;
        for (int i = 0; i < name.length(); i++) {
            char c = name.charAt(i);
            if (c == '/' || c == '\\' || c < 32) return false;
        }
        return true;
    }

    private static boolean isZip(File file) {
        try (InputStream in = new FileInputStream(file)) {
            byte[] b = new byte[4];
            return in.read(b) == 4 && b[0] == 'P' && b[1] == 'K';
        } catch (Exception e) {
            return false;
        }
    }

    private static boolean zipHas(File file, String prefix) {
        try (ZipInputStream z = new ZipInputStream(new FileInputStream(file))) {
            ZipEntry e;
            while ((e = z.getNextEntry()) != null) {
                String n = e.getName().replace('\\', '/');
                if (n.equals(prefix) || n.startsWith(prefix)) return true;
            }
        } catch (Exception ignored) {
        }
        return false;
    }

    private void shareBytes(String name, String mime, String base64, final boolean save, final String id) {
        final String safe = safeName(name) ? name : "horizon";
        final byte[] bytes = android.util.Base64.decode(base64, android.util.Base64.DEFAULT);
        new Thread(new Runnable() {
            public void run() {
                JSONObject result = new JSONObject();
                try {
                    File out;
                    if (save) {
                        out = saveToDownloads(safe, mime, bytes);
                    } else {
                        // The same folder LogShare's provider serves (cache/logs-share).
                        File dir = new File(a.getCacheDir(), "logs-share");
                        dir.mkdirs();
                        out = new File(dir, safe);
                        try (OutputStream o = new FileOutputStream(out)) {
                            o.write(bytes);
                        }
                    }
                    if (!save) {
                        Uri uri = Uri.parse("content://" + LogShare.AUTHORITY + "/" + out.getName());
                        final Intent send = new Intent(Intent.ACTION_SEND);
                        send.setType(mime);
                        send.putExtra(Intent.EXTRA_STREAM, uri);
                        send.putExtra(Intent.EXTRA_SUBJECT, safe);
                        send.setClipData(android.content.ClipData.newRawUri(safe, uri));
                        send.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
                        a.runOnUiThread(new Runnable() {
                            public void run() {
                                a.startActivity(Intent.createChooser(send, safe));
                            }
                        });
                    }
                    result.put("ok", true);
                    result.put("path", save ? "Download/Horizon/" + safe : out.getAbsolutePath());
                } catch (Exception e) {
                    try {
                        result.put("error", e.getMessage() == null ? "failed" : e.getMessage());
                    } catch (Exception ignored) {
                    }
                }
                if (id != null) a.respond(id, result.toString());
            }
        }, "horizon-share").start();
    }

    private File saveToDownloads(String name, String mime, byte[] bytes) throws Exception {
        File dir0 = new File(a.getCacheDir(), "share");
        dir0.mkdirs();
        File f = new File(dir0, name);
        writeFile(f, bytes);
        return publishDownload(name, mime, f);
    }

    private File saveToDownloads(String name, String mime, File source) throws Exception {
        File dir0 = new File(a.getCacheDir(), "share");
        dir0.mkdirs();
        File f = new File(dir0, name);
        copyFile(source, f);
        return publishDownload(name, mime, f);
    }

    private File publishDownload(String name, String mime, File f) throws Exception {
        if (android.os.Build.VERSION.SDK_INT >= 29) {
            android.content.ContentValues v = new android.content.ContentValues();
            v.put(android.provider.MediaStore.MediaColumns.DISPLAY_NAME, name);
            v.put(android.provider.MediaStore.MediaColumns.MIME_TYPE, mime);
            v.put(android.provider.MediaStore.MediaColumns.RELATIVE_PATH, "Download/Horizon");
            Uri item = a.getContentResolver().insert(android.provider.MediaStore.Downloads.EXTERNAL_CONTENT_URI, v);
            if (item == null) throw new Exception("MediaStore");
            try (OutputStream out = a.getContentResolver().openOutputStream(item); InputStream in = new FileInputStream(f)) {
                byte[] buf = new byte[1 << 15];
                int n;
                while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
            }
        } else {
            File dir = new File(android.os.Environment.getExternalStoragePublicDirectory(
                    android.os.Environment.DIRECTORY_DOWNLOADS), "Horizon");
            dir.mkdirs();
            try (InputStream in = new FileInputStream(f); OutputStream out = new FileOutputStream(new File(dir, name))) {
                byte[] buf = new byte[1 << 15];
                int n;
                while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
            }
        }
        return f;
    }

    private static void copyFile(File from, File to) throws Exception {
        try (InputStream in = new FileInputStream(from); OutputStream out = new FileOutputStream(to)) {
            byte[] buf = new byte[1 << 16];
            int n;
            while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
        }
    }

    private void zipTree(File from, File zip) throws Exception {
        try (java.util.zip.ZipOutputStream out = new java.util.zip.ZipOutputStream(new FileOutputStream(zip))) {
            zipInto(out, from, "");
        }
    }

    private void zipInto(java.util.zip.ZipOutputStream out, File dir, String prefix) throws Exception {
        File[] kids = dir.listFiles();
        if (kids == null) return;
        Arrays.sort(kids);
        for (File k : kids) {
            if (k.getName().equals("session.lock")) continue;
            if (k.isDirectory()) {
                zipInto(out, k, prefix + k.getName() + "/");
            } else {
                out.putNextEntry(new ZipEntry(prefix + k.getName()));
                try (InputStream in = new FileInputStream(k)) {
                    byte[] buf = new byte[1 << 16];
                    int n;
                    while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
                }
                out.closeEntry();
            }
        }
    }

    private static boolean deleteTree(File f) {
        boolean ok = true;
        if (f.isDirectory()) {
            File[] kids = f.listFiles();
            if (kids != null) for (File k : kids) ok = deleteTree(k) && ok;
        }
        return ok && (!f.exists() || f.delete());
    }

    private static void copyTree(File from, File to) throws Exception {
        if (from.isDirectory()) {
            to.mkdirs();
            File[] kids = from.listFiles();
            if (kids != null) for (File k : kids) copyTree(k, new File(to, k.getName()));
        } else {
            to.getParentFile().mkdirs();
            try (InputStream in = new FileInputStream(from); OutputStream out = new FileOutputStream(to)) {
                byte[] buf = new byte[1 << 16];
                int n;
                while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
            }
        }
    }

    private static void writeFile(File f, byte[] bytes) throws Exception {
        File tmp = new File(f.getPath() + ".tmp");
        try (FileOutputStream out = new FileOutputStream(tmp)) {
            out.write(bytes);
        }
        if (!tmp.renameTo(f)) {
            f.delete();
            if (!tmp.renameTo(f)) throw new Exception("rename");
        }
    }

    /** Sets `key:value` in a key file, keeping its other lines and adding it when missing. */
    /** The game's frame generation name: off, timewarp (old fsr3.1 and on files too) or interpolation. */
    private static String frameGeneration(String value) {
        if ("interpolation".equals(value)) return "interpolation";
        return "timewarp".equals(value) || "fsr3.1".equals(value) || "on".equals(value) ? "timewarp" : "off";
    }

    private static void setKey(File file, String key, String value) throws Exception {
        List<String> lines = new ArrayList<>();
        boolean found = false;
        if (file.isFile()) {
            for (String line : new String(Files.readAllBytes(file.toPath()), StandardCharsets.UTF_8).split("\n")) {
                if (line.trim().isEmpty()) continue;
                if (line.startsWith(key + ":")) {
                    lines.add(key + ":" + value);
                    found = true;
                } else {
                    lines.add(line);
                }
            }
        }
        if (!found) lines.add(key + ":" + value);
        StringBuilder text = new StringBuilder();
        for (String line : lines) text.append(line).append('\n');
        writeFile(file, text.toString().getBytes(StandardCharsets.UTF_8));
    }

    private static Map<String, String> readKeyFile(File f) {
        Map<String, String> out = new LinkedHashMap<>();
        if (!f.isFile()) return out;
        try {
            for (String line : new String(Files.readAllBytes(f.toPath()), StandardCharsets.UTF_8).split("\n")) {
                int colon = line.indexOf(':');
                if (colon > 0) out.put(line.substring(0, colon).trim(), line.substring(colon + 1).trim());
            }
        } catch (Exception ignored) {
        }
        return out;
    }

    private String displayName(Uri uri) {
        String name = null;
        try (android.database.Cursor c = a.getContentResolver().query(uri,
                new String[] {android.provider.OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (c != null && c.moveToFirst()) name = c.getString(0);
        } catch (Exception ignored) {
        }
        if (name == null) name = uri.getLastPathSegment();
        if (name == null) name = "file";
        int slash = name.lastIndexOf('/');
        return slash >= 0 ? name.substring(slash + 1) : name;
    }

    private void copy(Uri uri, File dst, long max) throws Exception {
        try (InputStream in = a.getContentResolver().openInputStream(uri);
             OutputStream out = new FileOutputStream(dst)) {
            if (in == null) throw new Exception(Ui.t("файл не открылся", "the file did not open"));
            byte[] buf = new byte[1 << 16];
            long total = 0;
            for (int n; (n = in.read(buf)) > 0; ) {
                total += n;
                if (total > max) throw new Exception(Ui.t("файл слишком большой", "the file is too big"));
                out.write(buf, 0, n);
            }
        } catch (Exception e) {
            dst.delete();
            throw e;
        }
    }

    private byte[] readBytes(Uri uri, long max) throws Exception {
        try (InputStream in = a.getContentResolver().openInputStream(uri)) {
            if (in == null) throw new Exception(Ui.t("файл не открылся", "the file did not open"));
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buf = new byte[1 << 16];
            for (int n; (n = in.read(buf)) > 0; ) {
                out.write(buf, 0, n);
                if (out.size() > max) throw new Exception(Ui.t("файл слишком большой", "the file is too big"));
            }
            return out.toByteArray();
        }
    }

    private String readAll(Uri uri, long max) throws Exception {
        return new String(readBytes(uri, max), StandardCharsets.UTF_8);
    }
}
