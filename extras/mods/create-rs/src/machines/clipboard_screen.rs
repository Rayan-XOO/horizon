//! The Clipboard's screen (`ClipboardScreen`, `ClipboardEditPacket`): the server opens it with the pages on
//! `create:clipboard_open` when the clipboard is used (in the hand or placed), the client edits them in the window the rules lay
//! out (`rules::clipboard_screen`, drawn on `clipboard.png`) and says the result on `create:clipboard_edit` when the screen
//! closes (and, for a placed clipboard, whenever the pages changed). The `/clipboard` commands keep working.
//!
//! Known differences from Create, for the README (more in the rules' header):
//! - The page buttons are flat arrows (vanilla's `PageButton` sprites are not in the GUI atlas for a mod).
//! - The page number is drawn in a plain grey, not Create's 25 % white.
//! - A held clipboard's edit reaches the stack at its next inventory tick, as the commands' did.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use create_kinetics::rules::clipboard::Content;
use create_kinetics::rules::clipboard_screen::{self as rules, at, colour, Editor, Ticked};
use create_kinetics::rules::gui_textures as tex;
use create_kinetics::rules::gui_textures_logistics as gui;
use create_kinetics::rules::ui_sounds::UiSound;
use crate::compat::{Hooks, Host, NetFromClientEvent, NetFromServerEvent, PlayerTickEvent};

use super::clipboard as store;
use super::screen_kit::{self as kit, Ctx, ModScreen, CONTROL, SHIFT};
use super::soundscape::ui_sound;

pub use create_kinetics::rules::clipboard_screen::Target;

const OPEN: &str = "create:clipboard_open";
const EDIT: &str = "create:clipboard_edit";
/// `canInteractWithBlock(pos, 10)`.
const REACH: f64 = 10.0;

struct Screens;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Screens)
}

/// Sends the screen to the player; false when it could not be sent.
pub fn open(host: &mut dyn Host, uuid: u128, target: Target, content: &Content) -> bool {
    host.net_send_to_player(uuid, OPEN, rules::encode(target, content).as_bytes()).is_ok()
}

static INBOX: Mutex<Option<HashMap<u128, Vec<(Target, Content)>>>> = Mutex::new(None);

impl Hooks for Screens {
    /// The client: the screen to open.
    fn net_from_server(&self, host: &mut dyn Host, event: &mut NetFromServerEvent<'_>) {
        if event.channel != OPEN || !host.window() {
            return;
        }
        let Some((target, content)) = std::str::from_utf8(event.data).ok().and_then(rules::decode) else { return };
        kit::open(host, Box::new(ClipboardScreen::new(target, &content)));
    }

    /// The server: what the screen says, kept for the player's own tick.
    fn net_from_client(&self, _: &mut dyn Host, event: &mut NetFromClientEvent<'_>) {
        if event.channel != EDIT {
            return;
        }
        let Some(message) = std::str::from_utf8(event.data).ok().and_then(rules::decode) else { return };
        let mut inbox = INBOX.lock().unwrap_or_else(PoisonError::into_inner);
        let queue = inbox.get_or_insert_with(HashMap::new).entry(event.player).or_default();
        if queue.len() < 8 {
            queue.push(message);
        }
    }

    /// `ClipboardEditPacket.applySettings`: into the held clipboard or the placed one the player can reach.
    fn player_tick(&self, host: &mut dyn Host, _: &mut PlayerTickEvent) {
        let Some(player) = host.acting_player() else { return };
        let messages = {
            let mut inbox = INBOX.lock().unwrap_or_else(PoisonError::into_inner);
            match inbox.as_mut() {
                Some(map) => map.remove(&player.uuid).unwrap_or_default(),
                None => return,
            }
        };
        for (target, sent) in messages {
            match target {
                Target::Held => {
                    let Some(stack) = host.held_stack(player.uuid).filter(store::is_clipboard_item) else { continue };
                    if let Some(content) = rules::accept(&store::content_of_stack(&stack), sent) {
                        store::store_held(player.uuid, &content);
                    }
                }
                Target::Block(pos) => {
                    let centre = [pos[0] as f64 + 0.5, pos[1] as f64 + 0.5, pos[2] as f64 + 0.5];
                    let d: f64 = (0..3).map(|i| (player.position[i] - centre[i]).powi(2)).sum::<f64>().sqrt();
                    if d > REACH + 4.0 {
                        continue;
                    }
                    let Some(existing) = store::content_of_block(&*host, pos) else { continue };
                    if let Some(content) = rules::accept(&existing, sent) {
                        store::store_block(host, pos, &content);
                    }
                }
            }
        }
    }
}

