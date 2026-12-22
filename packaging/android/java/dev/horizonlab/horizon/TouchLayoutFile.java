package dev.horizonlab.horizon;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.util.LinkedHashMap;
import java.util.Map;

/**
 * The launcher's layout format (the mock's `horizon-layout-v2`) as the files the game reads:
 * `touch_layout_v2.json` (`game/touch.rs::TouchLayout`) and `touch_buttons.json`
 * (`CustomButton`). The launcher draws percentages of the screen; the game places controls on
 * a 560 x 270 GUI, so the adapter turns one into the other and drops what has no control.
 */
final class TouchLayoutFile {
    static final String FILE = "touch_layout_v2.json";
    static final String BUTTONS = "touch_buttons.json";

    private TouchLayoutFile() {}

    /** A logical action of the launcher → the game's control (`Id`, snake_case). */
    private static final Map<String, String> CONTROLS = new LinkedHashMap<>();
    /** A logical action with no control → a key it presses as the player's own button. */
    private static final Map<String, String> KEYS = new LinkedHashMap<>();

    static {
        CONTROLS.put("jump", "jump");
        CONTROLS.put("sneak", "sneak");
        CONTROLS.put("sprint", "sprint");
        CONTROLS.put("attack", "attack");
        CONTROLS.put("use", "use");
        CONTROLS.put("inventory", "inventory");
        CONTROLS.put("pause", "pause");
        CONTROLS.put("chat", "chat");
        CONTROLS.put("gear", "edit");
        CONTROLS.put("F1", "f1");
        CONTROLS.put("F2", "f2");
        CONTROLS.put("F3", "f3");
        CONTROLS.put("F5", "f5");
        CONTROLS.put("F8", "f8");
        CONTROLS.put("keyboard", "keyboard");
        CONTROLS.put("drop", "drop");
        CONTROLS.put("mount", "mount");
        CONTROLS.put("aim", "aim_toggle");
        CONTROLS.put("more", "more");

        KEYS.put("menu", "key.keyboard.escape");
        KEYS.put("playerlist", "key.playerlist");
        // slotPrev / slotNext are left out on purpose: PageUp / PageDown are bound to nothing
        // in the game, so those hotbar arrows did nothing (an old layout still naming them
        // writes no button).
    }

    /** The controls the layout gives, every one of them, off unless the layout shows it. */
    private static final String[] ALL_CONTROLS = {
        "stick", "dpad", "aim_toggle", "mount", "f8", "jump", "sneak", "sprint", "attack",
        "use", "pause", "chat", "keyboard", "inventory", "drop", "f1", "f2", "f3", "f5", "edit", "more",
    };

    /** The game's layout for a launcher layout. */
    static String toNative(JSONObject layout) throws JSONException {
        boolean dpad = "dpad".equals(layout.optString("preset", "joystick"));
        JSONObject controls = new JSONObject();
        for (String id : ALL_CONTROLS) controls.put(id, hidden());
        JSONArray items = layout.optJSONArray("items");
        // A D-pad of separate arrows is one control in the game: its centre is the arrows'
        // middle, not wherever the last arrow sits (that moved the whole pad onto it).
        double padX = 0, padY = 0;
        int arrows = 0;
        JSONObject padItem = null;
        if (items != null) {
            for (int i = 0; i < items.length(); i++) {
                JSONObject item = items.optJSONObject(i);
                if (item == null) continue;
                String action = item.optString("action", "");
                if (action.equals("move")) {
                    String id = dpad ? "dpad" : "stick";
                    controls.put(id, id.equals("dpad") ? dpadSpec(item) : spec(item, 1.6f));
                    continue;
                }
                if (action.equals("up") || action.equals("down") || action.equals("left")
                        || action.equals("right") || action.equals("blank")) {
                    // The D-pad is drawn as one control: its arrows and centre are not buttons.
                    padX += item.optDouble("x", 50.0);
                    padY += item.optDouble("y", 50.0);
                    arrows++;
                    if (padItem == null) padItem = item;
                    continue;
                }
                String id = CONTROLS.get(action);
                if (id != null) controls.put(id, spec(item, 1.0f));
            }
        }
        if (padItem != null) {
            JSONObject middle = new JSONObject(padItem.toString());
            middle.put("x", padX / arrows);
            middle.put("y", padY / arrows);
            controls.put("dpad", dpadSpec(middle));
        }
        JSONObject out = new JSONObject();
        out.put("opacity", Math.max(0.1, Math.min(1.0, layout.optDouble("global", 100.0) / 100.0)));
        out.put("controls", controls);
        out.put("preset", "custom");
        out.put("pass_through", !layout.optBoolean("noPassThrough", false));
        out.put("aim", "crosshair");
        out.put("look_right", layout.optBoolean("lookRight", false));
        out.put("stick_sprint", layout.optBoolean("stickSprint", false));
        String mode = layout.optString("stickMode", "fixed");
        out.put("stick_mode", mode.equals("floating") || mode.equals("follow") ? mode : "fixed");
        out.put("stick_zone", clamp(layout.optDouble("zone", 300.0), 100.0, 600.0) / 100.0);
        return out.toString();
    }

