//! Create's GUI textures and how its screens lay them out (`AllGuiTextures`, `AllIcons`, `IconButton`, `WideIconButton`, the
//! brass frame and the bars of `ValueSettingsScreen`): every number is a pixel of Create's own sheets under
//! `assets/create/textures/gui/`, and every function returns the list of blits (source in the sheet, destination on the screen)
//! that Create's `GuiGraphics.blit` calls make, so the glue only hands them to the host and the layout is unit-tested.
//!
//! The sheets are Create's art: they are imported from the player's jar when the package is staged (`tools/gui_assets.py`), never
//! committed. A screen draws the textured layout when its first sprite exists and falls back to its flat drawing otherwise.
//!
//! Differences from Create, for the README:
//! - `UIRenderHelper.drawStretched` and `drawCropped` come from the Catnip library, which has no source here: stretched is the
//!   whole piece scaled into the box, cropped is the piece's top left corner at its own size.
//! - A pressed button (`BUTTON_DOWN`, drawn while the left mouse button is held over it) is never shown: the screens' hooks
//!   don't see the button's state between clicks.

use super::trains::station_screen::{icon_source, IconPiece, IconType};

/// Every sheet is read as 256 x 256 (`AllGuiTextures` blits with the default sheet size).
pub const SHEET: i32 = 256;

/// A piece of one of Create's GUI sheets (`AllGuiTextures(location, startX, startY, width, height)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gui {
    /// The file under `textures/gui/`, without `.png`.
    pub sheet: &'static str,
    pub u: i32,
    pub v: i32,
    pub w: i32,
    pub h: i32,
}

pub(crate) const fn gui(sheet: &'static str, u: i32, v: i32, w: i32, h: i32) -> Gui {
    Gui { sheet, u, v, w, h }
}

/// Every sheet the mod's screens read: the staging step copies these files from the jar.
pub const SHEETS: [&str; 14] = [
    "schedule_2",
    "assemble",
    "widgets",
    "icons",
    "value_settings",
    "clipboard",
    "schematics",
    "schematics_2",
    "toolbox",
    "stock_keeper",
    "stock_keeper_categories",
    "requester",
    "schedule",
    "display_link",
];

/// The GUI atlas name of a sheet.
pub fn sprite_name(sheet: &str) -> String {
    format!("create:gui/{sheet}")
}

/// One `blit`: part `src` (`[x, y, w, h]` in the sheet's pixels) drawn stretched into `dst` (GUI pixels), with an opacity.
#[derive(Clone, Debug, PartialEq)]
pub struct Blit {
    pub sprite: String,
    pub src: [f32; 4],
    pub dst: [f32; 4],
    pub alpha: f32,
}

impl Gui {
    /// `AllGuiTextures.render(graphics, x, y)`.
    pub fn render(&self, x: i32, y: i32) -> Blit {
        self.stretched(x, y, self.w, self.h)
    }

    /// `UIRenderHelper.drawStretched`: the whole piece scaled into `w x h`.
    pub fn stretched(&self, x: i32, y: i32, w: i32, h: i32) -> Blit {
        Blit {
            sprite: sprite_name(self.sheet),
            src: [self.u as f32, self.v as f32, self.w as f32, self.h as f32],
            dst: [x as f32, y as f32, w as f32, h as f32],
            alpha: 1.0,
        }
    }

    /// `UIRenderHelper.drawCropped`: the piece's corner at its own scale, `w x h` of it.
    pub fn cropped(&self, x: i32, y: i32, w: i32, h: i32) -> Blit {
        Blit {
            sprite: sprite_name(self.sheet),
            src: [self.u as f32, self.v as f32, w as f32, h as f32],
            dst: [x as f32, y as f32, w as f32, h as f32],
            alpha: 1.0,
        }
    }
}

impl Blit {
    pub fn with_alpha(mut self, alpha: f32) -> Blit {
        self.alpha = alpha;
        self
    }

    /// `0xAARRGGBB` for a tint that only changes the opacity (`RenderSystem.setShaderColor(1, 1, 1, alpha)`); none for opaque.
    pub fn tint(&self) -> Option<u32> {
        (self.alpha < 1.0).then(|| ((self.alpha.clamp(0.0, 1.0) * 255.0).round() as u32) << 24 | 0x00FF_FFFF)
    }
}

