package dev.horizonlab.horizon;

import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.os.Environment;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;

/**
 * Where the game folder is (saves, mods, logs, resource packs, the downloaded game files...).
 *
 * By default the app's own folder, Android/data/dev.horizonlab.horizon/files. With all-files
 * access the player can have it in a "Horizon" folder in the root of the phone's storage, next
 * to Download and Android, where any file manager reaches it. The choice is the internal file
 * home-path.txt (the folder's path), which the game's native side reads too (android_main.rs);
 * without the permission both sides use the app's folder, so the game never starts on a folder
 * it can't write.
 */
final class Storage {
    private Storage() {}

    static final String CHOICE = "home-path.txt";
    /** The player answered the first-start question (either way). */
    static final String ASKED = "storage-asked";

    static File appDir(Context c) {
        File dir = c.getExternalFilesDir(null);
        if (dir == null) dir = c.getFilesDir();
        dir.mkdirs();
        return dir;
    }

    static File privateHome(Context c) {
        return appDir(c);
    }

    static File sharedDir() {
        return new File(Environment.getExternalStorageDirectory(), "Horizon");
    }

    /** All-files access (Android 11+), or the storage permission before it. */
    static boolean granted(Context c) {
        if (android.os.Build.VERSION.SDK_INT >= 30) return Environment.isExternalStorageManager();
        return c.checkSelfPermission(android.Manifest.permission.WRITE_EXTERNAL_STORAGE)
                == android.content.pm.PackageManager.PERMISSION_GRANTED;
    }

    /** The shared folder was chosen (it may lack the permission now). */
    static File chosen(Context c) {
        try {
            String p = new String(Files.readAllBytes(new File(c.getFilesDir(), CHOICE).toPath()), StandardCharsets.UTF_8).trim();
            return p.isEmpty() ? null : new File(p);
        } catch (Exception e) {
            return null;
        }
    }

    static boolean usable(File dir) {
        dir.mkdirs();
        if (!dir.isDirectory()) return false;
        try {
            new File(dir, ".nomedia").createNewFile();
        } catch (Exception ignored) {
        }
        File probe = new File(dir, ".horizon-write-test");
        try (FileOutputStream out = new FileOutputStream(probe)) {
            out.write(1);
        } catch (Exception e) {
            return false;
        }
        probe.delete();
        return true;
    }

    /** The game folder now. */
    static File home(Context c) {
        File shared = chosen(c);
        if (shared != null && granted(c) && usable(shared)) return shared;
        return appDir(c);
    }

    static boolean inShared(Context c) {
        return !home(c).equals(appDir(c));
    }

    static void choose(Context c, File dir) throws IOException {
        File f = new File(c.getFilesDir(), CHOICE);
        if (dir == null) {
            f.delete();
            return;
        }
        try (FileOutputStream out = new FileOutputStream(f)) {
            out.write((dir.getAbsolutePath() + "\n").getBytes(StandardCharsets.UTF_8));
        }
    }

    static void markAsked(Context c) {
        try {
            new File(c.getFilesDir(), ASKED).createNewFile();
        } catch (Exception ignored) {
        }
    }

    static boolean asked(Context c) {
        return new File(c.getFilesDir(), ASKED).isFile();
    }

    /** The system screen that grants all-files access to this app. */
    static Intent permissionIntent(Context c) {
        if (android.os.Build.VERSION.SDK_INT >= 30) {
            Intent i = new Intent(android.provider.Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION);
            i.setData(Uri.parse("package:" + c.getPackageName()));
            return i;
        }
        return null;
    }

    interface Progress {
        void moved(long files, String name);
    }

    private static final String[] USER_ENTRIES = {
            "saves", "resourcepacks", "shaderpacks", "mods", "horizon-mods", "horizon-mods.txt",
            "logs", "screenshots", "crash-reports", "options.txt", "horizon-graphics.txt",
            "servers.dat", "touch_layout_v2.json", "touch_buttons.json", "horizon-controller.txt",
            "horizon-player.txt", "horizon-skin.png", "horizon-skin.txt"
    };

    /** Moves only the folders and files a player opens by hand; game assets stay in the app folder. */
    static long move(File from, File to, Progress progress) throws IOException {
        long[] count = {0};
        for (String name : USER_ENTRIES) {
            File k = new File(from, name);
            if (!k.exists()) continue;
            File target = new File(to, name);
            if (k.isDirectory()) {
                moveInto(k, target, progress, count);
            } else if (!target.exists()) {
                if (!k.renameTo(target)) {
                    copy(k, target);
                    if (target.length() != k.length()) throw new IOException("short copy of " + k);
                    k.delete();
                }
                count[0]++;
                progress.moved(count[0], name);
            }
        }
        return count[0];
    }

