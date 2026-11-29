package dev.horizonlab.horizon;

import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Path;
import android.os.Bundle;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewGroup;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

/**
 * Crash window over the dimmed launcher, copied 1:1 from
 * docs/0.4.9-mockup/crash-dialog-v2.png except there is no X in the title bar.
 * Square corners only: window, boxes, buttons, checkbox. RU/EN.
 */
public class CrashActivity extends Activity {
    /** Design size of the mockup window, in its pixels. */
    private static final int MW = 1329;
    private static final int MH = 959;

    private static final int WIN = Color.rgb(34, 33, 33);
    private static final int TITLE_BAR = Color.rgb(25, 25, 36);
    private static final int TITLE_HI = Color.rgb(56, 56, 63);
    private static final int TITLE_LO = Color.rgb(14, 14, 20);
    private static final int WIN_LO = Color.rgb(8, 8, 8);
    private static final int WIN_HI = Color.rgb(67, 65, 65);
    private static final int BOX = Color.rgb(24, 24, 24);
    private static final int BOX_HI = Color.rgb(128, 127, 126);
    private static final int BOX_LO = Color.rgb(21, 21, 20);
    private static final int TEXT = Color.WHITE;
    private static final int MUTED = Color.rgb(0xdc, 0xdc, 0xdc);
    private static final int TITLE_TEXT = Color.rgb(0xe8, 0xe8, 0xec);
    private static final int CHECK_ON = Color.rgb(47, 114, 32);
    private static final int SCRIM = Color.argb(0xB3, 0, 0, 0);

    private CrashInfo info;
    private float scale = 1f;
    /** After the first insets pass, scale is final enough; do not reset it in build(). */
    private boolean fitted;
    private boolean relayoutPosted;

    private int s(int d) {
        return Math.round(d * scale);
    }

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