// --- the Train Station's screens (`AllGuiTextures`) -------------------------------------------------------------

/// `STATION` and `STATION_ASSEMBLING`: the two windows.
pub const STATION: Gui = gui("schedule_2", 0, 111, 200, 127);
pub const STATION_ASSEMBLING: Gui = gui("assemble", 0, 0, 200, 178);
/// The train name's text box, drawn in three pieces with the middle stretched.
pub const STATION_TEXTBOX_TOP: Gui = gui("assemble", 1, 179, 150, 18);
pub const STATION_TEXTBOX_MIDDLE: Gui = gui("assemble", 1, 198, 150, 1);
pub const STATION_TEXTBOX_BOTTOM: Gui = gui("assemble", 1, 200, 150, 4);
pub const STATION_TEXTBOX_SPEECH: Gui = gui("assemble", 152, 179, 8, 6);
/// The pencils that say a name can be edited.
pub const STATION_EDIT_NAME: Gui = gui("schedule_2", 0, 239, 13, 13);
pub const STATION_EDIT_TRAIN_NAME: Gui = gui("schedule_2", 89, 239, 13, 13);
/// The wide buttons' own icons (24 x 16).
pub const I_NEW_TRAIN: Gui = gui("schedule_2", 14, 239, 24, 16);
pub const I_DISASSEMBLE_TRAIN: Gui = gui("schedule_2", 39, 239, 24, 16);
pub const I_ASSEMBLE_TRAIN: Gui = gui("schedule_2", 64, 239, 24, 16);

/// The train icons' sheet (`TrainIconType.sheet`, `assemble.png`) is [`STATION_ASSEMBLING`]'s.
pub fn train_piece(icon: IconType, piece: &IconPiece, train_x: f32, y: f32) -> Blit {
    let (u, v, w, h) = icon_source(icon, piece.length_or_engine);
    Blit {
        sprite: sprite_name("assemble"),
        src: [u as f32, v as f32, w as f32, h as f32],
        dst: [train_x + piece.x as f32, y, w as f32, h as f32],
        alpha: piece.alpha.clamp(0.0, 1.0),
    }
}

/// The speech bubble's tip under the train icon: `ms.translate(speech_x, 0, 0)` then `render(graphics, x, y + 38)`.
pub fn station_speech(x: i32, y: i32, speech_x: f32) -> Blit {
    let mut b = STATION_TEXTBOX_SPEECH.render(x, y + 38);
    b.dst[0] += speech_x;
    b
}

/// The train name box: `TOP` at (21, 42), the middle stretched over 26 rows from 60, `BOTTOM` at 86.
pub fn station_textbox(x: i32, y: i32) -> [Blit; 3] {
    [
        STATION_TEXTBOX_TOP.render(x + 21, y + 42),
        STATION_TEXTBOX_MIDDLE.stretched(x + 21, y + 60, 150, 26),
        STATION_TEXTBOX_BOTTOM.render(x + 21, y + 86),
    ]
}

// --- `AllIcons` ---------------------------------------------------------------------------------------------------

/// `AllIcons`: 16 x 16 cells of `icons.png`, `(column, row)` from `newRow()` / `next()`.
pub const fn icon(column: i32, row: i32) -> Gui {
    gui("icons", column * 16, row * 16, 16, 16)
}

pub const I_PRIORITY_VERY_LOW: Gui = icon(4, 0);
pub const I_CONFIRM: Gui = icon(0, 1);
pub const I_VIEW_SCHEDULE: Gui = icon(12, 3);
pub const I_DISABLE: Gui = icon(8, 10);

// --- `IconButton` -----------------------------------------------------------------------------------------------

/// `AllGuiTextures.BUTTON*`, 18 x 18 on `widgets.png`.
pub const BUTTON: Gui = gui("widgets", 0, 0, 18, 18);
pub const BUTTON_HOVER: Gui = gui("widgets", 18, 0, 18, 18);
pub const BUTTON_DOWN: Gui = gui("widgets", 36, 0, 18, 18);
pub const BUTTON_GREEN: Gui = gui("widgets", 72, 0, 18, 18);
pub const BUTTON_DISABLED: Gui = gui("widgets", 90, 0, 18, 18);