// --- the client's screen ------------------------------------------------------------------------------------------------

struct ClipboardScreen {
    target: Target,
    editor: Editor,
    frame: u32,
    closed: bool,
    close: bool,
}

impl ClipboardScreen {
    fn new(target: Target, content: &Content) -> ClipboardScreen {
        ClipboardScreen { target, editor: Editor::new(content), frame: 0, closed: false, close: false }
    }

    fn send(&mut self) {
        kit::send(EDIT, rules::encode(self.target, &self.editor.finish()));
        self.editor.dirty = false;
    }
}

/// An `IconButton`'s background and icon: false when the sheets are missing.
fn icon_button(c: &mut Ctx<'_>, x: i32, y: i32, icon: tex::Gui) -> bool {
    let hovered = c.inside(x, y, 18, 18);
    let background = tex::button_background(true, hovered, false, false);
    c.blit_all(&tex::icon_button(x, y, false, background, icon))
}

fn flat_button(c: &mut Ctx<'_>, x: i32, y: i32, w: i32, h: i32, label: &str) {
    let hovered = c.inside(x, y, w, h);
    c.fill(x - 1, y - 1, w + 2, h + 2, 0xFF_8C7A5E);
    c.fill(x, y, w, h, if hovered { 0xFF_E6DABF } else { 0xFF_B3A488 });
    let lw = c.text_width(label) as i32;
    c.text(label, x + (w - lw) / 2, y + (h - 8) / 2, 0x30_2820, false);
}

