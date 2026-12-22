//! The Schedule editor (`ScheduleScreen`, `ScheduleMenu`, `ScheduleEditPacket`) on a mod screen of its own. Right-clicking a Train
//! Schedule opens it (`schedule.rs` asks `open`): the server sends the schedule and the ids of the player's items (`create:schedule_open`),
//! the screen edits its own copy (all of that is `create_kinetics::rules::trains::schedule_screen`) and sends the whole schedule back
//! when it closes (`create:schedule_edit`), which the server writes to the Schedule in the main hand. `/schedule` keeps working.
//!
//! Drawn with Create's `schedule.png`, `schedule_2.png`, `player_inventory.png` and `icons.png` (`rules::gui_textures`); where a sheet
//! is missing the cards are flat rectangles. The list is clipped by hand (`clip_blit`): text and items only show when they fit in it.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, PoisonError};

use create_kinetics::rules::gui_textures::{self as tex, Blit, Gui};
use create_kinetics::rules::trains::schedule::Schedule;
use create_kinetics::rules::trains::schedule_screen::{
    self as rules, Input, Out, ScheduleScreen, CARD_HEADER, CARD_WIDTH, HEIGHT, WIDTH,
};
use create_kinetics::rules::trains::station_screen::{Rect, TextField};
use crate::compat::{
    ClientTickPostEvent, Flow, Hooks, Host, NetFromClientEvent, NetFromServerEvent, PlayerTickEvent, ScreenCharTypedPreEvent,
    ScreenClosingEvent, ScreenKeyPressedPreEvent, ScreenMouseButtonPressedPreEvent, ScreenMouseScrolledPreEvent, ScreenRenderPostEvent, Text,
};

use super::gui_draw::blit;
use super::schedule as item;
use super::train_net as net;

const MOD: &str = "create";
pub const OPEN_CHANNEL: &str = "create:schedule_open";
pub const EDIT_CHANNEL: &str = "create:schedule_edit";
/// Bytes of a saved schedule the server takes.
const MAX_MESSAGE: usize = 200_000;

struct Screens;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Screens)
}

// --- the server's half ----------------------------------------------------------------------------------------------------

static INBOX: LazyLock<Mutex<HashMap<u128, String>>> = LazyLock::new(Mutex::default);

/// Opens the editor on the player's client with the schedule they hold; false when the message could not be sent (then the
/// caller prints the stops).
pub fn open(host: &mut dyn Host, uuid: u128, schedule: &Schedule) -> bool {
    let items = rules::item_ids(&host.carried_items());
    let data = rules::encode_open(schedule, &items);
    host.net_send_to_player(uuid, OPEN_CHANNEL, data.as_bytes()).is_ok()
}

// --- the client's half ----------------------------------------------------------------------------------------------------

struct Open {
    screen: ScheduleScreen,
    /// The window's size (GUI pixels) as of the last frame.
    size: [i32; 2],
    close: bool,
}

impl Open {
    fn corner(&self) -> (i32, i32) {
        ((self.size[0] - WIDTH) / 2, (self.size[1] - HEIGHT) / 2)
    }

    fn rel(&self, mouse: [f32; 2]) -> (i32, i32) {
        let (l, t) = self.corner();
        (mouse[0] as i32 - l, mouse[1] as i32 - t)
    }
}

static CLIENT: Mutex<Option<Open>> = Mutex::new(None);
static OUTBOX: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn client() -> std::sync::MutexGuard<'static, Option<Open>> {
    CLIENT.lock().unwrap_or_else(PoisonError::into_inner)
}

fn shown(host: &dyn Host) -> bool {
    host.mod_screen() == Some(MOD)
}

impl Hooks for Screens {
    fn net_from_server(&self, host: &mut dyn Host, event: &mut NetFromServerEvent<'_>) {
        if event.channel != OPEN_CHANNEL {
            return;
        }
        let Some((schedule, items)) = std::str::from_utf8(event.data).ok().and_then(rules::decode_open) else { return };
        if host.mod_screen_open(MOD) {
            *client() = Some(Open { screen: ScheduleScreen::new(schedule, items), size: [0, 0], close: false });
        }
    }