/// `IconButton.doRender`: the background by state (disabled first, then pressed over it, hovered, green).
pub fn button_background(active: bool, hovered: bool, pressed: bool, green: bool) -> Gui {
    if !active {
        BUTTON_DISABLED
    } else if hovered && pressed {
        BUTTON_DOWN
    } else if hovered {
        BUTTON_HOVER
    } else if green {
        BUTTON_GREEN
    } else {
        BUTTON
    }
}

/// `IconButton` (18 wide) or `WideIconButton` (26 wide: the background again from its second column, 9 across) with its icon
/// one pixel in. `icon` is 16 x 16 for an `AllIcons` cell, 24 x 16 for a wide button's own.
pub fn icon_button(x: i32, y: i32, wide: bool, background: Gui, icon: Gui) -> Vec<Blit> {
    let mut out = vec![background.render(x, y)];
    if wide {
        out.push(Blit {
            sprite: sprite_name(background.sheet),
            src: [(background.u + 1) as f32, background.v as f32, (background.w - 1) as f32, background.h as f32],
            dst: [(x + 9) as f32, y as f32, (background.w - 1) as f32, background.h as f32],
            alpha: 1.0,
        });
    }
    out.push(icon.render(x + 1, y + 1));
    out
}

// --- `ValueSettingsScreen` ----------------------------------------------------------------------------------------

pub const VALUE_SETTINGS_MILESTONE: Gui = gui("value_settings", 0, 0, 7, 8);
pub const VALUE_SETTINGS_WIDE_MILESTONE: Gui = gui("value_settings", 75, 14, 13, 8);
pub const VALUE_SETTINGS_BAR: Gui = gui("value_settings", 7, 0, 249, 8);
pub const VALUE_SETTINGS_BAR_BG: Gui = gui("value_settings", 75, 9, 1, 1);
pub const VALUE_SETTINGS_OUTER_BG: Gui = gui("value_settings", 80, 9, 1, 1);
pub const VALUE_SETTINGS_CURSOR_LEFT: Gui = gui("value_settings", 0, 9, 3, 14);
pub const VALUE_SETTINGS_CURSOR: Gui = gui("value_settings", 4, 9, 56, 14);
pub const VALUE_SETTINGS_CURSOR_RIGHT: Gui = gui("value_settings", 61, 9, 3, 14);
pub const VALUE_SETTINGS_CURSOR_ICON: Gui = gui("value_settings", 0, 44, 22, 20);
pub const VALUE_SETTINGS_LABEL_BG: Gui = gui("value_settings", 0, 31, 161, 11);
pub const BRASS_FRAME_TL: Gui = gui("value_settings", 65, 9, 4, 4);
pub const BRASS_FRAME_TR: Gui = gui("value_settings", 70, 9, 4, 4);
pub const BRASS_FRAME_BL: Gui = gui("value_settings", 65, 19, 4, 4);
pub const BRASS_FRAME_BR: Gui = gui("value_settings", 70, 19, 4, 4);
pub const BRASS_FRAME_LEFT: Gui = gui("value_settings", 65, 14, 3, 4);
pub const BRASS_FRAME_RIGHT: Gui = gui("value_settings", 71, 14, 3, 4);
pub const BRASS_FRAME_TOP: Gui = gui("value_settings", 0, 24, 256, 3);
pub const BRASS_FRAME_BOTTOM: Gui = gui("value_settings", 0, 27, 256, 3);

/// `ValueSettingsScreen.renderBrassFrame`: four corners, the sides stretched, the top and bottom cropped.
pub fn brass_frame(x: i32, y: i32, w: i32, h: i32) -> Vec<Blit> {
    let mut out = vec![
        BRASS_FRAME_TL.render(x, y),
        BRASS_FRAME_TR.render(x + w - 4, y),
        BRASS_FRAME_BL.render(x, y + h - 4),
        BRASS_FRAME_BR.render(x + w - 4, y + h - 4),
    ];
    if h > 8 {
        out.push(BRASS_FRAME_LEFT.stretched(x, y + 4, 3, h - 8));
        out.push(BRASS_FRAME_RIGHT.stretched(x + w - 3, y + 4, 3, h - 8));
    }
    if w > 8 {
        out.push(BRASS_FRAME_TOP.cropped(x + 4, y, w - 8, 3));
        out.push(BRASS_FRAME_BOTTOM.cropped(x + 4, y + h - 3, w - 8, 3));
    }
    out
}