    private static void moveInto(File from, File to, Progress progress, long[] count) throws IOException {
        File[] kids = from.listFiles();
        if (kids == null) return;
        if (!to.isDirectory() && !to.mkdirs()) throw new IOException("can't create " + to);
        for (File k : kids) {
            File target = new File(to, k.getName());
            if (k.isDirectory()) {
                if (!target.exists() && k.renameTo(target)) {
                    count[0]++;
                    progress.moved(count[0], k.getName());
                    continue;
                }
                moveInto(k, target, progress, count);
                k.delete();
            } else if (!target.exists()) {
                if (!k.renameTo(target)) {
                    copy(k, target);
                    if (target.length() != k.length()) throw new IOException("short copy of " + k);
                    k.delete();
                }
                count[0]++;
                if (count[0] % 25 == 0) progress.moved(count[0], k.getName());
            }
        }
    }

    private static void copy(File from, File to) throws IOException {
        File tmp = new File(to.getPath() + ".part");
        try (InputStream in = new FileInputStream(from); OutputStream out = new FileOutputStream(tmp)) {
            byte[] buf = new byte[1 << 16];
            int n;
            while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
        }
        if (!tmp.renameTo(to)) throw new IOException("rename " + tmp);
    }

    // ---- user folders in /sdcard/Horizon (saves, resourcepacks, shaderpacks, mods, logs) ----

    /** The folders players open by hand, moved to the public Horizon folder when access allows. */
    static final String[] PUBLIC_DIRS = {
            "saves", "resourcepacks", "shaderpacks", "mods", "horizon-mods", "horizon-native-mods", "logs"
    };
    /** Written to the internal folder when the player picks the app folder explicitly. */
    static final String KEEP_PRIVATE = "user-dirs-private";

    static boolean keepPrivate(Context c) {
        return new File(c.getFilesDir(), KEEP_PRIVATE).isFile();
    }

    static void setKeepPrivate(Context c, boolean keep) {
        File f = new File(c.getFilesDir(), KEEP_PRIVATE);
        if (keep) {
            try {
                f.createNewFile();
            } catch (Exception ignored) {
            }
        } else {
            f.delete();
        }
    }

    static boolean isLink(File f) {
        return java.nio.file.Files.isSymbolicLink(f.toPath());
    }

    private static void nomedia(File dir) {
        try {
            new File(dir, ".nomedia").createNewFile();
        } catch (Exception ignored) {
        }
    }

    /** Creates the public folder and its user folders, the root's .nomedia first. */
    static boolean preparePublic(File publicDir) {
        publicDir.mkdirs();
        if (!publicDir.isDirectory()) return false;
        nomedia(publicDir);
        File probe = new File(publicDir, ".horizon-write-test");
        try (FileOutputStream out = new FileOutputStream(probe)) {
            out.write(1);
        } catch (Exception e) {
            return false;
        }
        probe.delete();
        for (String name : PUBLIC_DIRS) {
            File dir = new File(publicDir, name);
            dir.mkdirs();
            if (!dir.isDirectory()) return false;
            nomedia(dir);
        }
        return true;
    }

    private static File freeName(File to) {
        for (int i = 1; i < 1000; i++) {
            File c = new File(to.getParentFile(), to.getName() + ".from-app-folder-" + i);
            if (!c.exists() && !isLink(c)) return c;
        }
        return new File(to.getParentFile(), to.getName() + ".from-app-folder");
    }

    private static boolean sameFile(File a, File b) {
        if (a.length() != b.length()) return false;
        try (InputStream x = new FileInputStream(a); InputStream y = new FileInputStream(b)) {
            byte[] bx = new byte[1 << 16], by = new byte[1 << 16];
            while (true) {
                int nx = x.read(bx), ny = y.read(by);
                if (nx != ny) return false;
                if (nx < 0) return true;
                for (int i = 0; i < nx; i++) if (bx[i] != by[i]) return false;
            }
        } catch (Exception e) {
            return false;
        }
    }

    private static void movePath(File from, File to) throws IOException {
        if (from.renameTo(to)) return;
        if (from.isDirectory() && !isLink(from)) {
            mergeInto(from, to);
            deleteRec(from);
            return;
        }
        File tmp = new File(to.getPath() + ".horizon-part");
        try (InputStream in = new FileInputStream(from); OutputStream out = new FileOutputStream(tmp)) {
            byte[] buf = new byte[1 << 16];
            int n;
            while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
        }
        if (tmp.length() != from.length()) {
            tmp.delete();
            throw new IOException("short copy of " + from);
        }
        if (!tmp.renameTo(to)) throw new IOException("rename " + tmp);
        from.delete();
    }

    private static void deleteRec(File f) {
        if (f.isDirectory() && !isLink(f)) {
            File[] kids = f.listFiles();
            if (kids != null) for (File k : kids) deleteRec(k);
        }
        f.delete();
    }