    /** The player's own buttons for a launcher layout: what the game cannot place as a control. */
    static String buttons(JSONObject layout) throws JSONException {
        JSONArray items = layout.optJSONArray("items");
        JSONArray out = new JSONArray();
        if (items != null) {
            for (int i = 0; i < items.length(); i++) {
                JSONObject item = items.optJSONObject(i);
                if (item == null) continue;
                JSONObject custom = custom(item);
                if (custom != null) out.put(custom);
            }
        }
        return out.toString();
    }

    private static JSONObject hidden() throws JSONException {
        JSONObject s = new JSONObject();
        s.put("x", 0.5);
        s.put("y", 0.5);
        s.put("size", 10.0);
        s.put("opacity", 1.0);
        s.put("visible", false);
        return s;
    }

    /**
     * One control's place: the launcher's percentages are the screen's; the game's `size` is a
     * radius in GUI pixels of its 560 x 270 GUI, so the launcher's 45–200 % icon (times its
     * scale) becomes roughly the same share of the screen.
     */
    /** The D-pad: the launcher's size is the radius of the whole pad; the game's is one cell's
     *  half (the pad is 3 cells of 2 * half + 2 across, both sides of the middle), as in dpad_half. */
    private static JSONObject dpadSpec(JSONObject item) throws JSONException {
        JSONObject s = spec(item, 1.6f);
        s.put("size", Math.max(3.0, (s.getDouble("size") - 2.0) / 3.0));
        return s;
    }

    private static JSONObject spec(JSONObject item, float base) throws JSONException {
        JSONObject s = new JSONObject();
        s.put("x", clamp(item.optDouble("x", 50.0), 0.0, 100.0) / 100.0);
        s.put("y", clamp(item.optDouble("y", 50.0), 0.0, 100.0) / 100.0);
        double size = item.optDouble("size", 100.0) * item.optDouble("scale", 1.0) / 100.0;
        s.put("size", clamp(13.0 * size * base, 6.0, base > 1.0f ? 120.0 : 44.0));
        s.put("opacity", clamp(item.optDouble("alpha", 85.0) / 100.0, 0.15, 1.0));
        s.put("visible", !item.optBoolean("hidden", false));
        s.put("in_more", item.optBoolean("inMore", false));
        if (item.has("camera")) s.put("look", item.optBoolean("camera", false));
        return s;
    }

    /** A launcher item the game has no control for: a key it presses, or nothing. */
    private static JSONObject custom(JSONObject item) throws JSONException {
        String action = item.optString("action", "");
        String bind;
        String label;
        if (action.equals("custom")) {
            label = item.optString("icon", "").trim();
            bind = keyFor(item.optString("bind", label));
        } else {
            bind = KEYS.get(action);
            label = item.optString("icon", "").trim();
            if (label.isEmpty() && action.equals("playerlist")) label = "";
            else if (label.isEmpty()) label = "";
        }
        if (bind == null) return null;
        JSONObject b = new JSONObject();
        b.put("x", clamp(item.optDouble("x", 50.0), 0.0, 100.0) / 100.0);
        b.put("y", clamp(item.optDouble("y", 50.0), 0.0, 100.0) / 100.0);
        double size = item.optDouble("size", 100.0) * item.optDouble("scale", 1.0) / 100.0;
        b.put("size", clamp(13.0 * size, 6.0, 44.0));
        b.put("label", label.isEmpty() ? "?" : label.substring(0, Math.min(8, label.length())));
        b.put("bind", bind);
        b.put("sprite", spriteFor(action, ""));
        b.put("in_more", item.optBoolean("inMore", false));
        return b;
    }


    /** The atlas name of a launcher action, matching the editor's spriteFor(). */
    private static String spriteFor(String action, String preset) {
        if (action == null || action.isEmpty()) return "custom";
        if (action.equals("move")) return "dpad".equals(preset) ? "dpad" : "joystick-combined";
        if (action.equals("playerlist")) return "playerlist";
        if (action.equals("custom")) return "custom";
        return action;
    }

    /** `F6` → `key.keyboard.f6`, `key.playerlist` stays a mapping, `/give` is a command. */
    private static String keyFor(String label) {
        if (label.isEmpty()) return null;
        String name = label.trim();
        if (name.startsWith("/")) return name;
        String lower = name.toLowerCase(java.util.Locale.ROOT);
        if (lower.startsWith("key.keyboard.") || lower.startsWith("key.mouse.")) return lower;
        if (lower.startsWith("key.")) {
            if (!lower.matches("key\\.[a-z0-9_.]+")) return null;
            return lower;
        }
        if (!lower.matches("[a-z0-9_.]+")) return null;
        return "key.keyboard." + lower;
    }

    private static double clamp(double v, double lo, double hi) {
        return Math.max(lo, Math.min(hi, v));
    }
}