/// A bar of `width` pixels from `x`: `VALUE_SETTINGS_BAR` tiled every `width - 1` pixels of it, the last tile cropped.
pub fn bar_tiles(x: i32, y: i32, width: i32) -> Vec<Blit> {
    let step = VALUE_SETTINGS_BAR.w - 1;
    let mut out = Vec::new();
    let mut at = 0;
    while at < width {
        out.push(VALUE_SETTINGS_BAR.cropped(x + at, y, step.min(width - at), 8));
        at += step;
    }
    out
}

/// `ValueSettingsScreen.renderWindow`'s cursor on a bar: its width is the text's rounded down to even, plus 3; `(x, y)` is
/// the value's place on the bar. Returns the blits and where the text goes.
pub fn cursor(text_width: f32, x: f32, y: f32) -> (Vec<Blit>, [i32; 2]) {
    let width = (text_width as i32 / 2) * 2 + 3;
    let (cx, cy) = (x as i32 - width / 2, y as i32 - 7);
    let mut blits = vec![VALUE_SETTINGS_CURSOR_LEFT.render(cx - 3, cy)];
    // The middle piece is 56 wide: a longer cursor repeats it.
    let mut at = 0;
    while at < width {
        blits.push(VALUE_SETTINGS_CURSOR.cropped(cx + at, cy, VALUE_SETTINGS_CURSOR.w.min(width - at), 14));
        at += VALUE_SETTINGS_CURSOR.w;
    }
    blits.push(VALUE_SETTINGS_CURSOR_RIGHT.render(cx + width, cy));
    (blits, [cx + 2, cy + 3])
}

/// The cursor of a board of icons (`VALUE_SETTINGS_CURSOR_ICON` at the cursor's corner moved by (-2, -3)); `icon_width` is 16.
pub fn icon_cursor(x: f32, y: f32) -> Blit {
    let width = (16 / 2) * 2 + 3;
    VALUE_SETTINGS_CURSOR_ICON.render(x as i32 - width / 2 - 2, y as i32 - 7 - 3)
}


// --- the Schedule editor and the Display Link screen (`AllGuiTextures`, `AllIcons`) ---------------------------------