    fn client_tick_post(&self, host: &mut dyn Host, _: &mut ClientTickPostEvent) {
        if !host.window() {
            return;
        }
        let messages = std::mem::take(&mut *OUTBOX.lock().unwrap_or_else(PoisonError::into_inner));
        for m in messages {
            let _ = host.net_send_to_server(EDIT_CHANNEL, m.as_bytes());
        }
        let mut c = client();
        let Some(open) = c.as_mut() else { return };
        if !shown(&*host) {
            // Another screen took its place: what was edited is still sent.
            let open = c.take();
            drop(c);
            if let Some(open) = open {
                OUTBOX.lock().unwrap_or_else(PoisonError::into_inner).push(rules::encode_schedule(&open.screen.schedule));
            }
            return;
        }
        if open.close {
            *c = None;
            drop(c);
            host.mod_screen_close(MOD);
            return;
        }
        open.screen.tick();
    }

    /// `removed()`: the schedule goes to the server.
    fn screen_closing(&self, _: &dyn Host, event: &mut ScreenClosingEvent<'_>) {
        if event.screen.id != "mod" {
            return;
        }
        let Some(open) = client().take() else { return };
        OUTBOX.lock().unwrap_or_else(PoisonError::into_inner).push(rules::encode_schedule(&open.screen.schedule));
    }

    fn screen_render_post(&self, host: &dyn Host, event: &mut ScreenRenderPostEvent<'_>) {
        if event.screen.id != "mod" || !shown(host) {
            return;
        }
        let mut c = client();
        let Some(open) = c.as_mut() else { return };
        open.size = [event.batch.width as i32, event.batch.height as i32];
        draw(host, event, open);
    }

    fn screen_mouse_button_pressed_pre(&self, host: &dyn Host, event: &mut ScreenMouseButtonPressedPreEvent<'_>) -> Flow {
        if event.screen.id != "mod" || !shown(host) {
            return Flow::Continue;
        }
        let mut c = client();
        let Some(open) = c.as_mut() else { return Flow::Continue };
        if open.size[0] == 0 {
            return Flow::Cancel;
        }
        let rel = open.rel(event.screen.mouse);
        let shift = host.has_shift_down();
        let measure = |s: &str| host.text_width(s);
        for out in open.screen.click(rel, event.button, shift, &measure) {
            match out {
                Out::Close => open.close = true,
            }
        }
        Flow::Cancel
    }

    fn screen_mouse_scrolled_pre(&self, host: &dyn Host, event: &mut ScreenMouseScrolledPreEvent<'_>) -> Flow {
        if event.screen.id != "mod" || !shown(host) {
            return Flow::Continue;
        }
        let mut c = client();
        let Some(open) = c.as_mut() else { return Flow::Continue };
        let rel = open.rel(event.screen.mouse);
        let measure = |s: &str| host.text_width(s);
        open.screen.scrolled(rel, event.scroll[1] as f32, host.has_shift_down(), &measure);
        Flow::Cancel
    }

    fn screen_char_typed_pre(&self, host: &dyn Host, event: &mut ScreenCharTypedPreEvent<'_>) -> Flow {
        if event.screen.id != "mod" || !shown(host) {
            return Flow::Continue;
        }
        let mut c = client();
        let Some(open) = c.as_mut() else { return Flow::Continue };
        open.screen.typed(event.c);
        Flow::Cancel
    }

    fn screen_key_pressed_pre(&self, host: &dyn Host, event: &mut ScreenKeyPressedPreEvent<'_>) -> Flow {
        if event.screen.id != "mod" || !shown(host) {
            return Flow::Continue;
        }
        let mut c = client();
        let Some(open) = c.as_mut() else { return Flow::Continue };
        if event.key == "key.keyboard.escape" {
            // Escape leaves the editor first, then the screen.
            return if open.screen.escape() { Flow::Continue } else { Flow::Cancel };
        }
        if open.screen.key(event.key) {
            return Flow::Cancel;
        }
        // Typing in a text box keeps the keys (the inventory key must not close the screen).
        if open.screen.editor.as_ref().is_some_and(|e| e.text_focused()) { Flow::Cancel } else { Flow::Continue }
    }

    /// What the screen said (`create:schedule_edit`), kept for the player's own tick.
    fn net_from_client(&self, _: &mut dyn Host, event: &mut NetFromClientEvent<'_>) {
        if event.channel != EDIT_CHANNEL || event.data.len() > MAX_MESSAGE {
            return;
        }
        let Ok(text) = std::str::from_utf8(event.data) else { return };
        net::lock(&INBOX).insert(event.player, text.to_owned());
    }

