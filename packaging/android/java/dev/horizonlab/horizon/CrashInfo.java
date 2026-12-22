package dev.horizonlab.horizon;

import android.app.ActivityManager;
import android.content.Context;
import android.os.Build;

import java.io.File;
import java.io.RandomAccessFile;
import java.nio.charset.StandardCharsets;
import java.util.List;

/**
 * What the launcher knows about a game that ended badly. The game runs in its own process
 * (":game"), so this process outlives a crash and reads, after the fact:
 * <ul>
 * <li>{@code crash-last.txt} in internal storage, written by the game on a panic or a fatal error
 * (android_main.rs) or by the Java uncaught-exception handler ({@link #install}): the exact reason,
 * module, file and stack;</li>
 * <li>otherwise {@code game.running} (written when the game starts, deleted on every clean exit)
 * together with the system's record of how the process died (ApplicationExitInfo): native
 * crashes, kills, out of memory.</li>
 * </ul>
 * Nothing is shown for a clean exit. {@link CrashActivity} shows the result.
 */
final class CrashInfo {
    static final String GAME = "26.3";

    String exit = "-1";
    String reason = "";
    String module = "";
    String file = "";
    String stack = "";
    boolean saved;
    /** Where the log tail comes from, for the copy button. */
    String detail = "";

    static File last(Context c) {
        return new File(c.getFilesDir(), "crash-last.txt");
    }

    static File running(Context c) {
        return new File(c.getFilesDir(), "game.running");
    }

    /** The game process starts: marks it running, forgets the last crash. Called in :game. */
    static void begin(Context c) {
        last(c).delete();
        try {
            write(running(c), System.currentTimeMillis() + "\n" + android.os.Process.myPid() + "\n");
        } catch (Exception ignored) {
        }
    }

    /** A clean exit (Quit Game, closed by the player). */
    static void clean(Context c) {
        running(c).delete();
    }

    /** The player dismissed the dialog (or there was nothing to show). */
    static void clear(Context c) {
        last(c).delete();
        running(c).delete();
    }

    /** Java exceptions in the game process end it with a report, not with the system's dialog. */
    static void install(final Context c) {
        final Thread.UncaughtExceptionHandler previous = Thread.getDefaultUncaughtExceptionHandler();
        Thread.setDefaultUncaughtExceptionHandler(new Thread.UncaughtExceptionHandler() {
            public void uncaughtException(Thread t, Throwable e) {
                try {
                    StackTraceElement[] st = e.getStackTrace();
                    StringBuilder sb = new StringBuilder();
                    for (StackTraceElement s : st) sb.append(s.getClassName()).append('.').append(s.getMethodName())
                            .append(" (").append(s.getFileName()).append(':').append(s.getLineNumber()).append(")\n");
                    Throwable cause = e.getCause();
                    if (cause != null) sb.append("Caused by: ").append(cause).append('\n');
                    StackTraceElement top = st.length > 0 ? st[0] : null;
                    String text = "time: " + System.currentTimeMillis() / 1000 + "\nexit: 1\nreason: " + e
                            + "\nmodule: " + (top == null ? "java" : top.getClassName())
                            + "\nfile: " + (top == null ? "-" : top.getFileName() + ":" + top.getLineNumber())
                            + "\nsaved: no\n---\n" + sb;
                    write(last(c), text);
                } catch (Throwable ignored) {
                }
                if (previous != null && System.getProperty("horizon.crash.system") != null) {
                    previous.uncaughtException(t, e);
                    return;
                }
                android.os.Process.killProcess(android.os.Process.myPid());
                System.exit(10);
            }
        });
    }

    /** The crash to show, or null when the last game ended well (or is still running). */
    static CrashInfo pending(Context c) {
        File f = last(c);
        if (f.isFile()) {
            CrashInfo i = parse(read(f));
            i.detail = logTail(c);
            return i;
        }
        File run = running(c);
        if (!run.isFile()) return null;
        if (alive(c)) return null;
        long started = 0;
        try {
            started = Long.parseLong(read(run).split("\n")[0].trim());
        } catch (Exception ignored) {
        }
        CrashInfo i = new CrashInfo();
        i.module = "libhorizon.so";
        i.file = "-";
        i.reason = "The game process ended unexpectedly";
        boolean report = true;
        if (Build.VERSION.SDK_INT >= 30) {
            ActivityManager am = (ActivityManager) c.getSystemService(Context.ACTIVITY_SERVICE);
            List<android.app.ApplicationExitInfo> list = am.getHistoricalProcessExitReasons(c.getPackageName(), 0, 10);
            report = false;
            for (android.app.ApplicationExitInfo e : list) {
                String name = e.getProcessName();
                if (name == null || !name.endsWith(":game") || e.getTimestamp() < started - 2000) continue;
                int status = e.getStatus();
                String why = e.getDescription();
                switch (e.getReason()) {
                    case android.app.ApplicationExitInfo.REASON_CRASH_NATIVE:
                    case android.app.ApplicationExitInfo.REASON_SIGNALED:
                        i.exit = String.valueOf(-status);
                        i.reason = "Native crash: signal " + status + " (" + signal(status) + ")";
                        report = true;
                        break;
                    case android.app.ApplicationExitInfo.REASON_CRASH:
                        i.exit = String.valueOf(status);
                        i.reason = "Crash in the game process";
                        i.module = "dev.horizonlab.horizon";
                        report = true;
                        break;
                    case android.app.ApplicationExitInfo.REASON_LOW_MEMORY:
                        i.exit = "-9";
                        i.reason = "Out of memory: the system closed the game";
                        i.module = "android";
                        report = true;
                        break;
                    case android.app.ApplicationExitInfo.REASON_ANR:
                        i.exit = "-1";
                        i.reason = "The game stopped responding";
                        report = true;
                        break;
                    case android.app.ApplicationExitInfo.REASON_INITIALIZATION_FAILURE:
                        i.exit = "-1";
                        i.reason = "The game process failed to start";
                        report = true;
                        break;
                    case android.app.ApplicationExitInfo.REASON_EXIT_SELF:
                        if (status != 0) {
                            i.exit = String.valueOf(status);
                            i.reason = "The game exited with an error";
                            report = true;
                        }
                        break;
                    default:
                        break;
                }
                if (why != null && !why.isEmpty() && report) i.stack = why + "\n";
                break;
            }
        }
        if (!report) {
            clear(c);
            return null;
        }
        i.detail = logTail(c);
        return i;
    }

