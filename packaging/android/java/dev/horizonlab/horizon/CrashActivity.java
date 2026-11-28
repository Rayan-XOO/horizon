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
 * A dialog over the launcher when the game ended with an error (docs/0.4.9-mockup/crash-dialog.png):
 * the report, "Show details" with a scrollable stack, "Copy log", "Open logs folder", "Close".
 * A launcher activity calls {@link #showIfPending} from onResume; the game is its own process
 * (":game"), so the launcher is what the player comes back to after a crash. This activity is
 * translucent, so the launcher stays visible and dimmed behind the card.
 */
public class CrashActivity extends Activity {
    private static final int BG = Color.rgb(0x23, 0x22, 0x23);
    private static final int BOX = Color.rgb(0x17, 0x16, 0x16);
    private static final int EDGE = Color.rgb(0x3a, 0x39, 0x3b);
    private static final int BTN = Color.rgb(0x33, 0x31, 0x31);
    private static final int OK = Color.rgb(0x4a, 0x99, 0x28);
    private static final int MUTED = Color.rgb(0xc4, 0xc4, 0xc4);
    private static final int SCRIM = Color.argb(0x99, 0, 0, 0);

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
        overridePendingTransition(0, 0);
        build();
    }

    @Override
    public void finish() {
        super.finish();
        overridePendingTransition(0, 0);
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
        final int pad = Ui.dp(this, 12);
        int screenW = getResources().getDisplayMetrics().widthPixels;
        int screenH = getResources().getDisplayMetrics().heightPixels;
        int cardW = Math.min(Ui.dp(this, 640), screenW - Ui.dp(this, 32));
        // Leave room for the status and navigation bars; refined after insets arrive.
        final int[] maxH = {screenH - Ui.dp(this, 96)};

        FrameLayout root = new FrameLayout(this);
        root.setBackgroundColor(SCRIM);
        root.setOnClickListener(new View.OnClickListener() {
            public void onClick(View v) {
                /* the dimmed launcher: a tap outside the card does not close the report */
            }
        });

        final LinearLayout card = new LinearLayout(this) {
            @Override
            protected void onMeasure(int wSpec, int hSpec) {
                // AT_MOST only clips the card; children below the cap stay off-screen.
                // Buttons always fit. The report may shrink so the log keeps a usable height.
                int max = maxH[0];
                int used = getPaddingTop() + getPaddingBottom();
                View stack = null;
                View report = null;
                int hUnspec = MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED);
                for (int i = 0; i < getChildCount(); i++) {
                    View c = getChildAt(i);
                    if (c.getVisibility() == GONE) continue;
                    Object tag = c.getTag();
                    if ("crash-stack".equals(tag)) { stack = c; continue; }
                    if ("crash-report".equals(tag)) { report = c; continue; }
                    measureChildWithMargins(c, wSpec, 0, hUnspec, 0);
                    MarginLayoutParams lp = (MarginLayoutParams) c.getLayoutParams();
                    used += c.getMeasuredHeight() + lp.topMargin + lp.bottomMargin;
                }
                int reportMargins = 0, reportWant = 0;
                if (report != null && report.getVisibility() != GONE) {
                    measureChildWithMargins(report, wSpec, 0, hUnspec, 0);
                    MarginLayoutParams rlp = (MarginLayoutParams) report.getLayoutParams();
                    reportMargins = rlp.topMargin + rlp.bottomMargin;
                    reportWant = report.getMeasuredHeight();
                }
                int stackMargins = 0;
                boolean stackOn = stack != null && stack.getVisibility() != GONE;
                if (stackOn) {
                    MarginLayoutParams slp = (MarginLayoutParams) stack.getLayoutParams();
                    stackMargins = slp.topMargin + slp.bottomMargin;
                }
                int flex = max - used - reportMargins - stackMargins;
                int minReport = Ui.dp(CrashActivity.this, 48);
                int minStack = stackOn ? Ui.dp(CrashActivity.this, 120) : 0;
                int reportH = 0;
                int stackH = 0;
                if (!stackOn) {
                    reportH = Math.min(reportWant, Math.max(0, flex));
                } else if (flex >= reportWant + minStack) {
                    reportH = reportWant;
                    stackH = Math.min(Ui.dp(CrashActivity.this, 200), flex - reportWant);
                } else {
                    // Prefer the log; shrink the report (it scrolls) so the buttons stay visible.
                    stackH = Math.min(minStack, Math.max(0, flex - minReport));
                    reportH = Math.max(0, flex - stackH);
                }
                if (report != null && report.getVisibility() != GONE) {
                    MarginLayoutParams rlp = (MarginLayoutParams) report.getLayoutParams();
                    int childW = MeasureSpec.getSize(wSpec) - getPaddingLeft() - getPaddingRight()
                            - rlp.leftMargin - rlp.rightMargin;
                    report.measure(
                            MeasureSpec.makeMeasureSpec(Math.max(0, childW), MeasureSpec.EXACTLY),
                            MeasureSpec.makeMeasureSpec(reportH, MeasureSpec.EXACTLY));
                    used += reportH + reportMargins;
                }
                if (stackOn) {
                    MarginLayoutParams slp = (MarginLayoutParams) stack.getLayoutParams();
                    int childW = MeasureSpec.getSize(wSpec) - getPaddingLeft() - getPaddingRight()
                            - slp.leftMargin - slp.rightMargin;
                    stack.measure(
                            MeasureSpec.makeMeasureSpec(Math.max(0, childW), MeasureSpec.EXACTLY),
                            MeasureSpec.makeMeasureSpec(stackH, MeasureSpec.EXACTLY));
                    used += stackH + stackMargins;
                }
                int width = MeasureSpec.getSize(wSpec);
                setMeasuredDimension(width, Math.min(Math.max(used, getSuggestedMinimumHeight()), max));
            }
        };
        card.setOrientation(LinearLayout.VERTICAL);
        card.setBackground(box(BG, EDGE, 16));
        card.setPadding(pad, pad, pad, pad);
        card.setClickable(true);
        card.setElevation(Ui.dp(this, 8));
        FrameLayout.LayoutParams clp = new FrameLayout.LayoutParams(cardW, ViewGroup.LayoutParams.WRAP_CONTENT);
        clp.gravity = Gravity.CENTER;
        root.addView(card, clp);

        // Red mark and the two lines (no title bar, no close cross).
        LinearLayout head = new LinearLayout(this);
        head.setOrientation(LinearLayout.HORIZONTAL);
        head.setGravity(Gravity.CENTER_VERTICAL);
        View cross = new View(this) {
            @Override
            protected void onDraw(Canvas c) {
                float w = getWidth();
                Paint q = new Paint(Paint.ANTI_ALIAS_FLAG);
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
        head.addView(cross, new LinearLayout.LayoutParams(Ui.dp(this, 44), Ui.dp(this, 44)));
        LinearLayout texts = new LinearLayout(this);
        texts.setOrientation(LinearLayout.VERTICAL);
        texts.setPadding(Ui.dp(this, 14), 0, 0, 0);
        texts.addView(label(Ui.t("Игра завершилась с ошибкой", "The game ended with an error"), 20, Color.WHITE, true));
        TextView sub = label(Ui.t("Во время запуска произошла непредвиденная ошибка. Вы можете просмотреть журнал или закрыть окно.",
                "An unexpected error occurred. You can view the log or close this window."), 14, MUTED, false);
        sub.setPadding(0, Ui.dp(this, 4), 0, 0);
        texts.addView(sub);
        head.addView(texts, new LinearLayout.LayoutParams(0, -2, 1));
        card.addView(head, new LinearLayout.LayoutParams(-1, -2));

        TextView report = label(info.header(), 13, Color.rgb(0xdd, 0xdd, 0xdd), false);
        report.setTypeface(Typeface.MONOSPACE);
        report.setTextIsSelectable(true);
        report.setLineSpacing(0, 1.15f);
        report.setBackground(box(BOX, EDGE, 8));
        report.setPadding(Ui.dp(this, 12), Ui.dp(this, 10), Ui.dp(this, 12), Ui.dp(this, 10));
        ScrollView reportScroll = new ScrollView(this);
        reportScroll.setTag("crash-report");
        reportScroll.setFillViewport(false);
        reportScroll.setOverScrollMode(View.OVER_SCROLL_IF_CONTENT_SCROLLS);
        reportScroll.addView(report, new ViewGroup.LayoutParams(-1, -2));
        LinearLayout.LayoutParams rlp = new LinearLayout.LayoutParams(-1, -2);
        rlp.topMargin = Ui.dp(this, 14);
        card.addView(reportScroll, rlp);

        if (info.saved) {
            TextView saved = label(Ui.t("Мир сохранён перед вылетом.", "The world was saved before the crash."), 13, Color.rgb(0x7f, 0xd8, 0x5a), false);
            saved.setPadding(0, Ui.dp(this, 8), 0, 0);
            card.addView(saved);
        }

        final boolean[] on = {true};
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setPadding(0, Ui.dp(this, 4), 0, 0);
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
                    q.setStyle(Paint.Style.STROKE);
                    q.setColor(Color.WHITE);
                    q.setStrokeCap(Paint.Cap.ROUND);
                    c.drawLine(w * 0.24f, w * 0.52f, w * 0.43f, w * 0.72f, q);
                    c.drawLine(w * 0.43f, w * 0.72f, w * 0.78f, w * 0.30f, q);
                }
            }
        };
        row.addView(check, new LinearLayout.LayoutParams(Ui.dp(this, 24), Ui.dp(this, 24)));
        TextView rowText = label(Ui.t("Показывать подробности", "Show details"), 15, Color.WHITE, false);
        rowText.setPadding(Ui.dp(this, 10), 0, 0, 0);
        row.addView(rowText);
        LinearLayout.LayoutParams rowlp = new LinearLayout.LayoutParams(-2, Ui.dp(this, 48));
        rowlp.topMargin = Ui.dp(this, 4);
        card.addView(row, rowlp);

        final TextView stack = label(info.stackText(), 12, Color.rgb(0xcc, 0xcc, 0xcc), false);
        stack.setTypeface(Typeface.MONOSPACE);
        stack.setPadding(Ui.dp(this, 12), Ui.dp(this, 10), Ui.dp(this, 12), Ui.dp(this, 10));
        stack.setTextIsSelectable(false);
        final ScrollView stackScroll = new ScrollView(this);
        stackScroll.setFillViewport(false);
        stackScroll.setBackground(box(BOX, EDGE, 8));
        stackScroll.setScrollbarFadingEnabled(false);
        stackScroll.setVerticalScrollBarEnabled(true);
        stackScroll.setOverScrollMode(View.OVER_SCROLL_IF_CONTENT_SCROLLS);
        stackScroll.addView(stack, new ViewGroup.LayoutParams(-1, -2));
        stackScroll.setOnTouchListener(new View.OnTouchListener() {
            public boolean onTouch(View v, MotionEvent e) {
                if (v.canScrollVertically(1) || v.canScrollVertically(-1)) {
                    v.getParent().requestDisallowInterceptTouchEvent(true);
                }
                return false;
            }
        });
        stackScroll.setTag("crash-stack");
        LinearLayout.LayoutParams slp = new LinearLayout.LayoutParams(-1, Ui.dp(this, 96));
        slp.topMargin = Ui.dp(this, 4);
        card.addView(stackScroll, slp);
        row.setOnClickListener(new View.OnClickListener() {
            public void onClick(View v) {
                on[0] = !on[0];
                check.invalidate();
                stackScroll.setVisibility(on[0] ? View.VISIBLE : View.GONE);
            }
        });

        LinearLayout buttons = new LinearLayout(this);
        buttons.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams blp = new LinearLayout.LayoutParams(-1, -2);
        blp.topMargin = Ui.dp(this, 8);
        card.addView(buttons, blp);
        int gap = Ui.dp(this, 8);
        buttons.addView(button(Ui.t("Скопировать лог", "Copy log"), BTN, 1, new Runnable() {
            public void run() { copy(); }
        }), cell(0));
        buttons.addView(button(Ui.t("Открыть папку логов", "Open logs folder"), BTN, 2, new Runnable() {
            public void run() { openLogs(); }
        }), cell(gap));
        buttons.addView(button(Ui.t("Закрыть", "Close"), OK, 0, new Runnable() {
            public void run() { dismiss(); }
        }), cell(gap));

        setContentView(root);
        if (android.os.Build.VERSION.SDK_INT >= 30) {
            getWindow().setDecorFitsSystemWindows(false);
        }
        root.setOnApplyWindowInsetsListener(new View.OnApplyWindowInsetsListener() {
            public android.view.WindowInsets onApplyWindowInsets(View v, android.view.WindowInsets in) {
                int t, b, l, r;
                if (android.os.Build.VERSION.SDK_INT >= 30) {
                    android.graphics.Insets bars = in.getInsets(
                            android.view.WindowInsets.Type.systemBars() | android.view.WindowInsets.Type.displayCutout());
                    t = bars.top; b = bars.bottom; l = bars.left; r = bars.right;
                } else {
                    t = in.getSystemWindowInsetTop();
                    b = in.getSystemWindowInsetBottom();
                    l = in.getSystemWindowInsetLeft();
                    r = in.getSystemWindowInsetRight();
                }
                int m = Ui.dp(CrashActivity.this, 12);
                maxH[0] = Math.max(Ui.dp(CrashActivity.this, 200),
                        getResources().getDisplayMetrics().heightPixels - t - b - 2 * m);
                v.setPadding(l + m, t + m, r + m, b + m);
                card.requestLayout();
                return in.consumeSystemWindowInsets();
            }
        });
        root.requestApplyInsets();
    }

    private LinearLayout.LayoutParams cell(int left) {
        LinearLayout.LayoutParams l = new LinearLayout.LayoutParams(0, Ui.dp(this, 48), 1);
        l.leftMargin = left;
        return l;
    }

    /** icon: 0 none, 1 copy, 2 folder. */
    private View button(String text, final int fill, final int icon, final Runnable action) {
        LinearLayout b = new LinearLayout(this);
        b.setOrientation(LinearLayout.HORIZONTAL);
        b.setGravity(Gravity.CENTER);
        final GradientDrawable normal = box(fill, fill == OK ? Color.rgb(0x5c, 0xb3, 0x36) : Color.rgb(0x4a, 0x47, 0x49), 10);
        final GradientDrawable down = box(Color.argb(255, Color.red(fill) * 7 / 10, Color.green(fill) * 7 / 10, Color.blue(fill) * 7 / 10), EDGE, 10);
        b.setBackground(normal);
        b.setClickable(true);
        b.setPadding(Ui.dp(this, 8), 0, Ui.dp(this, 8), 0);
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
            public void onClick(View v) { action.run(); }
        });
        return b;
    }

    private void copy() {
        ClipboardManager cm = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
        cm.setPrimaryClip(ClipData.newPlainText("Horizon crash report", info.everything(this)));
        Toast.makeText(this, Ui.t("Лог скопирован", "Log copied"), Toast.LENGTH_SHORT).show();
    }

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