    /** Moves the contents of from into to without overwriting anything already in to. */
    static void mergeInto(File from, File to) throws IOException {
        if (!to.isDirectory() && !to.mkdirs()) throw new IOException("can't create " + to);
        File[] kids = from.listFiles();
        if (kids == null) return;
        for (File src : kids) {
            File dst = new File(to, src.getName());
            boolean dstThere = dst.exists() || isLink(dst);
            if (!dstThere) {
                movePath(src, dst);
            } else if (src.isDirectory() && !isLink(src) && dst.isDirectory() && !isLink(dst)) {
                mergeInto(src, dst);
                src.delete();
            } else if (src.isFile() && dst.isFile() && sameFile(src, dst)) {
                src.delete();
            } else {
                movePath(src, freeName(dst));
            }
        }
    }

    static boolean isPublicName(String name) {
        for (String n : PUBLIC_DIRS) if (n.equals(name)) return true;
        return false;
    }

    /** True when the user folders are read and written in /sdcard/Horizon directly. */
    static boolean publicUserDirs(Context c) {
        if (keepPrivate(c) || !granted(c)) return false;
        File home = home(c);
        if (!home.equals(appDir(c))) return false;
        File pub = sharedDir();
        return pub.isDirectory() && pub.canWrite();
    }

    /** A path under the game folder, routed to /sdcard/Horizon for the user folders. */
    static File userFile(Context c, String rel) {
        File home = home(c);
        if (rel == null || rel.isEmpty()) return home;
        String first = rel;
        String rest = "";
        int slash = rel.indexOf('/');
        if (slash >= 0) {
            first = rel.substring(0, slash);
            rest = rel.substring(slash + 1);
        }
        if (isPublicName(first) && publicUserDirs(c)) {
            File base = new File(sharedDir(), first);
            return rest.isEmpty() ? base : new File(base, rest);
        }
        return new File(home, rel);
    }

    /** Where the launcher should say the player's folders are. */
    static File displayDir(Context c) {
        if (publicUserDirs(c)) return sharedDir();
        return home(c);
    }

    private static void moveOne(File app, File publicDir, String name) throws IOException {
        File local = new File(app, name);
        File target = new File(publicDir, name);
        target.mkdirs();
        nomedia(target);
        if (isLink(local)) {
            File pointed = null;
            try {
                pointed = java.nio.file.Files.readSymbolicLink(local.toPath()).toFile();
            } catch (Exception ignored) {
            }
            if (!local.delete()) throw new IOException("can't remove link " + local);
            if (pointed != null && pointed.isDirectory() && !pointed.equals(target)) {
                mergeInto(pointed, target);
            }
        } else if (local.isDirectory()) {
            mergeInto(local, target);
            deleteRec(local);
        } else if (local.exists()) {
            throw new IOException(local + " is not a folder");
        }
    }

    private static void restoreOne(File app, File publicDir, String name) {
        File local = new File(app, name);
        if (isLink(local)) {
            File pointed = null;
            try {
                pointed = java.nio.file.Files.readSymbolicLink(local.toPath()).toFile();
            } catch (Exception ignored) {
            }
            local.delete();
            local.mkdirs();
            if (pointed != null && pointed.isDirectory()) {
                try {
                    mergeInto(pointed, local);
                } catch (Exception ignored) {
                }
            }
            return;
        }
        if (publicDir == null) return;
        File target = new File(publicDir, name);
        if (!target.isDirectory()) return;
        File[] kids = local.isDirectory() ? local.listFiles() : null;
        boolean empty = !local.exists() || kids == null || kids.length == 0
                || (kids.length == 1 && kids[0].getName().equals(".nomedia"));
        if (!empty) return;
        local.mkdirs();
        try {
            mergeInto(target, local);
        } catch (Exception ignored) {
        }
    }

    /**
     * Puts saves, resourcepacks, shaderpacks, mods and logs in /sdcard/Horizon next to Download
     * when all-files access is granted. The launcher and the game open those folders there
     * directly, without symbolic links under Android/data. Without access (or when the player
     * picked the app folder) they stay in the app folder. Mirrors android_user_dirs.rs.
     */
    static synchronized void prepareUserDirs(Context c) {
        try {
            File app = appDir(c);
            File home = home(c);
            if (!home.equals(app)) {
                preparePublic(home);
                return;
            }
            File publicDir = sharedDir();
            if (keepPrivate(c) || !granted(c) || !preparePublic(publicDir)) {
                for (String name : PUBLIC_DIRS) restoreOne(app, publicDir, name);
                return;
            }
            for (String name : PUBLIC_DIRS) {
                try {
                    moveOne(app, publicDir, name);
                } catch (Exception e) {
                    android.util.Log.w("Horizon", name + " stays in the app folder: " + e);
                }
            }
        } catch (Throwable t) {
            android.util.Log.w("Horizon", "user folders: " + t);
        }
    }
}