    private static boolean alive(Context c) {
        try {
            ActivityManager am = (ActivityManager) c.getSystemService(Context.ACTIVITY_SERVICE);
            List<ActivityManager.RunningAppProcessInfo> list = am.getRunningAppProcesses();
            if (list == null) return false;
            for (ActivityManager.RunningAppProcessInfo p : list) {
                if (p.processName != null && p.processName.endsWith(":game")) return true;
            }
        } catch (Exception ignored) {
        }
        return false;
    }

    static String signal(int n) {
        switch (n) {
            case 4: return "SIGILL";
            case 6: return "SIGABRT";
            case 7: return "SIGBUS";
            case 8: return "SIGFPE";
            case 9: return "SIGKILL";
            case 11: return "SIGSEGV";
            case 13: return "SIGPIPE";
            case 15: return "SIGTERM";
            default: return "signal " + n;
        }
    }

    private static CrashInfo parse(String text) {
        CrashInfo i = new CrashInfo();
        String[] parts = text.split("\n---\n", 2);
        for (String line : parts[0].split("\n")) {
            int k = line.indexOf(": ");
            if (k < 0) continue;
            String key = line.substring(0, k);
            String v = line.substring(k + 2).trim();
            if (key.equals("exit")) i.exit = v;
            else if (key.equals("reason")) i.reason = v;
            else if (key.equals("module")) i.module = v;
            else if (key.equals("file")) i.file = v;
            else if (key.equals("saved")) i.saved = v.equals("yes");
        }
        if (parts.length > 1) i.stack = parts[1];
        return i;
    }

    /** The block in the dialog's report box. */
    String header() {
        StringBuilder sb = new StringBuilder("---- Horizon Crash Report ----\n");
        sb.append("Version: Rust Edition ").append(GAME).append('\n');
        sb.append("Exit code: ").append(exit).append('\n');
        sb.append("Reason: ").append(oneLine(reason)).append('\n');
        sb.append("File: ").append(file.isEmpty() ? "-" : file);
        return sb.toString();
    }

    /** The stack as the dialog's expandable part: "at frame" lines. */
    String stackText() {
        StringBuilder sb = new StringBuilder("Stack trace (most recent call first):\n");
        boolean any = false;
        for (String l : stack.split("\n")) {
            if (l.trim().isEmpty()) continue;
            any = true;
            sb.append(l.startsWith("Caused by") || l.startsWith("\t") ? "" : "  at ").append(l.trim()).append('\n');
        }
        if (!any) sb.append("  (no stack was captured)\n");
        if (!detail.isEmpty()) sb.append("\nLast log lines:\n").append(detail);
        return sb.toString();
    }

    /** Everything, for "copy the log". */
    String everything(Context c) {
        StringBuilder sb = new StringBuilder(header()).append("\n\n").append(stackText());
        sb.append("\nHorizon launcher 0.4.9.2, Android ").append(Build.VERSION.RELEASE).append(", ")
                .append(Build.MANUFACTURER).append(' ').append(Build.MODEL).append('\n');
        sb.append("World saved before the crash: ").append(saved ? "yes" : "no").append('\n');
        return sb.toString();
    }

    private static String oneLine(String s) {
        String t = s.replace('\r', ' ').replace('\n', ' ').trim();
        return t.length() > 220 ? t.substring(0, 220) + "..." : t;
    }

    private static String logTail(Context c) {
        try {
            File log = new File(Storage.home(c), "logs/latest.log");
            if (!log.isFile()) return "";
            try (RandomAccessFile r = new RandomAccessFile(log, "r")) {
                long n = Math.min(r.length(), 12000);
                byte[] b = new byte[(int) n];
                r.seek(r.length() - n);
                r.readFully(b);
                String[] lines = new String(b, StandardCharsets.UTF_8).split("\n");
                StringBuilder sb = new StringBuilder();
                for (int k = Math.max(1, lines.length - 40); k < lines.length; k++) sb.append(lines[k]).append('\n');
                return sb.toString();
            }
        } catch (Exception e) {
            return "";
        }
    }

    private static String read(File f) {
        try (java.io.FileInputStream in = new java.io.FileInputStream(f)) {
            java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream();
            byte[] buf = new byte[4096];
            int n;
            while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
            return new String(out.toByteArray(), StandardCharsets.UTF_8);
        } catch (Exception e) {
            return "";
        }
    }

    private static void write(File f, String text) throws java.io.IOException {
        try (java.io.FileOutputStream out = new java.io.FileOutputStream(f)) {
            out.write(text.getBytes(StandardCharsets.UTF_8));
        }
    }
}