    fn player_tick(&self, host: &mut dyn Host, _: &mut PlayerTickEvent) {
        let Some(player) = host.acting_player() else { return };
        let Some(text) = net::lock(&INBOX).remove(&player.uuid) else { return };
        // `ScheduleEditPacket.handle`: only a Schedule in the main hand takes it.
        if host.held_stack(player.uuid).is_none_or(|s| &*s.item != item::SCHEDULE) {
            return;
        }
        if let Some(schedule) = rules::decode_schedule(&text) {
            item::store_edit(player.uuid, &schedule);
        }
    }
}

// --- drawing ---------------------------------------------------------------------------------------------------------------

const DIM: u32 = 0x60_101010;
const PANEL: u32 = 0xFF_D8CCB4;
const FRAME: u32 = 0xFF_8C7A5E;
const CARD: u32 = 0xFF_6B5B45;
const CARD_HEAD: u32 = 0xFF_8C7A5E;
const FIELD: u32 = 0xFF_34312D;
const FIELD_HOVER: u32 = 0xFF_4A4640;
const INK: u32 = 0x50_5050;
const WHITE: u32 = 0xF2_F2EE;

struct Pen<'a> {
    host: &'a dyn Host,
    clip: Option<[f32; 4]>,
}

impl Pen<'_> {
    /// Blits, clipped; false when the sheet is not in the package.
    fn blits(&self, event: &mut ScreenRenderPostEvent<'_>, list: &[Blit]) -> bool {
        let mut ok = true;
        for (i, b) in list.iter().enumerate() {
            let b = match self.clip {
                Some(clip) => match tex::clip_blit(b, clip) {
                    Some(b) => b,
                    None => continue,
                },
                None => b.clone(),
            };
            let drawn = blit(self.host, event.batch, &b);
            if i == 0 && !drawn {
                ok = false;
            }
        }
        ok
    }

    fn one(&self, event: &mut ScreenRenderPostEvent<'_>, g: Gui, x: i32, y: i32) -> bool {
        self.blits(event, &[g.render(x, y)])
    }

    fn fill(&self, event: &mut ScreenRenderPostEvent<'_>, r: [f32; 4], argb: u32) {
        let r = match self.clip {
            Some(c) => {
                let (x0, y0) = (r[0].max(c[0]), r[1].max(c[1]));
                let (x1, y1) = ((r[0] + r[2]).min(c[0] + c[2]), (r[1] + r[3]).min(c[1] + c[3]));
                if x1 <= x0 || y1 <= y0 {
                    return;
                }
                [x0, y0, x1 - x0, y1 - y0]
            }
            None => r,
        };
        self.host.fill(event.batch, r, argb);
    }

    /// Whether a thing of this box shows whole inside the clip.
    fn fits(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        match self.clip {
            Some(c) => (x as f32) >= c[0] && (y as f32) >= c[1] && (x + w) as f32 <= c[0] + c[2] && (y + h) as f32 <= c[1] + c[3],
            None => true,
        }
    }

    fn text(&self, event: &mut ScreenRenderPostEvent<'_>, s: &str, x: i32, y: i32, rgb: u32, shadow: bool) {
        if self.fits(x, y, self.host.text_width(s) as i32, 8) {
            self.host.text(event.batch, s, [x as f32, y as f32], rgb, shadow);
        }
    }

    fn item(&self, event: &mut ScreenRenderPostEvent<'_>, id: &str, x: i32, y: i32) {
        if self.fits(x, y, 16, 16) {
            self.host.item(event.batch, id, [x as f32, y as f32], 16.0);
        }
    }
}

fn rect(r: Rect, left: i32, top: i32) -> [f32; 4] {
    [(left + r.x) as f32, (top + r.y) as f32, r.w as f32, r.h as f32]
}