pub const SCHEDULE: Gui = gui("schedule", 0, 0, 256, 226);
pub const SCHEDULE_CARD_DARK: Gui = gui("schedule", 5, 233, 1, 1);
pub const SCHEDULE_CARD_MEDIUM: Gui = gui("schedule", 6, 233, 1, 1);
pub const SCHEDULE_CARD_LIGHT: Gui = gui("schedule", 7, 233, 1, 1);
pub const SCHEDULE_CARD_MOVE_UP: Gui = gui("schedule", 51, 230, 12, 12);
pub const SCHEDULE_CARD_MOVE_DOWN: Gui = gui("schedule", 65, 230, 12, 12);
pub const SCHEDULE_CARD_REMOVE: Gui = gui("schedule", 51, 243, 12, 12);
pub const SCHEDULE_CARD_DUPLICATE: Gui = gui("schedule", 65, 243, 12, 12);
pub const SCHEDULE_CARD_NEW: Gui = gui("schedule", 79, 239, 16, 16);
pub const SCHEDULE_CONDITION_NEW: Gui = gui("schedule", 96, 239, 19, 16);
pub const SCHEDULE_CONDITION_LEFT: Gui = gui("schedule", 116, 239, 6, 16);
pub const SCHEDULE_CONDITION_LEFT_CLEAN: Gui = gui("schedule", 147, 239, 2, 16);
pub const SCHEDULE_CONDITION_MIDDLE: Gui = gui("schedule", 123, 239, 1, 16);
pub const SCHEDULE_CONDITION_ITEM: Gui = gui("schedule", 125, 239, 18, 16);
pub const SCHEDULE_CONDITION_RIGHT: Gui = gui("schedule", 144, 239, 2, 16);
pub const SCHEDULE_CONDITION_APPEND: Gui = gui("schedule", 150, 245, 10, 10);
pub const SCHEDULE_SCROLL_LEFT: Gui = gui("schedule", 161, 247, 4, 8);
pub const SCHEDULE_SCROLL_RIGHT: Gui = gui("schedule", 166, 247, 4, 8);
pub const SCHEDULE_STRIP_DARK: Gui = gui("schedule", 5, 235, 3, 1);
pub const SCHEDULE_STRIP_LIGHT: Gui = gui("schedule", 5, 237, 3, 1);
pub const SCHEDULE_STRIP_WAIT: Gui = gui("schedule", 1, 239, 11, 16);
pub const SCHEDULE_STRIP_TRAVEL: Gui = gui("schedule", 12, 239, 11, 16);
pub const SCHEDULE_STRIP_DOTTED: Gui = gui("schedule", 23, 239, 11, 16);
pub const SCHEDULE_STRIP_END: Gui = gui("schedule", 34, 239, 11, 16);
pub const SCHEDULE_STRIP_ACTION: Gui = gui("schedule", 209, 239, 11, 16);
pub const SCHEDULE_POINTER: Gui = gui("schedule", 185, 239, 21, 16);
pub const SCHEDULE_POINTER_OFFSCREEN: Gui = gui("schedule", 171, 239, 13, 16);
pub const SCHEDULE_EDITOR: Gui = gui("schedule_2", 0, 0, 256, 89);
pub const SCHEDULE_EDITOR_ADDITIONAL_SLOT: Gui = gui("schedule_2", 55, 47, 32, 18);
pub const SCHEDULE_EDITOR_INACTIVE_SLOT: Gui = gui("schedule_2", 0, 91, 18, 18);
pub const PLAYER_INVENTORY: Gui = gui("player_inventory", 0, 0, 176, 108);
/// The Display Link's window and the strips behind its settings (`DATA_GATHERER`, `DATA_AREA*`).
pub const DATA_GATHERER: Gui = gui("display_link", 0, 0, 235, 162);
pub const DATA_AREA_START: Gui = gui("display_link", 0, 163, 2, 18);
pub const DATA_AREA_SPEECH: Gui = gui("display_link", 8, 163, 5, 18);
pub const DATA_AREA: Gui = gui("display_link", 3, 163, 1, 18);
pub const DATA_AREA_END: Gui = gui("display_link", 5, 163, 2, 18);
pub const I_ADD: Gui = icon(0, 0);
pub const I_TRASH: Gui = icon(1, 0);
pub const I_PRIORITY_LOW: Gui = icon(5, 0);
pub const I_PRIORITY_VERY_HIGH: Gui = icon(7, 0);
pub const I_REFRESH: Gui = icon(3, 1);

/// `ModularGuiLine.box`: a strip behind one setting, `width` wide from `x`; the first one of a speech bubble starts with the
/// bubble's tip (3 to the left).
pub fn data_area(x: i32, y: i32, width: i32, speech: bool) -> Vec<Blit> {
    let start = if speech { DATA_AREA_SPEECH.render(x - 3, y) } else { DATA_AREA_START.render(x, y) };
    vec![DATA_AREA.stretched(x, y, width, 18), start, DATA_AREA_END.render(x + width - 2, y)]
}

/// `Indicator`-less cards: the three nested rectangles of a schedule card (`renderScheduleEntry`), `supports` for the header colour.
pub fn schedule_card(x: i32, y: i32, width: i32, height: i32, header: i32, supports: bool) -> Vec<Blit> {
    vec![
        SCHEDULE_CARD_LIGHT.stretched(x, y + 1, width, height - 2),
        SCHEDULE_CARD_LIGHT.stretched(x + 1, y, width - 2, height),
        SCHEDULE_CARD_DARK.stretched(x + 1, y + 1, width - 2, height - 2),
        SCHEDULE_CARD_MEDIUM.stretched(x + 2, y + 2, width - 4, height - 4),
        (if supports { SCHEDULE_CARD_LIGHT } else { SCHEDULE_CARD_MEDIUM }).stretched(x + 2, y + 2, width - 4, header),
    ]
}

/// `renderInput`: the strip behind a stop's or condition's summary, `size` wide; `clean` leaves out the left rounding.
pub fn condition_field(x: i32, y: i32, size: i32, clean: bool, item: bool) -> Vec<Blit> {
    let mut out = vec![SCHEDULE_CONDITION_MIDDLE.stretched(x, y, size, 16)];
    out.push(if clean { SCHEDULE_CONDITION_LEFT_CLEAN.render(x, y) } else { SCHEDULE_CONDITION_LEFT.render(x - 3, y) });
    out.push(SCHEDULE_CONDITION_RIGHT.render(x + size - 2, y));
    if item {
        out.push(SCHEDULE_CONDITION_ITEM.render(x + 3, y));
    }
    out
}

