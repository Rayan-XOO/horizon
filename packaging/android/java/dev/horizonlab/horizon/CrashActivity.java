package dev.horizonlab.horizon;

import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.os.Bundle;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

/**
 * The window shown in the launcher when the game ended with an error (docs/0.4.9-mockup/crash-dialog.png):
 * the report box, "Show details" with the stack, "Copy log", "Open logs folder", "Close".
 * A launcher activity calls {@link #showIfPending} from onResume; the game is its own process
 * (":game"), so the launcher is what the player comes back to after a crash.
 */
public class CrashActivity extends Activity {
    private static final int BG = Color.rgb(0x23, 0x22, 0x23);
    private static final int BAR = Color.rgb(0x23, 0x23, 0x31);
    private static final int BOX = Color.rgb(0x17, 0x16, 0x16);
    private static final int EDGE = Color.rgb(0x3a, 0x39, 0x3b);
    private static final int BTN = Color.rgb(0x33, 0x31, 0x31);
    private static final int OK = Color.rgb(0x4a, 0x99, 0x28);
    private static final int MUTED = Color.rgb(0xc4, 0xc4, 0xc4);

    private CrashInfo info;

    /** Opens the dialog when the last game ended with an error. */
    static void showIfPending(Activity a) {
        try {
            if (CrashInfo.pending(a) == null) return;
        } catch (Exception e) {
            return;
        }
        Intent i = new Intent(a, CrashActivity.class);
        i.addFlags(Intent.FLAG_ACTIVITY_NO_ANIMATION);
        a.startActivity(i);
    }

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        info = CrashInfo.pending(this);
        if (info == null) {
            finish();
            return;
        }
        getWindow().setStatusBarColor(Color.rgb(0x12, 0x12, 0x16));
        getWindow().setNavigationBarColor(Color.rgb(0x12, 0x12, 0x16));
        build();
    }

    private GradientDrawable box(int fill, int stroke, float radiusDp) {
        GradientDrawable d = new GradientDrawable();
        d.setColor(fill);
        d.setStroke(Ui.dp(this, 1), stroke);
        d.setCornerRadius(Ui.dp(this, radiusDp));
        return d;
    }

    private TextView label(String s, float sp, int color, boolean bold) {
        TextView t = new TextView(this);
        t.setText(s);
        t.setTextSize(sp);
        t.setTextColor(color);
        t.setTypeface(Typeface.DEFAULT, bold ? Typeface.BOLD : Typeface.NORMAL);
        return t;
    }

    private void build() {
        final int p = Ui.dp(this, 16);
        ScrollView page = new ScrollView(this);
        page.setFillViewport(true);
        page.setBackgroundColor(Color.rgb(0x12, 0x12, 0x16));
        FrameLayout center = new FrameLayout(this);
        page.addView(center, new ViewGroup.LayoutParams(-1, -2));

        LinearLayout win = new LinearLayout(this);
        win.setOrientation(LinearLayout.VERTICAL);
        win.setBackground(box(BG, EDGE, 6));
        FrameLayout.LayoutParams wlp = new FrameLayout.LayoutParams(Math.min(Ui.dp(this, 600),
                getResources().getDisplayMetrics().widthPixels - 2 * Ui.dp(this, 12)), -2);
        wlp.gravity = Gravity.CENTER;
        wlp.topMargin = Ui.dp(this, 12);
        wlp.bottomMargin = Ui.dp(this, 12);
        center.addView(win, wlp);

        // Title bar: "Horizon Launcher" and the close cross.
        LinearLayout bar = new LinearLayout(this);
        bar.setOrientation(LinearLayout.HORIZONTAL);
        bar.setGravity(Gravity.CENTER_VERTICAL);
        GradientDrawable barBg = new GradientDrawable();
        barBg.setColor(BAR);
        barBg.setCornerRadii(new float[] {Ui.dp(this, 6), Ui.dp(this, 6), Ui.dp(this, 6), Ui.dp(this, 6), 0, 0, 0, 0});
        bar.setBackground(barBg);
        bar.setPadding(Ui.dp(this, 12), 0, 0, 0);
        View logo = new View(this) {
            @Override
            protected void onDraw(Canvas c) {
                Paint q = new Paint();
                q.setColor(Color.rgb(0x6b, 0xd1, 0x4a));
                int s = getWidth();
                c.drawRect(0, s * 0.25f, s, s, q);
                q.setColor(Color.rgb(0x3f, 0x9a, 0x2e));
                c.drawRect(0, s * 0.25f, s, s * 0.45f, q);
            }
        };
        bar.addView(logo, new LinearLayout.LayoutParams(Ui.dp(this, 16), Ui.dp(this, 16)));
        TextView title = label("Horizon Launcher", 13, Color.WHITE, false);
        title.setPadding(Ui.dp(this, 8), 0, 0, 0);
        bar.addView(title, new LinearLayout.LayoutParams(0, -2, 1));
        TextView x = label("\u2715", 14, Color.WHITE, false);
        x.setGravity(Gravity.CENTER);
        x.setOnClickListener(new View.OnClickListener() {
            public void onClick(View v) {
                dismiss();
            }
        });
        bar.addView(x, new LinearLayout.LayoutParams(Ui.dp(this, 46), Ui.dp(this, 36)));
        win.addView(bar, new LinearLayout.LayoutParams(-1, Ui.dp(this, 36)));

        LinearLayout body = new LinearLayout(this);
        body.setOrientation(LinearLayout.VERTICAL);
        body.setPadding(p, p, p, p);
        win.addView(body, new LinearLayout.LayoutParams(-1, -2));

        // Red cross and the two lines.
        LinearLayout head = new LinearLayout(this);
        head.setOrientation(LinearLayout.HORIZONTAL);
        head.setGravity(Gravity.CENTER_VERTICAL);
        View cross = new View(this) {
            @Override
            protected void onDraw(Canvas c) {
                float w = getWidth();
                Paint q = new Paint();
                q.setAntiAlias(false);
                q.setColor(Color.rgb(0xb3, 0x24, 0x24));
                c.drawRoundRect(0, 0, w, w, w * 0.22f, w * 0.22f, q);
                q.setColor(Color.rgb(0xe0, 0x3a, 0x3a));
                c.drawRoundRect(w * 0.06f, w * 0.06f, w * 0.94f, w * 0.94f, w * 0.18f, w * 0.18f, q);
                q.setColor(Color.WHITE);
                q.setStrokeWidth(w * 0.13f);
                q.setStrokeCap(Paint.Cap.SQUARE);
                c.drawLine(w * 0.3f, w * 0.3f, w * 0.7f, w * 0.7f, q);
                c.drawLine(w * 0.7f, w * 0.3f, w * 0.3f, w * 0.7f, q);
            }
        };
        head.addView(cross, new LinearLayout.LayoutParams(Ui.dp(this, 52), Ui.dp(this, 52)));
        LinearLayout texts = new LinearLayout(this);
        texts.setOrientation(LinearLayout.VERTICAL);
        texts.setPadding(Ui.dp(this, 14), 0, 0, 0);
        texts.addView(label(Ui.t("Игра завершилась с ошибкой", "The game ended with an error"), 22, Color.WHITE, true));
        TextView sub = label(Ui.t("Во время запуска произошла непредвиденная ошибка. Вы можете просмотреть журнал или закрыть окно.",
                "An unexpected error occurred. You can view the log or close this window."), 14, MUTED, false);
        sub.setPadding(0, Ui.dp(this, 4), 0, 0);
        texts.addView(sub);
        head.addView(texts, new LinearLayout.LayoutParams(0, -2, 1));
        body.addView(head, new LinearLayout.LayoutParams(-1, -2));

        // The report.
        TextView report = label(info.header(), 13, Color.rgb(0xdd, 0xdd, 0xdd), false);
        report.setTypeface(Typeface.MONOSPACE);
        report.setTextIsSelectable(true);
        report.setLineSpacing(0, 1.15f);
        report.setBackground(box(BOX, EDGE, 3));
        report.setPadding(Ui.dp(this, 12), Ui.dp(this, 10), Ui.dp(this, 12), Ui.dp(this, 10));
        LinearLayout.LayoutParams rlp = new LinearLayout.LayoutParams(-1, -2);
        rlp.topMargin = Ui.dp(this, 14);
        body.addView(report, rlp);

        if (info.saved) {
            TextView saved = label(Ui.t("Мир сохранён перед вылетом.", "The world was saved before the crash."), 13, Color.rgb(0x7f, 0xd8, 0x5a), false);
            saved.setPadding(0, Ui.dp(this, 8), 0, 0);
            body.addView(saved);
        }

        // "Show details".
        final boolean[] on = {true};
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        final View check = new View(this) {
            @Override
            protected void onDraw(Canvas c) {
                float w = getWidth();
                Paint q = new Paint(Paint.ANTI_ALIAS_FLAG);
                q.setColor(on[0] ? OK : BOX);
                c.drawRoundRect(0, 0, w, w, w * 0.2f, w * 0.2f, q);
                q.setStyle(Paint.Style.STROKE);
                q.setStrokeWidth(Math.max(2, w * 0.08f));
                q.setColor(on[0] ? OK : Color.rgb(0x80, 0x80, 0x80));
                c.drawRoundRect(1, 1, w - 1, w - 1, w * 0.2f, w * 0.2f, q);
                if (on[0]) {
                    q.setColor(Color.WHITE);
                    q.setStrokeCap(Paint.Cap.ROUND);
                    c.drawLine(w * 0.24f, w * 0.52f, w * 0.43f, w * 0.72f, q);
                    c.drawLine(w * 0.43f, w * 0.72f, w * 0.78f, w * 0.30f, q);
                }
            }
        };
        row.addView(check, new LinearLayout.LayoutParams(Ui.dp(this, 20), Ui.dp(this, 20)));
        TextView rowText = label(Ui.t("Показывать подробности", "Show details"), 14, Color.WHITE, false);
        rowText.setPadding(Ui.dp(this, 10), 0, 0, 0);
        row.addView(rowText);
        LinearLayout.LayoutParams rowlp = new LinearLayout.LayoutParams(-2, Ui.dp(this, 44));
        rowlp.topMargin = Ui.dp(this, 6);
        body.addView(row, rowlp);

        final TextView stack = label(info.stackText(), 12, Color.rgb(0xcc, 0xcc, 0xcc), false);
        stack.setTypeface(Typeface.MONOSPACE);
        stack.setPadding(Ui.dp(this, 10), Ui.dp(this, 8), Ui.dp(this, 10), Ui.dp(this, 8));
        final ScrollView stackScroll = new ScrollView(this);
        stackScroll.setBackground(box(BOX, EDGE, 3));
        stackScroll.setScrollbarFadingEnabled(false);
        stackScroll.addView(stack);
        stackScroll.setOnTouchListener(new View.OnTouchListener() {
            public boolean onTouch(View v, MotionEvent e) {
                v.getParent().requestDisallowInterceptTouchEvent(true);
                return false;
            }
        });
        body.addView(stackScroll, new LinearLayout.LayoutParams(-1, Ui.dp(this, 150)));
        row.setOnClickListener(new View.OnClickListener() {
            public void onClick(View v) {
                on[0] = !on[0];
                check.invalidate();
                stackScroll.setVisibility(on[0] ? View.VISIBLE : View.GONE);
            }
        });

        // Buttons.
        LinearLayout buttons = new LinearLayout(this);
        buttons.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams blp = new LinearLayout.LayoutParams(-1, -2);
        blp.topMargin = Ui.dp(this, 14);
        body.addView(buttons, blp);
        buttons.addView(button(Ui.t("Скопировать лог", "Copy log"), BTN, 1, new Runnable() {
            public void run() {
                copy();
            }
        }), cell(0));
        buttons.addView(button(Ui.t("Открыть папку логов", "Open logs folder"), BTN, 2, new Runnable() {
            public void run() {
                openLogs();
            }
        }), cell(Ui.dp(this, 10)));
        buttons.addView(button(Ui.t("Закрыть", "Close"), OK, 0, new Runnable() {
            public void run() {
                dismiss();
            }
        }), cell(Ui.dp(this, 10)));
        setContentView(page);
    }

    private LinearLayout.LayoutParams cell(int left) {
        LinearLayout.LayoutParams l = new LinearLayout.LayoutParams(0, Ui.dp(this, 46), 1);
        l.leftMargin = left;
        return l;
    }

    /** icon: 0 none, 1 copy, 2 folder. */
    private View button(String text, final int fill, final int icon, final Runnable action) {
        LinearLayout b = new LinearLayout(this);
        b.setOrientation(LinearLayout.HORIZONTAL);
        b.setGravity(Gravity.CENTER);
        final GradientDrawable normal = box(fill, fill == OK ? Color.rgb(0x5c, 0xb3, 0x36) : Color.rgb(0x4a, 0x47, 0x49), 3);
        final GradientDrawable down = box(Color.argb(255, Color.red(fill) * 7 / 10, Color.green(fill) * 7 / 10, Color.blue(fill) * 7 / 10), EDGE, 3);
        b.setBackground(normal);
        b.setClickable(true);
        b.setPadding(Ui.dp(this, 6), 0, Ui.dp(this, 6), 0);
        if (icon != 0) {
            View ic = new View(this) {
                @Override
                protected void onDraw(Canvas c) {
                    float w = getWidth();
                    Paint q = new Paint(Paint.ANTI_ALIAS_FLAG);
                    q.setStyle(Paint.Style.STROKE);
                    q.setStrokeWidth(Math.max(2, w * 0.09f));
                    q.setColor(Color.rgb(0xe8, 0xe8, 0xe8));
                    if (icon == 1) {
                        c.drawRect(w * 0.12f, w * 0.12f, w * 0.62f, w * 0.7f, q);
                        c.drawRect(w * 0.38f, w * 0.3f, w * 0.88f, w * 0.9f, q);
                    } else {
                        c.drawRect(w * 0.06f, w * 0.26f, w * 0.94f, w * 0.82f, q);
                        c.drawLine(w * 0.06f, w * 0.26f, w * 0.06f, w * 0.14f, q);
                        c.drawLine(w * 0.06f, w * 0.14f, w * 0.4f, w * 0.14f, q);
                        c.drawLine(w * 0.4f, w * 0.14f, w * 0.48f, w * 0.26f, q);
                    }
                }
            };
            LinearLayout.LayoutParams ilp = new LinearLayout.LayoutParams(Ui.dp(this, 18), Ui.dp(this, 18));
            ilp.rightMargin = Ui.dp(this, 8);
            b.addView(ic, ilp);
        }
        TextView t = label(text, 13, Color.WHITE, fill == OK);
        t.setGravity(Gravity.CENTER);
        t.setMaxLines(2);
        b.addView(t, new LinearLayout.LayoutParams(-2, -2));
        b.setOnTouchListener(new View.OnTouchListener() {
            public boolean onTouch(View v, MotionEvent e) {
                int a = e.getActionMasked();
                if (a == MotionEvent.ACTION_DOWN) v.setBackground(down);
                else if (a == MotionEvent.ACTION_UP || a == MotionEvent.ACTION_CANCEL) v.setBackground(normal);
                return false;
            }
        });
        b.setOnClickListener(new View.OnClickListener() {
            public void onClick(View v) {
                action.run();
            }
        });
        return b;
    }

    private void copy() {
        ClipboardManager cm = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
        cm.setPrimaryClip(ClipData.newPlainText("Horizon crash report", info.everything(this)));
        Toast.makeText(this, Ui.t("Лог скопирован", "Log copied"), Toast.LENGTH_SHORT).show();
    }

    /** The logs folder in the Files app; the zip of logs to share when there is no such app. */
    private void openLogs() {
        String authority = "dev.horizonlab.horizon.documents";
        Intent dir = new Intent(Intent.ACTION_VIEW);
        dir.setDataAndType(android.provider.DocumentsContract.buildDocumentUri(authority, "root:logs"),
                android.provider.DocumentsContract.Document.MIME_TYPE_DIR);
        dir.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        try {
            startActivity(dir);
            return;
        } catch (Exception ignored) {
        }
        try {
            LogShare.share(this);
        } catch (Exception e) {
            Toast.makeText(this, Ui.t("Не удалось открыть логи: ", "Could not open the logs: ") + e.getMessage(), Toast.LENGTH_LONG).show();
        }
    }

    private void dismiss() {
        CrashInfo.clear(this);
        finish();
    }

    @Override
    public void onBackPressed() {
        dismiss();
    }
}