impl ModScreen for ClipboardScreen {
    fn render(&mut self, c: &mut Ctx<'_>) {
        self.frame += 1;
        let [w, h] = c.size;
        c.fill(0, 0, w, h, 0x60_101010);
        let (x, y) = rules::corner(w, h);
        if !c.blit(&gui::CLIPBOARD.render(x, y)) {
            c.fill(x + 30, y + 20, 196, 224, 0xFF_6B4F2A);
            c.fill(x + 36, y + 40, 184, 196, 0xFF_E8DCC0);
        }
        let pages = self.editor.pages.len();
        let indicator = format!("{} / {}", self.editor.page + 1, pages);
        c.text(&indicator, x + at::PAGE_INDICATOR.0, y + at::PAGE_INDICATOR.1, 0xA8A8A8, false);

        let measure = |s: &str| c.host.text_width(s);
        let editing = self.editor.editing;
        let mut yy = y;
        let entries = self.editor.entries().to_vec();
        let mut cursor_at: Option<(i32, i32, bool)> = None;
        for (i, entry) in entries.iter().enumerate() {
            let icon_offset = if entry.icon.is_some() { 16 } else { 0 };
            let address = rules::is_address(&entry.text);
            let shown = if address { rules::address_text(&entry.text) } else { entry.text.as_str() };
            if address {
                let plate = if entry.checked { gui::CLIPBOARD_ADDRESS_INACTIVE } else { gui::CLIPBOARD_ADDRESS };
                c.gui(&plate, x + at::ADDRESS.0, yy + at::ADDRESS.1);
            } else {
                c.text("\u{25A1}", x + at::CHECKBOX.0, yy + at::CHECKBOX.1, colour::BOX, false);
                if entry.checked {
                    c.text("\u{2714}", x + at::CHECKBOX.0, yy + at::CHECKBOX.1 - 1, colour::TICKED, false);
                }
            }
            let width = if icon_offset > 0 { rules::TEXT_WIDTH_ICON } else { rules::TEXT_WIDTH };
            let lines = rules::split_lines(shown, width, &measure);
            if lines.is_empty() {
                if editing == Some(i) && !address {
                    cursor_at = Some((x + at::TEXT_X + icon_offset, yy + at::TEXT_Y, true));
                }
                yy += rules::MIN_ENTRY;
                continue;
            }
            if let Some((icon, _)) = &entry.icon {
                c.item(icon, x + at::ICON_X, yy + at::TEXT_Y);
            }
            let chars: Vec<char> = shown.chars().collect();
            let colour = if entry.checked {
                if address { colour::BOX_TICKED } else { colour::TICKED }
            } else {
                colour::TEXT
            };
            // An address is drawn without its `#`: the cursor's index shifts by what was taken off.
            let shift = entry.text.chars().count() - chars.len();
            for (n, (s, e)) in lines.iter().enumerate() {
                let line: String = chars[*s..*e].iter().collect();
                c.text(&line, x + at::TEXT_X + icon_offset, yy + at::TEXT_Y, colour, false);
                if editing == Some(i) && n == rules::line_of(&lines, self.editor.cursor.saturating_sub(shift)) {
                    let col = self.editor.cursor.saturating_sub(shift).clamp(*s, *e);
                    let before: String = chars[*s..col].iter().collect();
                    let at_end = col == chars.len();
                    cursor_at = Some((x + at::TEXT_X + icon_offset + c.text_width(&before) as i32, yy + at::TEXT_Y, at_end));
                }
                yy += rules::LINE;
            }
            yy += 3;
        }
        if let Some((cx, cy, at_end)) = cursor_at
            && self.frame / 6 % 2 == 0
        {
            if at_end {
                c.text("_", cx, cy, 0, false);
            } else {
                c.fill(cx, cy - 1, 1, 10, 0xFF_000000);
            }
        }

        // The buttons.
        let clear = (x + at::CLEAR_BUTTON.0, y + at::CLEAR_BUTTON.1);
        if !icon_button(c, clear.0, clear.1, gui::I_CLEAR_CHECKED) {
            flat_button(c, clear.0, clear.1, 18, 18, "x");
        }
        let close = (x + at::CLOSE_BUTTON.0, y + at::CLOSE_BUTTON.1);
        if !icon_button(c, close.0, close.1, tex::I_PRIORITY_VERY_LOW) {
            flat_button(c, close.0, close.1, 18, 18, "-");
        }
        if self.editor.can_go_forward() {
            flat_button(c, x + at::FORWARD.0, y + at::FORWARD.1, at::PAGE_BUTTON.0, at::PAGE_BUTTON.1, ">");
        }
        if self.editor.can_go_back() {
            flat_button(c, x + at::BACKWARD.0, y + at::BACKWARD.1, at::PAGE_BUTTON.0, at::PAGE_BUTTON.1, "<");
        }
        if c.inside(clear.0, clear.1, 18, 18) {
            c.tooltip(vec!["Remove checked entries".to_owned()]);
        } else if c.inside(close.0, close.1, 18, 18) {
            c.tooltip(vec!["Close".to_owned()]);
        }
    }