fn button(
    host: &dyn Host,
    event: &mut ScreenRenderPostEvent<'_>,
    at: Rect,
    corner: (i32, i32),
    on: bool,
    green: bool,
    icon: Gui,
    textured: bool,
    label: &str,
) -> bool {
    let (x, y) = (corner.0 + at.x, corner.1 + at.y);
    let hovered = on && at.contains(corner.0, corner.1, event.screen.mouse);
    if textured {
        let bg = tex::button_background(on, hovered, false, green);
        for b in tex::icon_button(x, y, false, bg, icon) {
            blit(host, event.batch, &b);
        }
    } else {
        host.fill(event.batch, [x as f32, y as f32, at.w as f32, at.h as f32], if hovered { 0xFF_E6DABF } else if on { 0xFF_B3A488 } else { 0xFF_9C9686 });
        host.text(event.batch, label, [x as f32 + (at.w as f32 - host.text_width(label)) / 2.0, y as f32 + 5.0], 0x30_2820, false);
    }
    hovered
}

fn draw(host: &dyn Host, event: &mut ScreenRenderPostEvent<'_>, open: &mut Open) {
    let [w, h] = open.size;
    host.fill(event.batch, [0.0, 0.0, w as f32, h as f32], DIM);
    let (left, top) = open.corner();
    let pen = Pen { host, clip: None };
    let textured = pen.blits(event, &[tex::SCHEDULE.render(left, top)]);
    if !textured {
        host.fill(event.batch, [(left - 2) as f32, (top - 2) as f32, (WIDTH + 4) as f32, (HEIGHT + 4) as f32], FRAME);
        host.fill(event.batch, [left as f32, top as f32, WIDTH as f32, HEIGHT as f32], PANEL);
    }
    let title = "Train Schedule";
    host.text(event.batch, title, [(left + (WIDTH - 8) / 2) as f32 - host.text_width(title) / 2.0, (top + 4) as f32], INK, false);

    let mut tip: Option<Vec<String>> = None;
    let measure = |s: &str| host.text_width(s);
    let rel = open.rel(event.screen.mouse);
    if open.screen.editor.is_none() {
        draw_list(host, event, open, (left, top), textured);
        if let Some(hit) = open.screen.hover(rel, &measure) {
            let lines = rules::tooltip(&open.screen.schedule, &hit);
            if !lines.is_empty() {
                tip = Some(lines);
            }
        }
        let s = &open.screen.schedule;
        let corner = (left, top);
        button(host, event, rules::CONFIRM, corner, true, false, tex::I_CONFIRM, textured, "OK");
        if button(host, event, rules::CYCLIC, corner, true, s.cyclic, tex::I_REFRESH, textured, "Loop") {
            tip = Some(vec![
                "Loop".to_owned(),
                if s.cyclic { "Enabled" } else { "Disabled" }.to_owned(),
                "The schedule starts over once it is done.".to_owned(),
                "Turn it off to stop after the last stop.".to_owned(),
            ]);
        }
        if button(host, event, rules::RESET, corner, s.saved_progress > 0, false, tex::I_PRIORITY_VERY_HIGH, textured, "|<") {
            tip = Some(vec!["Reset progress".to_owned()]);
        }
        if button(host, event, rules::SKIP, corner, s.entries.len() > 1, false, tex::I_PRIORITY_LOW, textured, ">>") {
            tip = Some(vec!["Skip to the next stop".to_owned()]);
        }
        if rules::CONFIRM.contains(left, top, event.screen.mouse) {
            tip = Some(vec!["Confirm".to_owned()]);
        }
    } else {
        draw_list(host, event, open, (left, top), textured);
        draw_editor(host, event, open, (left, top), textured, &mut tip);
    }
    if let Some(lines) = tip {
        let lines: Vec<Text> = lines.into_iter().map(Text::literal).collect();
        host.gui_tooltip(event.batch, &lines, event.screen.mouse);
    }
}

