package dev.horizonlab.horizon;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.DialogInterface;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.os.Bundle;
import android.provider.OpenableColumns;
import android.widget.Toast;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.util.Enumeration;
import java.util.Locale;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;

/**
 * Installs a mod (.hnmod -> mods/, .hmod -> horizon-mods/), a shader pack
 * (.hshader or shader .zip -> shaderpacks/), or a resource pack (pack.mcmeta .zip -> resourcepacks/)
 * opened with Horizon, shared to it, or picked from the Profile screen.
 */
public class ModImportActivity extends Activity {
    private static final int PICK = 1;
    private static final long MAX_BYTES = 256L << 20;
    private AlertDialog dialog;

    private enum Kind {
        NATIVE_MOD,
        CONTENT_MOD,
        SHADER_PACK,
        RESOURCE_PACK
    }

    private static final class Target {
        final String folder;
        final String fileName;
        final Kind kind;

        Target(String folder, String fileName, Kind kind) {
            this.folder = folder;
            this.fileName = fileName;
            this.kind = kind;
        }
    }

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        Storage.prepareUserDirs(this);
        Intent intent = getIntent();
        Uri uri = null;
        if (Intent.ACTION_SEND.equals(intent.getAction())) {
            uri = intent.getParcelableExtra(Intent.EXTRA_STREAM);
        } else if (Intent.ACTION_VIEW.equals(intent.getAction())) {
            uri = intent.getData();
        }
        if (uri != null) {
            confirm(uri);
            return;
        }
        Intent pick = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        pick.addCategory(Intent.CATEGORY_OPENABLE);
        pick.setType("*/*");
        startActivityForResult(pick, PICK);
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (result == RESULT_OK && data != null && data.getData() != null) install(data.getData());
        finish();
    }

    /**
     * This activity is exported and a .hnmod is native code that runs in the game's process, next
     * to the Microsoft sign-in. So a file handed over by another app is only installed once the
     * player says so. file: URIs are refused: the app holds no storage permission, so all they
     * can reach is its own private files, and copying those out would leak the sign-in.
     */
    private void confirm(final Uri uri) {
        if ("file".equals(uri.getScheme())) {
            toast(Ui.t(
                    "Откройте файл через «Поделиться» или кнопку в профиле.",
                    "Share the file to Horizon, or use the button on the profile screen."));
            finish();
            return;
        }
        String name = displayName(uri);
        String lower = name.toLowerCase(Locale.ROOT);
        String title;
        String body;
        if (lower.endsWith(".hshader")) {
            title = Ui.t("Установить шейдерпак?", "Install this shader pack?");
            body = name + "\n\n" + Ui.t(
                    "Файл будет скопирован в папку shaderpacks/.",
                    "The file will be copied into shaderpacks/.");
        } else if (lower.endsWith(".hnmod") || lower.endsWith(".hmod")) {
            title = Ui.t("Установить мод?", "Install this mod?");
            body = name + "\n\n" + Ui.t(
                    "Мод получает полный доступ к игре и вашему входу в Microsoft. Устанавливайте только те моды, которым доверяете.",
                    "A mod gets full access to the game and your Microsoft sign-in. Only install mods you trust.");
        } else {
            title = Ui.t("Установить в Horizon?", "Install into Horizon?");
            body = name + "\n\n" + Ui.t(
                    "Horizon определит тип файла (мод, шейдерпак или ресурспак). Моды получают полный доступ к игре и входу Microsoft - устанавливайте только проверенные файлы.",
                    "Horizon will detect the file type (mod, shader pack, or resource pack). Mods get full access to the game and your Microsoft sign-in - only install files you trust.");
        }
        dialog = new AlertDialog.Builder(this)
                .setTitle(title)
                .setMessage(body)
                .setPositiveButton(Ui.t("Установить", "Install"), new DialogInterface.OnClickListener() {
                    public void onClick(DialogInterface d, int which) {
                        install(uri);
                    }
                })
                .setNegativeButton(Ui.t("Отмена", "Cancel"), null)
                .setOnDismissListener(new DialogInterface.OnDismissListener() {
                    public void onDismiss(DialogInterface d) {
                        finish();
                    }
                })
                .show();
    }

    @Override
    protected void onDestroy() {
        if (dialog != null) dialog.dismiss();
        super.onDestroy();
    }

    private void install(Uri uri) {
        String rawName = displayName(uri);
        String name = sanitizeName(rawName);
        File staged = new File(getCacheDir(), "import-" + System.nanoTime() + ".tmp");
        try {
            copyUriToFile(uri, staged);
            if (staged.length() == 0) {
                toast(Ui.t("Файл пустой: ", "File is empty: ") + name);
                return;
            }
            if (looksLikeHtml(staged)) {
                toast(Ui.t(
                        "Это HTML-страница ошибки, а не файл мода или шейдера. Скачайте сам файл заново: ",
                        "This is an HTML error page, not a mod or shader file. Download the file itself again: ") + name);
                return;
            }
            if (name.toLowerCase(Locale.ROOT).endsWith(".hshader") && !isValidZip(staged)) {
                toast(Ui.t("Повреждённый архив шейдерпака: ", "Corrupted shader pack archive: ") + name);
                return;
            }
            Target target = classify(staged, name);
            if (target == null) {
                toast(Ui.t(
                        "Неподдерживаемый файл (нужен .hnmod, .hmod, .hshader или .zip с шейдером/ресурспаком): ",
                        "Unsupported file (expected .hnmod, .hmod, .hshader, or a shader/resource pack .zip): ") + name);
                return;
            }
            File dir = Storage.userFile(this, target.folder);
            dir.mkdirs();
            File out = new File(dir, target.fileName);
            File part = new File(dir, target.fileName + ".part");
            try {
                copyFile(staged, part);
            } catch (Exception e) {
                part.delete();
                toast(Ui.t("Не удалось установить файл: ", "Could not install the file: ") + e.getMessage());
                return;
            }
            if (!part.renameTo(out)) {
                out.delete();
                if (!part.renameTo(out)) {
                    part.delete();
                    toast(Ui.t("Не удалось установить файл: ", "Could not install the file: ") + target.fileName);
                    return;
                }
            }
            toast(successMessage(target));
        } catch (Exception e) {
            toast(Ui.t("Не удалось установить файл: ", "Could not install the file: ") + e.getMessage());
        } finally {
            staged.delete();
        }
    }

    private String successMessage(Target target) {
        switch (target.kind) {
            case SHADER_PACK:
                return Ui.t("Шейдерпак установлен: ", "Shader pack installed: ") + target.fileName
                        + Ui.t(". Выберите его в Настройки > Настройки Horizon > Шейдерпаки.",
                        ". Select it in Options > Horizon Settings > Shader Packs.");
            case RESOURCE_PACK:
                return Ui.t("Ресурспак установлен: ", "Resource pack installed: ") + target.fileName
                        + Ui.t(". Выберите его в Настройки > Наборы ресурсов.",
                        ". Select it in Options > Resource Packs.");
            case NATIVE_MOD:
            case CONTENT_MOD:
            default:
                return Ui.t("Мод установлен: ", "Mod installed: ") + target.fileName
                        + Ui.t(". Перезапустите игру; он в Настройки > Моды.",
                        ". Restart the game; it is in Options > Mods.");
        }
    }

    private Target classify(File staged, String name) {
        String lower = name.toLowerCase(Locale.ROOT);
        if (lower.endsWith(".hnmod")) {
            return new Target("mods", name, Kind.NATIVE_MOD);
        }
        if (lower.endsWith(".hmod")) {
            return new Target("horizon-mods", name, Kind.CONTENT_MOD);
        }
        if (lower.endsWith(".hshader")) {
            return new Target("shaderpacks", name, Kind.SHADER_PACK);
        }
        if (lower.endsWith(".zip") || isZipMagic(staged)) {
            return classifyZip(staged, name, lower);
        }
        return null;
    }

    private Target classifyZip(File staged, String name, String lower) {
        boolean hasRootHorizonShader = false;
        boolean hasNestedHorizonShader = false;
        boolean hasClassicShaders = false;
        boolean hasPackMcmeta = false;
        boolean hasHorizonMod = false;

        try (ZipFile zip = new ZipFile(staged)) {
            Enumeration<? extends ZipEntry> entries = zip.entries();
            int seen = 0;
            while (entries.hasMoreElements() && seen < 4096) {
                seen++;
                String raw = entries.nextElement().getName();
                if (raw == null) continue;
                String entry = raw.replace('\\', '/');
                while (entry.startsWith("/")) entry = entry.substring(1);
                String entryLower = entry.toLowerCase(Locale.ROOT);
                if (entryLower.equals("horizon-shaders.toml")) {
                    hasRootHorizonShader = true;
                } else if (entryLower.endsWith("/horizon-shaders.toml") && depth(entryLower) == 1) {
                    hasNestedHorizonShader = true;
                } else if (entryLower.equals("shaders/")
                        || entryLower.startsWith("shaders/")
                        || entryLower.contains("/shaders/")) {
                    hasClassicShaders = true;
                } else if (entryLower.equals("pack.mcmeta")
                        || (entryLower.endsWith("/pack.mcmeta") && depth(entryLower) == 1)) {
                    hasPackMcmeta = true;
                } else if (entryLower.equals("horizon-mod.toml")
                        || (entryLower.endsWith("/horizon-mod.toml") && depth(entryLower) == 1)) {
                    hasHorizonMod = true;
                }
            }
        } catch (IOException e) {
            return null;
        }

        if (hasRootHorizonShader) {
            String outName = normalizeExtension(name, lower, ".hshader");
            return new Target("shaderpacks", outName, Kind.SHADER_PACK);
        }
        if (hasNestedHorizonShader || hasClassicShaders) {
            String outName = lower.endsWith(".zip") ? name : name + ".zip";
            return new Target("shaderpacks", outName, Kind.SHADER_PACK);
        }
        if (hasHorizonMod) {
            String outName = normalizeExtension(name, lower, ".hmod");
            return new Target("horizon-mods", outName, Kind.CONTENT_MOD);
        }
        if (hasPackMcmeta) {
            String outName = lower.endsWith(".zip") ? name : name + ".zip";
            return new Target("resourcepacks", outName, Kind.RESOURCE_PACK);
        }
        return null;
    }

    private static int depth(String path) {
        int slashes = 0;
        for (int i = 0; i < path.length(); i++) {
            if (path.charAt(i) == '/') slashes++;
        }
        return slashes;
    }

    private static String normalizeExtension(String name, String lower, String ext) {
        if (lower.endsWith(ext)) return name;
        if (lower.endsWith(ext + ".zip")) {
            return name.substring(0, name.length() - 4);
        }
        if (lower.endsWith(".zip")) {
            return name.substring(0, name.length() - 4) + ext;
        }
        return name + ext;
    }

    private static boolean isValidZip(File f) {
        try (ZipFile zip = new ZipFile(f)) {
            return zip.size() > 0;
        } catch (IOException e) {
            return false;
        }
    }

    private static boolean isZipMagic(File f) {
        byte[] head = new byte[4];
        try (InputStream in = new FileInputStream(f)) {
            int n = in.read(head);
            return n >= 4 && head[0] == 'P' && head[1] == 'K'
                    && ((head[2] == 3 && head[3] == 4) || (head[2] == 5 && head[3] == 6));
        } catch (IOException e) {
            return false;
        }
    }

    private static boolean looksLikeHtml(File f) {
        byte[] buf = new byte[512];
        int n;
        try (InputStream in = new FileInputStream(f)) {
            n = in.read(buf);
        } catch (IOException e) {
            return false;
        }
        if (n <= 0) return false;
        // ZIP or ELF binary magic is never HTML.
        if (n >= 4 && buf[0] == 'P' && buf[1] == 'K' && (buf[2] == 3 || buf[2] == 5)) return false;
        if (n >= 4 && buf[0] == 0x7f && buf[1] == 'E' && buf[2] == 'L' && buf[3] == 'F') return false;
        int start = 0;
        // Skip UTF-8 BOM if present.
        if (n >= 3 && (buf[0] & 0xFF) == 0xEF && (buf[1] & 0xFF) == 0xBB && (buf[2] & 0xFF) == 0xBF) {
            start = 3;
        }
        String head = new String(buf, start, n - start, StandardCharsets.UTF_8)
                .trim()
                .toLowerCase(Locale.ROOT);
        return head.startsWith("<!doctype html")
                || head.startsWith("<html")
                || head.startsWith("<head")
                || head.startsWith("<?xml")
                || head.contains("<html")
                || head.contains("<!doctype html");
    }

    private void copyUriToFile(Uri uri, File dst) throws IOException {
        try (InputStream in = getContentResolver().openInputStream(uri);
             OutputStream o = new FileOutputStream(dst)) {
            if (in == null) throw new IOException("no data");
            byte[] buf = new byte[1 << 16];
            long total = 0;
            for (int n; (n = in.read(buf)) > 0; ) {
                total += n;
                if (total > MAX_BYTES) throw new IOException("over 256 MiB");
                o.write(buf, 0, n);
            }
        }
    }

    private static void copyFile(File src, File dst) throws IOException {
        try (InputStream in = new FileInputStream(src);
             OutputStream o = new FileOutputStream(dst)) {
            byte[] buf = new byte[1 << 16];
            for (int n; (n = in.read(buf)) > 0; ) {
                o.write(buf, 0, n);
            }
        }
    }

    private static String sanitizeName(String raw) {
        if (raw == null) return "pack";
        String name = raw.replace('\\', '/');
        int slash = name.lastIndexOf('/');
        if (slash >= 0) name = name.substring(slash + 1);
        StringBuilder sb = new StringBuilder(name.length());
        for (int i = 0; i < name.length(); i++) {
            char c = name.charAt(i);
            if (c < 0x20 || c == '/' || c == '\\' || c == ':' || c == '*'
                    || c == '?' || c == '"' || c == '<' || c == '>' || c == '|') {
                sb.append('_');
            } else {
                sb.append(c);
            }
        }
        String clean = sb.toString().trim();
        while (clean.startsWith(".")) clean = clean.substring(1).trim();
        if (clean.isEmpty()) return "pack";
        if (clean.length() > 120) {
            int dot = clean.lastIndexOf('.');
            if (dot > 0 && clean.length() - dot <= 16) {
                String ext = clean.substring(dot);
                clean = clean.substring(0, 120 - ext.length()) + ext;
            } else {
                clean = clean.substring(0, 120);
            }
        }
        return clean;
    }

    private String displayName(Uri uri) {
        String name = null;
        try (Cursor c = getContentResolver().query(uri, new String[]{OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (c != null && c.moveToFirst()) name = c.getString(0);
        } catch (Exception ignored) {
        }
        if (name == null) name = uri.getLastPathSegment();
        if (name == null) name = "pack";
        int slash = name.lastIndexOf('/');
        return slash >= 0 ? name.substring(slash + 1) : name;
    }

    private void toast(String text) {
        Toast.makeText(getApplicationContext(), text, Toast.LENGTH_LONG).show();
    }
}