    private void build() {
        final FrameLayout root = new FrameLayout(this);
        root.setBackgroundColor(SCRIM);
        root.setOnClickListener(new View.OnClickListener() {
            public void onClick(View v) { dismiss(); }
        });

        int screenW = getResources().getDisplayMetrics().widthPixels;
        int screenH = getResources().getDisplayMetrics().heightPixels;
        final int[] inset = {0, 0, 0, 0};
        // Guess only on the first layout. build() used to recompute this every
        // time insets posted a rebuild, which reset scale, triggered another
        // rebuild, and ate every tap (the view tree never stayed still).
        if (!fitted) {
            int guess = Math.max(Ui.dp(this, 12), 8);
            scale = Math.min((screenW - 2f * guess) / MW, (screenH - 2f * guess) / MH);
            if (scale <= 0) scale = 1f;
        }

        final CrashWindow window = new CrashWindow(this);
        window.setOrientation(LinearLayout.VERTICAL);
        window.setClickable(true);
        window.setOnClickListener(new View.OnClickListener() {
            public void onClick(View v) { /* eat clicks so the scrim does not close it */ }
        });

        FrameLayout titleBar = new FrameLayout(this);
        TextView appName = pix("Horizon Launcher", 22, TITLE_TEXT, false);
        appName.setPadding(s(20), 0, 0, 0);
        appName.setGravity(Gravity.CENTER_VERTICAL);
        titleBar.addView(appName, new FrameLayout.LayoutParams(-2, -1, Gravity.CENTER_VERTICAL | Gravity.START));
        window.addView(titleBar, new LinearLayout.LayoutParams(-1, s(66)));

        LinearLayout body = new LinearLayout(this);
        body.setOrientation(LinearLayout.VERTICAL);
        body.setPadding(s(39), s(42), s(39), s(40));
        window.addView(body, new LinearLayout.LayoutParams(-1, -2));

        LinearLayout head = new LinearLayout(this);
        head.setOrientation(LinearLayout.HORIZONTAL);
        head.setGravity(Gravity.TOP);
        ErrorIcon icon = new ErrorIcon(this);
        LinearLayout.LayoutParams ilp = new LinearLayout.LayoutParams(s(91), s(91));
        ilp.rightMargin = s(22);
        head.addView(icon, ilp);
        LinearLayout texts = new LinearLayout(this);
        texts.setOrientation(LinearLayout.VERTICAL);
        texts.setPadding(0, s(4), 0, 0);
        texts.addView(pix(Ui.t("Игра завершилась с ошибкой", "The game ended with an error"), 32, TEXT, true));
        TextView sub = pix(Ui.t(
                "Во время запуска произошла непредвиденная ошибка. Вы можете просмотреть журнал или закрыть окно.",
                "An unexpected error occurred. You can view the log or close this window."), 20, MUTED, false);
        sub.setPadding(0, s(8), 0, 0);
        texts.addView(sub);
        head.addView(texts, new LinearLayout.LayoutParams(0, -2, 1));
        LinearLayout.LayoutParams hlp = new LinearLayout.LayoutParams(-1, -2);
        hlp.bottomMargin = s(32);
        body.addView(head, hlp);

        TextView report = mono(info.header(), 18, Color.rgb(0xe0, 0xe0, 0xe0));
        report.setPadding(s(16), s(14), s(16), s(14));
        report.setBackground(new Sunken(s(2)));
        LinearLayout.LayoutParams rlp = new LinearLayout.LayoutParams(-1, -2);
        rlp.bottomMargin = s(28);
        body.addView(report, rlp);

        final boolean[] on = {true};
        final CheckBox check = new CheckBox(this, on);
        TextView rowText = pix(Ui.t("Показывать подробности", "Show details"), 22, TEXT, false);
        rowText.setPadding(s(12), 0, 0, 0);
        rowText.setGravity(Gravity.CENTER_VERTICAL);
        rowText.setClickable(false);
        rowText.setFocusable(false);
        final LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setClickable(true);
        row.setFocusable(true);
        row.setPadding(0, s(4), 0, s(4));
        row.addView(check, new LinearLayout.LayoutParams(s(36), s(36)));
        row.addView(rowText, new LinearLayout.LayoutParams(-2, -2));
        LinearLayout.LayoutParams rowlp = new LinearLayout.LayoutParams(-1, s(52));
        rowlp.bottomMargin = s(16);
        body.addView(row, rowlp);

        TextView stack = mono(info.stackText(), 18, Color.rgb(0xd8, 0xd8, 0xd8));
        stack.setPadding(s(16), s(12), s(8), s(12));
        final BevelScroll stackScroll = new BevelScroll(this, stack);
        stackScroll.setBackground(new Sunken(s(2)));
        final LinearLayout.LayoutParams slp = new LinearLayout.LayoutParams(-1, s(209));
        slp.bottomMargin = s(46);
        body.addView(stackScroll, slp);

        row.setOnClickListener(new View.OnClickListener() {
            public void onClick(View v) {
                on[0] = !on[0];
                check.invalidate();
                stackScroll.setVisibility(on[0] ? View.VISIBLE : View.GONE);
                window.requestLayout();
            }
        });

        LinearLayout buttons = new LinearLayout(this);
        buttons.setOrientation(LinearLayout.HORIZONTAL);
        buttons.setGravity(Gravity.CENTER_VERTICAL);
        int gap = s(24);
        buttons.addView(stone(Ui.t("Скопировать лог", "Copy log"), false, new Runnable() {
            public void run() { copy(); }
        }), cell(0));
        buttons.addView(stone(Ui.t("Открыть папку логов", "Open logs folder"), false, new Runnable() {
            public void run() { openLogs(); }
        }), cell(gap));
        buttons.addView(stone(Ui.t("Закрыть", "Close"), true, new Runnable() {
            public void run() { dismiss(); }
        }), cell(gap));
        body.addView(buttons, new LinearLayout.LayoutParams(-1, s(88)));

        FrameLayout.LayoutParams wlp = new FrameLayout.LayoutParams(s(MW), ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.CENTER);
        root.addView(window, wlp);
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
                inset[0] = t; inset[1] = b; inset[2] = l; inset[3] = r;
                int m = Math.max(Ui.dp(CrashActivity.this, 8), 4);
                int availW = getResources().getDisplayMetrics().widthPixels - l - r - 2 * m;
                int availH = getResources().getDisplayMetrics().heightPixels - t - b - 2 * m;
                float next = Math.min(availW / (float) MW, availH / (float) MH);
                if (next > 0 && Math.abs(next - scale) > 0.01f && !relayoutPosted) {
                    scale = next;
                    fitted = true;
                    relayoutPosted = true;
                    v.post(new Runnable() {
                        public void run() {
                            relayoutPosted = false;
                            build();
                        }
                    });
                }
                v.setPadding(l + m, t + m, r + m, b + m);
                return in.consumeSystemWindowInsets();
            }
        });
        root.requestApplyInsets();
    }

    private TextView pix(String s, int designPx, int color, boolean bold) {
        TextView t = new TextView(this);
        t.setText(s);
        t.setTextSize(TypedValue.COMPLEX_UNIT_PX, s(designPx));
        t.setTextColor(color);
        t.setTypeface(Ui.font(this));
        t.getPaint().setFakeBoldText(bold);
        t.setShadowLayer(0.01f, Math.max(1, s(2)), Math.max(1, s(2)), Ui.shade(color));
        t.setIncludeFontPadding(false);
        return t;
    }

    private TextView mono(String s, int designPx, int color) {
        TextView t = new TextView(this);
        t.setText(s);
        t.setTextSize(TypedValue.COMPLEX_UNIT_PX, s(designPx));
        t.setTextColor(color);
        t.setTypeface(android.graphics.Typeface.MONOSPACE);
        t.setTextIsSelectable(true);
        t.setIncludeFontPadding(false);
        t.setLineSpacing(s(4), 1f);
        return t;
    }

    private Button stone(String text, boolean primary, final Runnable action) {
        Button b = new Button(this);
        b.setText(text);
        b.setAllCaps(false);
        b.setTextSize(TypedValue.COMPLEX_UNIT_PX, s(22));
        b.setTextColor(Color.WHITE);
        b.setTypeface(Ui.font(this));
        b.getPaint().setFakeBoldText(primary);
        b.setShadowLayer(0.01f, Math.max(1, s(2)), Math.max(1, s(2)), Color.rgb(40, 40, 40));
        b.setBackground(new Ui.StoneButton(Math.max(2, s(3)), primary));
        b.setStateListAnimator(null);
        b.setMinHeight(0);
        b.setMinimumHeight(0);
        b.setMinWidth(0);
        b.setMinimumWidth(0);
        b.setPadding(s(8), 0, s(8), 0);
        b.setOnClickListener(new View.OnClickListener() {
            public void onClick(View v) { action.run(); }
        });
        return b;
    }

    private LinearLayout.LayoutParams cell(int left) {
        LinearLayout.LayoutParams l = new LinearLayout.LayoutParams(0, -1, 1);
        l.leftMargin = left;
        return l;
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

    /** Window chrome: dark square body, title bar, 1px highlight/shadow, no rounded corners. */
    private final class CrashWindow extends LinearLayout {
        private final Paint p = new Paint();

        CrashWindow(Context c) {
            super(c);
            setWillNotDraw(false);
            setPadding(s(2), 0, s(2), s(2));
        }

        @Override
        protected void onDraw(Canvas c) {
            int w = getWidth();
            int h = getHeight();
            int u = Math.max(1, s(2));
            int bar = s(66);
            p.setColor(WIN_LO);
            c.drawRect(0, 0, w, h, p);
            p.setColor(WIN_HI);
            c.drawRect(u, u, w, h, p);
            p.setColor(TITLE_HI);
            c.drawRect(u, u, w - u, u + u, p);
            p.setColor(TITLE_BAR);
            c.drawRect(u, u + u, w - u, bar, p);
            p.setColor(TITLE_LO);
            c.drawRect(u, bar - u, w - u, bar, p);
            p.setColor(WIN);
            c.drawRect(u, bar, w - u, h - u, p);
        }
    }

    /** Red circle with a white X, as in the mockup. The circle is the icon, not a widget corner. */
    private final class ErrorIcon extends View {
        private final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);

        ErrorIcon(Context c) {
            super(c);
        }

        @Override
        protected void onDraw(Canvas c) {
            float w = getWidth();
            float r = w * 0.5f;
            p.setStyle(Paint.Style.FILL);
            p.setColor(Color.rgb(0x8a, 0x1c, 0x1c));
            c.drawCircle(r, r, r, p);
            p.setColor(Color.rgb(0xc5, 0x35, 0x32));
            c.drawCircle(r, r, r * 0.86f, p);
            p.setColor(Color.WHITE);
            p.setStyle(Paint.Style.STROKE);
            p.setStrokeWidth(w * 0.13f);
            p.setStrokeCap(Paint.Cap.SQUARE);
            float m = w * 0.30f;
            c.drawLine(m, m, w - m, w - m, p);
            c.drawLine(w - m, m, m, w - m, p);
        }
    }

    /** Square checkbox; green when checked. */
    private final class CheckBox extends View {
        private final boolean[] on;
        private final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);

        CheckBox(Context c, boolean[] on) {
            super(c);
            this.on = on;
            setClickable(false);
            setFocusable(false);
        }

        @Override
        protected void onDraw(Canvas c) {
            int w = getWidth();
            int h = getHeight();
            int u = Math.max(1, s(2));
            p.setAntiAlias(false);
            p.setStyle(Paint.Style.FILL);
            p.setColor(BOX_LO);
            c.drawRect(0, 0, w, h, p);
            p.setColor(BOX_HI);
            c.drawRect(u, u, w, h, p);
            p.setColor(on[0] ? CHECK_ON : BOX);
            c.drawRect(u, u, w - u, h - u, p);
            if (on[0]) {
                p.setAntiAlias(true);
                p.setStyle(Paint.Style.STROKE);
                p.setColor(Color.WHITE);
                p.setStrokeWidth(Math.max(2, w * 0.12f));
                p.setStrokeCap(Paint.Cap.SQUARE);
                Path tick = new Path();
                tick.moveTo(w * 0.18f, h * 0.52f);
                tick.lineTo(w * 0.42f, h * 0.76f);
                tick.lineTo(w * 0.84f, h * 0.22f);
                c.drawPath(tick, p);
            }
        }
    }

    /** Sunken square field: dark top-left, light bottom-right, no radius. */
    private final class Sunken extends android.graphics.drawable.Drawable {
        private final Paint p = new Paint();
        private final int u;

        Sunken(int u) {
            this.u = Math.max(1, u);
        }

        @Override
        public void draw(Canvas c) {
            android.graphics.Rect b = getBounds();
            p.setColor(BOX);
            c.drawRect(b, p);
            p.setColor(BOX_LO);
            c.drawRect(b.left, b.top, b.right, b.top + u, p);
            c.drawRect(b.left, b.top, b.left + u, b.bottom, p);
            p.setColor(BOX_HI);
            c.drawRect(b.left, b.bottom - u, b.right, b.bottom, p);
            c.drawRect(b.right - u, b.top, b.right, b.bottom, p);
        }

        @Override public void setAlpha(int a) {}
        @Override public void setColorFilter(android.graphics.ColorFilter f) {}
        @Override public int getOpacity() { return android.graphics.PixelFormat.OPAQUE; }
    }

    /**
     * Stack box: finger-scrollable text with a square Windows-style scrollbar
     * (track, thumb, up and down arrows) on the right.
     */
    private final class BevelScroll extends LinearLayout {
        final ScrollView scroll;
        final ScrollBar bar;

        BevelScroll(Context c, View content) {
            super(c);
            setOrientation(HORIZONTAL);
            scroll = new ScrollView(c);
            scroll.setFillViewport(false);
            scroll.setVerticalScrollBarEnabled(false);
            scroll.setOverScrollMode(OVER_SCROLL_IF_CONTENT_SCROLLS);
            scroll.addView(content, new ViewGroup.LayoutParams(-1, -2));
            scroll.setOnTouchListener(new OnTouchListener() {
                public boolean onTouch(View v, MotionEvent e) {
                    if (v.canScrollVertically(1) || v.canScrollVertically(-1)) {
                        v.getParent().requestDisallowInterceptTouchEvent(true);
                    }
                    return false;
                }
            });
            addView(scroll, new LayoutParams(0, -1, 1));
            bar = new ScrollBar(c, scroll);
            addView(bar, new LayoutParams(s(22), -1));
            scroll.getViewTreeObserver().addOnScrollChangedListener(new android.view.ViewTreeObserver.OnScrollChangedListener() {
                public void onScrollChanged() { bar.invalidate(); }
            });
        }
    }

    private final class ScrollBar extends View {
        private final ScrollView scroll;
        private final Paint p = new Paint();
        private int held = 0; // 1 up, 2 down, 3 thumb
        private float grab;

        ScrollBar(Context c, ScrollView scroll) {
            super(c);
            this.scroll = scroll;
            p.setAntiAlias(false);
        }

        private int arrow() {
            return Math.min(getWidth(), Math.max(s(18), getWidth()));
        }

        @Override
        protected void onDraw(Canvas c) {
            int w = getWidth();
            int h = getHeight();
            int a = arrow();
            p.setColor(Color.rgb(0x2a, 0x2a, 0x2a));
            c.drawRect(0, 0, w, h, p);
            drawArrowBtn(c, 0, 0, w, a, true, held == 1);
            drawArrowBtn(c, 0, h - a, w, h, false, held == 2);
            int trackT = a;
            int trackB = h - a;
            p.setColor(Color.rgb(0x3a, 0x3a, 0x3a));
            c.drawRect(0, trackT, w, trackB, p);
            int[] th = thumb(trackT, trackB);
            int y0 = th[0], y1 = th[1];
            p.setColor(Color.rgb(0x20, 0x20, 0x20));
            c.drawRect(0, y0, w, y1, p);
            p.setColor(Color.rgb(0x8a, 0x8a, 0x8a));
            c.drawRect(0, y0, w - 1, y0 + 1, p);
            c.drawRect(0, y0, 1, y1, p);
            p.setColor(Color.rgb(0x40, 0x40, 0x40));
            c.drawRect(0, y1 - 1, w, y1, p);
            c.drawRect(w - 1, y0, w, y1, p);
            p.setColor(Color.rgb(0x70, 0x70, 0x70));
            c.drawRect(1, y0 + 1, w - 1, y1 - 1, p);
        }

        private int[] thumb(int trackT, int trackB) {
            int range = trackB - trackT;
            int child = 0;
            if (scroll.getChildCount() > 0) child = scroll.getChildAt(0).getHeight();
            int view = scroll.getHeight();
            int max = Math.max(0, child - view);
            int thumb = max <= 0 ? range : Math.max(s(24), (int) (range * (view / (float) Math.max(view, child))));
            int room = Math.max(0, range - thumb);
            int y0 = trackT + (max <= 0 ? 0 : (int) (room * (scroll.getScrollY() / (float) max)));
            return new int[] {y0, y0 + thumb};
        }

        private void drawArrowBtn(Canvas c, int l, int t, int r, int b, boolean up, boolean down) {
            int u = Math.max(1, s(1));
            p.setColor(Color.BLACK);
            c.drawRect(l, t, r, b, p);
            p.setColor(down ? Color.rgb(0x50, 0x50, 0x50) : Color.rgb(0x8c, 0x8c, 0x8c));
            c.drawRect(l + u, t + u, r - u, t + 2 * u, p);
            c.drawRect(l + u, t + u, l + 2 * u, b - u, p);
            p.setColor(down ? Color.rgb(0x30, 0x30, 0x30) : Color.rgb(0x40, 0x40, 0x40));
            c.drawRect(l + u, b - 2 * u, r - u, b - u, p);
            c.drawRect(r - 2 * u, t + u, r - u, b - u, p);
            p.setColor(down ? Color.rgb(0x4a, 0x4a, 0x4a) : Color.rgb(0x68, 0x68, 0x68));
            c.drawRect(l + 2 * u, t + 2 * u, r - 2 * u, b - 2 * u, p);
            p.setColor(Color.WHITE);
            p.setStyle(Paint.Style.FILL);
            float cx = (l + r) / 2f;
            float cy = (t + b) / 2f;
            float w = (r - l) * 0.28f;
            Path tri = new Path();
            if (up) {
                tri.moveTo(cx, cy - w);
                tri.lineTo(cx + w, cy + w * 0.6f);
                tri.lineTo(cx - w, cy + w * 0.6f);
            } else {
                tri.moveTo(cx, cy + w);
                tri.lineTo(cx + w, cy - w * 0.6f);
                tri.lineTo(cx - w, cy - w * 0.6f);
            }
            tri.close();
            p.setAntiAlias(true);
            c.drawPath(tri, p);
            p.setAntiAlias(false);
            p.setStyle(Paint.Style.FILL);
        }

        @Override
        public boolean onTouchEvent(MotionEvent e) {
            int h = getHeight();
            int a = arrow();
            int y = (int) e.getY();
            int action = e.getActionMasked();
            if (action == MotionEvent.ACTION_DOWN) {
                if (y < a) {
                    held = 1;
                    scroll.scrollBy(0, -s(48));
                } else if (y > h - a) {
                    held = 2;
                    scroll.scrollBy(0, s(48));
                } else {
                    held = 3;
                    grab = y;
                }
                invalidate();
                return true;
            }
            if (action == MotionEvent.ACTION_MOVE && held == 3) {
                int track = h - 2 * a;
                int child = scroll.getChildCount() > 0 ? scroll.getChildAt(0).getHeight() : 0;
                int max = Math.max(0, child - scroll.getHeight());
                if (track > 0 && max > 0) {
                    float dy = e.getY() - grab;
                    grab = e.getY();
                    scroll.scrollBy(0, Math.round(dy * max / (float) track));
                }
                return true;
            }
            if (action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_CANCEL) {
                held = 0;
                invalidate();
                return true;
            }
            return super.onTouchEvent(e);
        }
    }
}