fn draw_list(host: &dyn Host, event: &mut ScreenRenderPostEvent<'_>, open: &Open, corner: (i32, i32), textured: bool) {
    let (left, top) = corner;
    let schedule = &open.screen.schedule;
    let measure = |s: &str| host.text_width(s);
    let clip = rect(rules::LIST_CLIP, left, top);
    let pen = Pen { host, clip: Some(clip) };
    let scroll = open.screen.scroll.value;
    let (tops, end) = rules::card_tops(schedule);
    let at = |y: i32| top + y - scroll as i32;
    if textured {
        pen.blits(event, &[tex::SCHEDULE_STRIP_DARK.stretched(left + 33, top + 16, 3, 173)]);
        let first = if schedule.entries.is_empty() { at(0) } else { top + 16 - scroll as i32 };
        pen.blits(event, &[tex::SCHEDULE_STRIP_LIGHT.stretched(left + 33, first, 3, 10)]);
    }
    for (i, entry) in schedule.entries.iter().enumerate() {
        let y = at(tops[i]);
        let height = rules::card_height(entry);
        let cx = left + 25;
        let supports = entry.instruction.supports_conditions();
        if textured {
            pen.blits(event, &tex::schedule_card(cx, y, CARD_WIDTH, height, CARD_HEADER, supports));
            pen.one(event, tex::SCHEDULE_CARD_REMOVE, cx + CARD_WIDTH - 14, y + 2);
            pen.one(event, tex::SCHEDULE_CARD_DUPLICATE, cx + CARD_WIDTH - 14, y + height - 14);
            if i > 0 {
                pen.one(event, tex::SCHEDULE_CARD_MOVE_UP, cx + CARD_WIDTH, y + CARD_HEADER - 14);
            }
            if i + 1 < schedule.entries.len() {
                pen.one(event, tex::SCHEDULE_CARD_MOVE_DOWN, cx + CARD_WIDTH, y + CARD_HEADER);
            }
            pen.blits(event, &[tex::SCHEDULE_STRIP_LIGHT.stretched(cx + 8, y, 3, height + 10)]);
            pen.one(event, if supports { tex::SCHEDULE_STRIP_TRAVEL } else { tex::SCHEDULE_STRIP_ACTION }, cx + 4, y + 6);
            if supports {
                pen.one(event, tex::SCHEDULE_STRIP_WAIT, cx + 4, y + 28);
            }
        } else {
            pen.fill(event, [cx as f32, y as f32, CARD_WIDTH as f32, height as f32], CARD);
            pen.fill(event, [cx as f32, y as f32, CARD_WIDTH as f32, CARD_HEADER as f32], CARD_HEAD);
            pen.text(event, "x", cx + CARD_WIDTH - 10, y + 4, 0xFF_FFFFFF, false);
            if i > 0 {
                pen.text(event, "^", cx + CARD_WIDTH + 2, y + 8, 0xFF_FFFFFF, false);
            }
            if i + 1 < schedule.entries.len() {
                pen.text(event, "v", cx + CARD_WIDTH + 2, y + CARD_HEADER, 0xFF_FFFFFF, false);
            }
        }
        let summary = rules::instruction_summary(&entry.instruction);
        let size = rules::field_size(100, &summary, &measure).min(150);
        field(&pen, event, textured, cx + 26, y + 5, size, false, &summary);
        if i + 1 < schedule.entries.len() && textured {
            pen.one(event, tex::SCHEDULE_STRIP_DOTTED, left + 29, y + height - 3);
        }
        if !supports {
            continue;
        }
        // The conditions, clipped to their own band.
        let band = [(left + 43) as f32, clip[1], 161.0, clip[3]];
        let cpen = Pen { host, clip: Some(intersect(band, clip)) };
        let hs = open.screen.hscroll.get(i).map_or(0.0, |c| c.value);
        let offset = rules::condition_scroll(entry, hs, &measure) as i32;
        let mut x = 26;
        for column in &entry.conditions {
            let width = rules::column_width(column, &measure);
            for (row, c) in column.iter().enumerate() {
                let s = rules::condition_summary(c);
                let size = rules::field_size(width, &s, &measure).min(150);
                field(&cpen, event, textured, cx + x - offset, y + 29 + row as i32 * 18, size, row != 0, &s);
            }
            if textured {
                cpen.one(event, tex::SCHEDULE_CONDITION_APPEND, cx + x - offset + (width - 10) / 2, y + 29 + column.len() as i32 * 18);
            } else {
                cpen.text(event, "+", cx + x - offset + width / 2 - 2, y + 29 + column.len() as i32 * 18, 0xFF_FFFFFF, false);
            }
            x += width + 10;
        }
        if textured {
            cpen.one(event, tex::SCHEDULE_CONDITION_NEW, cx + x - offset - 3, y + 29);
        } else {
            cpen.text(event, "or", cx + x - offset, y + 33, 0xFF_FFFFFF, false);
        }
        if textured && rules::scrollable(entry, &measure) {
            let centre = (height - 8 + CARD_HEADER) / 2;
            let target = open.screen.hscroll.get(i).map_or(0.0, |c| c.target);
            if target != 0.0 {
                pen.one(event, tex::SCHEDULE_SCROLL_LEFT, left + 40, y + centre);
            }
            if target != entry.conditions.len() as f32 - 1.0 {
                pen.one(event, tex::SCHEDULE_SCROLL_RIGHT, left + 203, y + centre);
            }
        }
        if schedule.saved_progress == i as i32 && textured {
            let actual = (y + 4).clamp(top + 18, top + 170);
            pen.one(event, if actual == y + 4 { tex::SCHEDULE_POINTER } else { tex::SCHEDULE_POINTER_OFFSCREEN }, left, actual);
        }
    }
    let end_y = at(end + if schedule.entries.is_empty() { 0 } else { 9 });
    if textured {
        pen.one(event, tex::SCHEDULE_STRIP_END, left + 29, end_y);
        pen.one(event, tex::SCHEDULE_CARD_NEW, left + 43, end_y);
    } else {
        pen.fill(event, [(left + 43) as f32, end_y as f32, 16.0, 16.0], CARD);
        pen.text(event, "+", left + 49, end_y + 4, 0xFF_FFFFFF, false);
    }
    // The soft edges the list fades under (`fillGradient`), as a few bands.
    for k in 0..5 {
        let a = ((5 - k) as u32 * 0x10) << 24;
        host.fill(event.batch, [(left + 16) as f32, (top + 16 + k * 2) as f32, 220.0, 2.0], a);
        host.fill(event.batch, [(left + 16) as f32, (top + 187 - k * 2) as f32, 220.0, 2.0], a);
    }
}