    fn click(&mut self, host: &dyn Host, size: [i32; 2], mouse: [f32; 2], button: i32, _modifiers: u32) {
        if button != 0 {
            return;
        }
        let measure = |s: &str| host.text_width(s);
        let (x, y) = rules::corner(size[0], size[1]);
        let (mx, my) = (mouse[0] as i32, mouse[1] as i32);
        let on = |p: (i32, i32), w: i32, h: i32| mx >= x + p.0 && mx < x + p.0 + w && my >= y + p.1 && my < y + p.1 + h;
        if on(at::CLOSE_BUTTON, 18, 18) {
            self.close = true;
            return;
        }
        if on(at::CLEAR_BUTTON, 18, 18) {
            self.editor.clear_checked();
            return;
        }
        if self.editor.can_go_forward() && on(at::FORWARD, at::PAGE_BUTTON.0, at::PAGE_BUTTON.1) {
            self.editor.change_page(true);
            return;
        }
        if self.editor.can_go_back() && on(at::BACKWARD, at::PAGE_BUTTON.0, at::PAGE_BUTTON.1) {
            self.editor.change_page(false);
            return;
        }
        if let Some((entry, check)) = self.editor.hovered(mx - x, my - y, &measure) {
            match self.editor.click(entry, check, &measure) {
                Some(Ticked::Checked) => {
                    let dice = (crate::util::random() % 1_000_000) as f32 / 1_000_000.0;
                    ui_sound(UiSound { event: "create:clipboard_check", volume: 1.0, pitch: 0.95 + dice * 0.05 });
                }
                Some(Ticked::Cleared) => {
                    let dice = (crate::util::random() % 1_000_000) as f32 / 1_000_000.0;
                    ui_sound(UiSound { event: "create:clipboard_erase", volume: 1.0, pitch: 0.90 + dice * 0.2 });
                }
                None => {}
            }
        }
        let Some(editing) = self.editor.editing else { return };
        // Outside the board's paper the typing stops.
        if mx < x + 58 - 8 || mx > x + 220 || my < y + 38 || my > y + 238 {
            self.editor.editing = None;
            return;
        }
        let icon = if self.editor.entries().get(editing).is_some_and(|e| e.icon.is_some()) { 16 } else { 0 };
        let text_y = self.editor.offset_of(editing, &measure);
        self.editor.click_in_text((mx - (x + at::TEXT_X + icon)) as f32, my - (y + at::TEXT_Y + text_y), &measure);
    }

    fn scroll(&mut self, _: &dyn Host, _size: [i32; 2], _mouse: [f32; 2], dy: f64, _modifiers: u32) {
        // `mouseScrolled`: any turn changes the page, down for the next.
        self.editor.change_page(dy < 0.0);
    }

    fn char_typed(&mut self, host: &dyn Host, c: char) {
        let measure = |s: &str| host.text_width(s);
        self.editor.type_char(c, &measure);
    }

    fn key(&mut self, host: &dyn Host, key: &str, modifiers: u32) -> bool {
        let measure = |s: &str| host.text_width(s);
        let ctrl = modifiers & CONTROL != 0;
        let _ = SHIFT;
        match key {
            // Page up and down turn the page (`keyPressed` 266 and 267).
            "key.keyboard.page.up" | "key.keyboard.page_up" => {
                self.editor.change_page(false);
                return true;
            }
            "key.keyboard.page.down" | "key.keyboard.page_down" => {
                self.editor.change_page(true);
                return true;
            }
            _ => {}
        }
        if self.editor.editing.is_none() || key == "key.keyboard.escape" {
            return false;
        }
        match key {
            k if k.ends_with("enter") || k.ends_with("keypad.enter") => self.editor.enter(ctrl, &measure),
            "key.keyboard.backspace" => self.editor.backspace(ctrl),
            "key.keyboard.delete" => self.editor.delete(ctrl),
            "key.keyboard.left" => self.editor.left(ctrl),
            "key.keyboard.right" => self.editor.right(ctrl),
            "key.keyboard.up" => self.editor.change_line(-1, &measure),
            "key.keyboard.down" => self.editor.change_line(1, &measure),
            "key.keyboard.home" => self.editor.home(&measure),
            "key.keyboard.end" => self.editor.end(&measure),
            _ => {}
        }
        true
    }

    fn tick(&mut self, host: &dyn Host) {
        // A placed clipboard that went (or was far away) closes the screen; its edits are sent as they happen.
        if let Target::Block(pos) = self.target {
            if host.block(pos) != "create:clipboard" {
                self.close = true;
            } else if self.editor.dirty {
                self.send();
            }
        }
    }

    fn closing(&mut self) {
        if !self.closed {
            self.closed = true;
            self.send();
        }
    }

    fn wants_close(&self) -> bool {
        self.close
    }
}
