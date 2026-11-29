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
import java.io.InputStream;
import java.io.OutputStream;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;

/**
 * Installs a file opened with Horizon, shared to it, or picked from the Profile screen.
 * A .hnmod goes to files/mods/, a .hmod to files/horizon-mods/, a .hshader or a shaders/
 * folder zip to files/shaderpacks/, and a resource pack zip to files/resourcepacks/.
 * The game reads mods when it starts (game/prebuilt_mods.rs) and shader packs from
 * shaderpacks/ (shader_pack_list.rs).
 */
public class ModImportActivity extends Activity {
    private static final int PICK = 1;
    private static final long MAX_BYTES = 64L << 20;
    private AlertDialog dialog;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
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
            toast(Ui.t("Откройте файл через «Поделиться» или кнопку в профиле.", "Share the file to Horizon, or use the button on the profile screen."));
            finish();
            return;
        }
        String name = displayName(uri);
        Kind guessed = kindFromName(name);
        boolean nativeMod = guessed == Kind.NATIVE_MOD || guessed == Kind.CONTENT_MOD;
        String title = nativeMod
                ? Ui.t("Установить мод?", "Install this mod?")
                : guessed == Kind.SHADER || guessed == Kind.SHADER_ZIP
                ? Ui.t("Установить шейдерпак?", "Install this shader pack?")
                : guessed == Kind.RESOURCE
                ? Ui.t("Установить ресурспак?", "Install this resource pack?")
                : Ui.t("Установить файл?", "Install this file?");
        String body = displayName(uri) + "\n\n" + (nativeMod
                ? Ui.t(
                        "Мод получает полный доступ к игре и вашему входу в Microsoft. Устанавливайте только те моды, которым доверяете.",
                        "A mod gets full access to the game and your Microsoft sign-in. Only install mods you trust.")
                : Ui.t(
                        "Файл будет скопирован в папку игры. Шейдерпаки с сайта Horizon это .hshader или zip с папкой shaders/.",
                        "The file will be copied into the game folder. Horizon website shaders are a .hshader or a zip with a shaders/ folder."));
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
        String name = displayName(uri);
        if (!safeName(name)) {
            toast(Ui.t("Не удалось установить: плохое имя файла: ", "Could not install: bad file name: ") + name);
            return;
        }
        File home = new File(SetupActivity.home(this));
        File staging = new File(home, name + ".part");
        try (InputStream in = getContentResolver().openInputStream(uri);
             OutputStream o = new FileOutputStream(staging)) {
            if (in == null) throw new java.io.IOException("no data");
            byte[] buf = new byte[1 << 16];
            long total = 0;
            for (int n; (n = in.read(buf)) > 0; ) {
                total += n;
                if (total > MAX_BYTES) throw new java.io.IOException("over 64 MiB");
                o.write(buf, 0, n);
            }
        } catch (Exception e) {
            staging.delete();
            toast(Ui.t("Не удалось установить: ", "Could not install: ") + e.getMessage());
            return;
        }
        Kind kind = classify(staging, name);
        if (kind == Kind.HTML) {
            staging.delete();
            toast(Ui.t(
                    "Это веб-страница, а не пак. Скачайте файл ещё раз с сайта Horizon (нужен .hshader или zip).",
                    "That is a web page, not a pack. Download the file again from the Horizon website (a .hshader or a zip)."));
            return;
        }
        if (kind == Kind.UNKNOWN) {
            staging.delete();
            toast(Ui.t(
                    "Это не мод и не шейдер Horizon (.hnmod, .hmod, .hshader или zip с папкой shaders/): ",
                    "Not a Horizon mod or shader (.hnmod, .hmod, .hshader, or a zip with a shaders/ folder): ") + name);
            return;
        }
        File dir = new File(home, kind.folder);
        dir.mkdirs();
        File out = new File(dir, name);
        if (!staging.renameTo(out)) {
            out.delete();
            if (!staging.renameTo(out)) {
                staging.delete();
                toast(Ui.t("Не удалось установить: ", "Could not install: ") + name);
                return;
            }
        }
        toast(kind.done(name));
    }

    private enum Kind {
        NATIVE_MOD("mods",
                "Мод установлен: ", "Mod installed: ",
                ". Перезапустите игру; он в Настройки > Моды.",
                ". Restart the game; it is in Options > Mods."),
        CONTENT_MOD("horizon-mods",
                "Мод установлен: ", "Mod installed: ",
                ". Перезапустите игру; он в Настройки > Моды.",
                ". Restart the game; it is in Options > Mods."),
        SHADER("shaderpacks",
                "Шейдерпак установлен: ", "Shader pack installed: ",
                ". Перезапустите игру; он в Настройки > Наборы шейдеров.",
                ". Restart the game; it is in Options > Shader Packs."),
        SHADER_ZIP("shaderpacks",
                "Шейдерпак установлен: ", "Shader pack installed: ",
                ". Перезапустите игру; он в Настройки > Наборы шейдеров.",
                ". Restart the game; it is in Options > Shader Packs."),
        RESOURCE("resourcepacks",
                "Ресурспак установлен: ", "Resource pack installed: ",
                ". Перезапустите игру; он в Настройки > Наборы ресурсов.",
                ". Restart the game; it is in Options > Resource Packs."),
        HTML("", "", "", "", ""),
        UNKNOWN("", "", "", "", "");

        final String folder;
        final String doneRu, doneEn, tailRu, tailEn;

        Kind(String folder, String doneRu, String doneEn, String tailRu, String tailEn) {
            this.folder = folder;
            this.doneRu = doneRu;
            this.doneEn = doneEn;
            this.tailRu = tailRu;
            this.tailEn = tailEn;
        }

        String done(String name) {
            return Ui.t(doneRu, doneEn) + name + Ui.t(tailRu, tailEn);
        }
    }

    private static Kind kindFromName(String name) {
        String lower = name.toLowerCase(java.util.Locale.ROOT);
        if (lower.endsWith(".hnmod")) return Kind.NATIVE_MOD;
        if (lower.endsWith(".hmod")) return Kind.CONTENT_MOD;
        if (lower.endsWith(".hshader")) return Kind.SHADER;
        if (lower.endsWith(".zip")) return Kind.SHADER_ZIP;
        return Kind.UNKNOWN;
    }

    /** By the name, then by what is inside a zip: official Horizon shaders are a .hshader. */
    private static Kind classify(File file, String name) {
        if (looksLikeHtml(file)) return Kind.HTML;
        String lower = name.toLowerCase(java.util.Locale.ROOT);
        if (lower.endsWith(".hnmod")) return Kind.NATIVE_MOD;
        if (lower.endsWith(".hmod")) return Kind.CONTENT_MOD;
        if (lower.endsWith(".hshader")) return isZip(file) ? Kind.SHADER : Kind.HTML;
        if (isZip(file)) {
            if (zipHas(file, "horizon-shaders.toml") || zipHas(file, "shaders/")) return Kind.SHADER_ZIP;
            if (zipHas(file, "pack.mcmeta")) return Kind.RESOURCE;
        }
        return Kind.UNKNOWN;
    }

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

    private static boolean looksLikeHtml(File file) {
        try (InputStream in = new FileInputStream(file)) {
            byte[] b = new byte[64];
            int n = in.read(b);
            if (n <= 0) return false;
            String start = new String(b, 0, n, java.nio.charset.StandardCharsets.US_ASCII)
                    .trim()
                    .toLowerCase(java.util.Locale.ROOT);
            return start.startsWith("<!doctype") || start.startsWith("<html") || start.startsWith("<head");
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