fn intersect(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let (x0, y0) = (a[0].max(b[0]), a[1].max(b[1]));
    let (x1, y1) = ((a[0] + a[2]).min(b[0] + b[2]), (a[1] + a[3]).min(b[1] + b[3]));
    [x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0)]
}

/// `renderInput`: a strip with the item and the text.
#[allow(clippy::too_many_arguments)]
fn field(pen: &Pen<'_>, event: &mut ScreenRenderPostEvent<'_>, textured: bool, x: i32, y: i32, size: i32, clean: bool, s: &rules::Summary) {
    if textured {
        pen.blits(event, &tex::condition_field(x, y, size, clean, s.item.is_some()));
    } else {
        pen.fill(event, [x as f32, y as f32, size as f32, 16.0], FIELD);
    }
    if let Some(id) = &s.item {
        pen.item(event, id, x + 4, y);
    }
    let shown = trim(pen.host, &s.text, 120.0);
    pen.text(event, &shown, x + if s.item.is_some() { 28 } else { 8 }, y + 4, WHITE, false);
}

/// `font.substrByWidth`.
fn trim(host: &dyn Host, text: &str, width: f32) -> String {
    if host.text_width(text) <= width {
        return text.to_owned();
    }
    let mut out = String::new();
    for c in text.chars() {
        let mut next = out.clone();
        next.push(c);
        if host.text_width(&next) > width {
            break;
        }
        out = next;
    }
    out
}