/// Clips a blit to a rectangle `[x, y, w, h]`: the source follows the destination (what `enableScissor` does). None when nothing shows.
pub fn clip_blit(b: &Blit, clip: [f32; 4]) -> Option<Blit> {
    let (x0, y0) = (b.dst[0].max(clip[0]), b.dst[1].max(clip[1]));
    let (x1, y1) = ((b.dst[0] + b.dst[2]).min(clip[0] + clip[2]), (b.dst[1] + b.dst[3]).min(clip[1] + clip[3]));
    if x1 <= x0 || y1 <= y0 || b.dst[2] <= 0.0 || b.dst[3] <= 0.0 {
        return None;
    }
    let (sx, sy) = (b.src[2] / b.dst[2], b.src[3] / b.dst[3]);
    Some(Blit {
        sprite: b.sprite.clone(),
        src: [b.src[0] + (x0 - b.dst[0]) * sx, b.src[1] + (y0 - b.dst[1]) * sy, (x1 - x0) * sx, (y1 - y0) * sy],
        dst: [x0, y0, x1 - x0, y1 - y0],
        alpha: b.alpha,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::trains::station_screen::{icon_strip, ICON_TYPES};

    #[test]
    fn icons_sit_on_the_sheet_by_row_and_column() {
        assert_eq!((I_CONFIRM.u, I_CONFIRM.v), (0, 16));
        assert_eq!((I_PRIORITY_VERY_LOW.u, I_PRIORITY_VERY_LOW.v), (64, 0));
        assert_eq!((I_VIEW_SCHEDULE.u, I_VIEW_SCHEDULE.v), (192, 48));
        assert_eq!((I_DISABLE.u, I_DISABLE.v), (128, 160));
    }

    #[test]
    fn a_button_picks_its_look_as_icon_button_does() {
        assert_eq!(button_background(false, true, true, false), BUTTON_DISABLED);
        assert_eq!(button_background(true, true, true, false), BUTTON_DOWN);
        assert_eq!(button_background(true, true, false, false), BUTTON_HOVER);
        assert_eq!(button_background(true, false, true, true), BUTTON_GREEN);
        assert_eq!(button_background(true, false, false, false), BUTTON);
    }

    #[test]
    fn a_wide_button_repeats_its_background_from_the_second_column() {
        let narrow = icon_button(10, 20, false, BUTTON, I_CONFIRM);
        assert_eq!(narrow.len(), 2);
        assert_eq!(narrow[1].dst, [11.0, 21.0, 16.0, 16.0]);
        let wide = icon_button(10, 20, true, BUTTON_HOVER, I_NEW_TRAIN);
        assert_eq!(wide.len(), 3);
        assert_eq!(wide[0].dst, [10.0, 20.0, 18.0, 18.0]);
        // 17 wide from the hover sprite's second column, at 9 across: the button's 26 pixels.
        assert_eq!(wide[1].src, [19.0, 0.0, 17.0, 18.0]);
        assert_eq!(wide[1].dst, [19.0, 20.0, 17.0, 18.0]);
        assert_eq!(wide[2].dst, [11.0, 21.0, 24.0, 16.0]);
    }

    #[test]
    fn the_station_text_box_is_three_pieces() {
        let [top, middle, bottom] = station_textbox(100, 50);
        assert_eq!(top.dst, [121.0, 92.0, 150.0, 18.0]);
        assert_eq!(middle.src, [1.0, 198.0, 150.0, 1.0]);
        assert_eq!(middle.dst, [121.0, 110.0, 150.0, 26.0]);
        assert_eq!(bottom.dst, [121.0, 136.0, 150.0, 4.0]);
        // 18 + 26 + 4 rows: the box is 48 high, as the flat one was.
        assert_eq!(bottom.dst[1] + 4.0 - top.dst[1], 48.0);
    }

    #[test]
    fn train_pieces_read_the_icon_sheet_and_fade() {
        let strip = icon_strip(&[4, 4], false, 60.0, 200);
        let engine = strip.last().unwrap();
        let blit = train_piece(ICON_TYPES[0], engine, 100.5, 70.0);
        // `TrainIconType.render`: x + 62 across the sheet from the type's own x, 19 x 10.
        assert_eq!(blit.src, [(2 + 62) as f32, 205.0, 19.0, 10.0]);
        assert_eq!(blit.dst[1..], [70.0, 19.0, 10.0]);
        assert_eq!(blit.sprite, "create:gui/assemble");
        assert_eq!(blit.dst[0], 100.5 + engine.x as f32);
        assert_eq!(station_speech(100, 50, 40.5).dst, [140.5, 88.0, 8.0, 6.0]);
        let faded = STATION.render(0, 0).with_alpha(0.5);
        assert_eq!(faded.tint(), Some(0x80FF_FFFF));
        assert_eq!(STATION.render(0, 0).tint(), None);
    }

    #[test]
    fn the_brass_frame_has_corners_sides_and_cropped_edges() {
        let frame = brass_frame(10, 20, 100, 60);
        assert_eq!(frame.len(), 8);
        assert_eq!(frame[3].dst, [106.0, 76.0, 4.0, 4.0]);
        assert_eq!(frame[4].dst, [10.0, 24.0, 3.0, 52.0]);
        assert_eq!(frame[6].dst, [14.0, 20.0, 92.0, 3.0]);
        assert_eq!(frame[6].src, [0.0, 24.0, 92.0, 3.0]);
        // Too small for sides or edges: only the corners.
        assert_eq!(brass_frame(0, 0, 8, 8).len(), 4);
    }

    #[test]
    fn a_long_bar_is_tiled_with_a_cropped_end() {
        let tiles = bar_tiles(5, 7, 600);
        assert_eq!(tiles.len(), 3);
        assert_eq!(tiles[0].dst, [5.0, 7.0, 248.0, 8.0]);
        assert_eq!(tiles[1].dst[0], 253.0);
        assert_eq!(tiles[2].dst, [501.0, 7.0, 104.0, 8.0]);
        assert_eq!(bar_tiles(0, 0, 100)[0].dst[2], 100.0);
    }

    #[test]
    fn the_cursor_is_centred_on_its_value_with_even_text() {
        // `font.width / 2 * 2 + 3`: 25 wide text is 27 wide.
        let (blits, text) = cursor(25.0, 100.7, 40.2);
        assert_eq!(blits[1].dst, [87.0, 33.0, 27.0, 14.0]);
        assert_eq!(blits[0].dst[0], 84.0);
        assert_eq!(blits[2].dst[0], 114.0);
        assert_eq!(blits.len(), 3);
        assert_eq!(text, [89, 36]);
        // The middle piece is only 56 wide: a longer cursor repeats it (203 = 56 * 3 + 35).
        let long = cursor(200.0, 100.0, 40.0).0;
        assert_eq!(long.len(), 6);
        assert_eq!(long[4].dst[2], 35.0);
        assert_eq!(long[5].dst[0], 100.0 - 101.0 + 203.0);
    }

    #[test]
    fn a_clipped_blit_keeps_its_scale() {
        let b = SCHEDULE_CARD_NEW.render(10, 10);
        let c = clip_blit(&b, [0.0, 0.0, 100.0, 14.0]).unwrap();
        assert_eq!(c.dst, [10.0, 10.0, 16.0, 4.0]);
        assert_eq!(c.src, [79.0, 239.0, 16.0, 4.0]);
        let c = clip_blit(&b, [18.0, 0.0, 100.0, 100.0]).unwrap();
        assert_eq!(c.dst, [18.0, 10.0, 8.0, 16.0]);
        assert_eq!(c.src, [87.0, 239.0, 8.0, 16.0]);
        assert!(clip_blit(&b, [0.0, 30.0, 10.0, 10.0]).is_none());
    }

    #[test]
    fn a_data_area_is_three_pieces_and_a_card_five() {
        let area = data_area(100, 50, 40, true);
        assert_eq!(area[1].dst, [97.0, 50.0, 5.0, 18.0]);
        assert_eq!(area[2].dst, [138.0, 50.0, 2.0, 18.0]);
        assert_eq!(schedule_card(0, 0, 195, 50, 22, true).len(), 5);
        assert_eq!(condition_field(0, 0, 100, true, true).len(), 4);
    }

}