fn draw_editor(
    host: &dyn Host,
    event: &mut ScreenRenderPostEvent<'_>,
    open: &mut Open,
    corner: (i32, i32),
    textured: bool,
    tip: &mut Option<Vec<String>>,
) {
    let (left, top) = corner;
    let Some(editor) = &open.screen.editor else { return };
    let pen = Pen { host, clip: None };
    let [w, h] = open.size;
    host.fill(event.batch, [0.0, 0.0, w as f32, h as f32], 0xC0_101010);
    let mouse = event.screen.mouse;
    let rel = open.rel(mouse);
    if textured {
        pen.one(event, tex::SCHEDULE_EDITOR, left - 2, top + 40);
        pen.one(event, tex::PLAYER_INVENTORY, left + 38, top + 122);
    } else {
        host.fill(event.batch, [(left - 2) as f32, (top + 40) as f32, 256.0, 89.0], PANEL);
        host.fill(event.batch, [(left + 38) as f32, (top + 122) as f32, 176.0, 108.0], PANEL);
    }
    host.text(event.batch, "Inventory", [(left + 46) as f32, (top + 128) as f32], INK, false);
    let heading = if matches!(editor.input, Input::Instruction(_)) { "Edit Instruction" } else { "Edit Condition" };
    host.text(event.batch, heading, [(left + (WIDTH - 8) / 2) as f32 - host.text_width(heading) / 2.0, (top + 44) as f32], INK, false);
    // The type selector.
    host.text(event.batch, editor.type_name(), [(left + 59) as f32, (top + 69) as f32], 0xFF_FFFFFF, true);
    if rules::EDITOR_TYPE.contains(left, top, mouse) {
        *tip = Some(vec![
            if matches!(editor.input, Input::Instruction(_)) { "Instruction type" } else { "Condition type" }.to_owned(),
            "Scroll or click to change".to_owned(),
        ]);
    }
    // The slots (ghost items) or the icon of what is edited.
    let slots = rules::slot_count(&editor.input);
    for i in 0..slots {
        let r = rules::slot_rect(i);
        if textured {
            pen.one(event, tex::SCHEDULE_EDITOR_ADDITIONAL_SLOT, left + r.x, top + r.y);
        } else {
            host.fill(event.batch, rect(r, left, top), FIELD);
        }
        if editor.slot_focus == i {
            host.fill(event.batch, [(left + r.x) as f32, (top + r.y) as f32, 18.0, 1.0], 0xFF_FFFFFF);
        }
        if let Some(id) = rules::slot_item(&editor.input, i) {
            host.item(event.batch, &id, [(left + r.x + 1) as f32, (top + r.y + 1) as f32], 16.0);
        }
    }
    if slots == 0 {
        let summary = match &editor.input {
            Input::Instruction(i) => rules::instruction_summary(i),
            Input::Condition(c) => rules::condition_summary(c),
        };
        match summary.item {
            Some(id) => {
                host.item(event.batch, &id, [(left + 54) as f32, (top + 88) as f32], 16.0);
            }
            None if textured => {
                pen.one(event, tex::SCHEDULE_EDITOR_INACTIVE_SLOT, left + 53, top + 87);
            }
            None => {}
        }
    }
    // The fields.
    for (i, f) in editor.fields.iter().enumerate() {
        let x = left + rules::LINE_X + f.x;
        let hovered = rules::field_rect(f).contains(left, top, mouse);
        if textured {
            pen.blits(event, &tex::data_area(x, top + rules::LINE_Y, f.w, i == 0));
        } else {
            host.fill(event.batch, [x as f32, (top + rules::LINE_Y) as f32, f.w as f32, 18.0], if hovered { FIELD_HOVER } else { FIELD });
        }
        match &f.kind {
            rules::FieldKind::Text { .. } => {
                if let Some(t) = &editor.text {
                    text_box(host, event, t, x + 5, top + 92);
                }
            }
            _ => {
                host.text(event.batch, &editor.field_label(i), [(x + 5) as f32, (top + 92) as f32], 0xFF_FFFFFF, true);
                if hovered && !f.title.is_empty() {
                    *tip = Some(vec![f.title.to_owned()]);
                }
            }
        }
    }
    // The inventory grid.
    let picker = open.screen.picker();
    for (i, id) in picker.iter().enumerate() {
        let r = rules::picker_rect(i);
        host.item(event.batch, id, [(left + r.x + 1) as f32, (top + r.y + 1) as f32], 16.0);
        if r.contains(left, top, mouse) {
            host.fill(event.batch, rect(r, left, top), 0x60_FFFFFF);
            *tip = Some(vec![id.clone()]);
        }
    }
    // Confirm and the trash.
    button(host, event, rules::EDITOR_CONFIRM, corner, true, false, tex::I_CONFIRM, textured, "OK");
    if editor.allow_delete && button(host, event, rules::EDITOR_DELETE, corner, true, false, tex::I_TRASH, textured, "Del") {
        *tip = Some(vec!["Remove".to_owned()]);
    }
    let _ = rel;
}

/// An `EditBox` line.
fn text_box(host: &dyn Host, event: &mut ScreenRenderPostEvent<'_>, f: &TextField, x: i32, y: i32) {
    let text = f.value();
    if f.is_selected() {
        host.fill(event.batch, [x as f32, (y - 1) as f32, host.text_width(&text) + 1.0, 10.0], 0xA0_4C7FFF);
    }
    host.text(event.batch, &text, [x as f32, y as f32], 0xFF_FFFF, false);
    if f.focused {
        let before: String = text.chars().take(f.cursor()).collect();
        host.fill(event.batch, [x as f32 + host.text_width(&before), (y - 1) as f32, 1.0, 10.0], 0xFF_FFFFFF);
    }
}
