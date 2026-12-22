//! The Display Link's screen (`DisplayLinkScreen`, `DisplayLinkConfigurationPacket`) on a mod screen. An empty-handed right click on a
//! link opens it (`display_link.rs` asks `open`): the server sends what the link reads and writes and what it has set
//! (`create:display_link_open`), the screen lets the player pick the source type, the target line and the source's own settings (all
//! of that is `create_kinetics::rules::display_link_screen`), and sends the edit back when it closes (`create:display_link_edit`). The
//! Wrench and name tag stand-ins in `display_link.rs` keep working.
//!
//! Drawn with Create's `display_link.png` (the window and the strips behind each setting); flat rectangles where the sheet is missing.
//! Not drawn: the link's own model in the window's corner, and the Ponder pages the two icons open in Create.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, PoisonError};

use create_kinetics::rules::display_link_screen::{
    DisplayLinkScreen, Edit, Setting, View, CONFIRM, HEIGHT, SOURCE_SELECT, TARGET_SELECT, WIDTH,
};
use create_kinetics::rules::display_link::Source;
use create_kinetics::rules::gui_textures as tex;
use create_kinetics::Pos;
use crate::compat::{
    ClientTickPostEvent, Flow, Hooks, Host, NetFromClientEvent, NetFromServerEvent, PlayerTickEvent, ScreenCharTypedPreEvent,
    ScreenClosingEvent, ScreenKeyPressedPreEvent, ScreenMouseButtonPressedPreEvent, ScreenMouseScrolledPreEvent, ScreenRenderPostEvent, Text,
};

use super::display_link;
use super::gui_draw::{blit, blit_all};
use super::train_net as net;

const MOD: &str = "create";
pub const OPEN_CHANNEL: &str = "create:display_link_open";
pub const EDIT_CHANNEL: &str = "create:display_link_edit";

struct Screens;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Screens)
}

// --- the server's half ----------------------------------------------------------------------------------------------------

static INBOX: LazyLock<Mutex<HashMap<u128, String>>> = LazyLock::new(Mutex::default);

/// Opens the screen for the link at `pos`; false when there is nothing to show (no target yet) or it could not be sent.
pub fn open(host: &mut dyn Host, uuid: u128, pos: Pos) -> bool {
    let Some(view) = display_link::screen_view(host, pos) else { return false };
    host.net_send_to_player(uuid, OPEN_CHANNEL, view.encode().as_bytes()).is_ok()
}

// --- the client's half ----------------------------------------------------------------------------------------------------

struct Open {
    screen: DisplayLinkScreen,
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

fn send(edit: &Edit) {
    OUTBOX.lock().unwrap_or_else(PoisonError::into_inner).push(edit.encode());
}

impl Hooks for Screens {
    fn net_from_server(&self, host: &mut dyn Host, event: &mut NetFromServerEvent<'_>) {
        if event.channel != OPEN_CHANNEL {
            return;
        }
        let Some(view) = std::str::from_utf8(event.data).ok().and_then(View::decode) else { return };
        if host.mod_screen_open(MOD) {
            *client() = Some(Open { screen: DisplayLinkScreen::new(view), size: [0, 0], close: false });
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
            if let Some(open) = c.take() {
                send(&open.screen.edit());
            }
            return;
        }
        if open.close || open.screen.closed {
            *c = None;
            drop(c);
            host.mod_screen_close(MOD);
        }
    }

    /// `onClose`: the settings go to the server.
    fn screen_closing(&self, _: &dyn Host, event: &mut ScreenClosingEvent<'_>) {
        if event.screen.id != "mod" {
            return;
        }
        if let Some(open) = client().take() {
            send(&open.screen.edit());
        }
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
        if open.size[0] != 0 {
            let rel = open.rel(event.screen.mouse);
            open.screen.click(rel, event.button);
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
        open.screen.scrolled(rel, event.scroll[1] as f32);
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
            return Flow::Continue;
        }
        if open.screen.key(event.key) || open.screen.text.focused { Flow::Cancel } else { Flow::Continue }
    }

    fn net_from_client(&self, _: &mut dyn Host, event: &mut NetFromClientEvent<'_>) {
        if event.channel != EDIT_CHANNEL || event.data.len() > 2_000 {
            return;
        }
        if let Ok(text) = std::str::from_utf8(event.data) {
            net::lock(&INBOX).insert(event.player, text.to_owned());
        }
    }

    fn player_tick(&self, host: &mut dyn Host, _: &mut PlayerTickEvent) {
        let Some(player) = host.acting_player() else { return };
        let Some(text) = net::lock(&INBOX).remove(&player.uuid) else { return };
        if let Some(edit) = Edit::decode(&text) {
            // Create's `BlockEntityConfigurationPacket`: no spectators or adventure mode, and the link's box within reach + 20 of the eyes.
            if !create_kinetics::rules::requester_screen::can_interact(player.game_mode, player.position, edit.pos) {
                return;
            }
            display_link::screen_apply(host, edit.pos, &edit);
        }
    }
}

// --- drawing ---------------------------------------------------------------------------------------------------------------

const DIM: u32 = 0x60_101010;
const PANEL: u32 = 0xFF_3B3B3B;
const FIELD: u32 = 0xFF_34312D;

fn draw(host: &dyn Host, event: &mut ScreenRenderPostEvent<'_>, open: &mut Open) {
    let [w, h] = open.size;
    host.fill(event.batch, [0.0, 0.0, w as f32, h as f32], DIM);
    let (left, top) = open.corner();
    let s = &open.screen;
    let textured = blit(host, event.batch, &tex::DATA_GATHERER.render(left, top));
    if !textured {
        host.fill(event.batch, [left as f32, top as f32, WIDTH as f32, HEIGHT as f32], PANEL);
    }
    let title = "Display Link";
    host.text(event.batch, title, [(left + WIDTH / 2) as f32 - host.text_width(title) / 2.0, (top + 4) as f32], 0x59_2424, false);
    let mouse = event.screen.mouse;
    let mut tip: Option<Vec<String>> = None;

    // The source: its block, the type (a select when there are several) and the settings under it.
    let item = |id: &str| if id == "minecraft:air" || id.is_empty() { "minecraft:barrier".to_owned() } else { id.to_owned() };
    host.item(event.batch, &item(&s.view.source_block), [(left + 37) as f32, (top + 26) as f32], 16.0);
    host.item(event.batch, &item(&s.view.target_block), [(left + 37) as f32, (top + 105) as f32], 16.0);
    if s.view.sources.is_empty() {
        host.text(event.batch, "No information provider", [(left + 65) as f32, (top + 30) as f32], 0xD3_D3D3, true);
    } else {
        host.text(event.batch, &s.source_label(), [(left + 65) as f32, (top + 30) as f32], 0xFF_FFFF, true);
    }
    if s.view.target.is_none() {
        host.text(event.batch, "No display target", [(left + 65) as f32, (top + 109) as f32], 0xD3_D3D3, true);
    } else {
        host.text(event.batch, &s.line_label(), [(left + 65) as f32, (top + 109) as f32], 0xFF_FFFF, true);
    }
    if SOURCE_SELECT.contains(left, top, mouse) && s.view.sources.len() > 1 {
        tip = Some(vec!["Information type".to_owned(), "Scroll or click to change".to_owned()]);
    } else if TARGET_SELECT.contains(left, top, mouse) && s.view.rows > 1 {
        tip = Some(vec!["Display on".to_owned(), "Scroll or click to change".to_owned()]);
    }
    for (row, kind, width) in s.settings() {
        let r = DisplayLinkScreen::setting_rect(row, width, 0);
        let (x, y) = (left + r.x, top + r.y);
        if textured {
            blit_all(host, event.batch, &tex::data_area(x, y, width, false));
        } else {
            host.fill(event.batch, [x as f32, y as f32, width as f32, 18.0], FIELD);
        }
        match kind {
            Setting::Text => {
                let text = s.text.value();
                if s.text.is_selected() {
                    host.fill(event.batch, [(x + 5) as f32, (y + 4) as f32, host.text_width(&text) + 1.0, 10.0], 0xA0_4C7FFF);
                }
                host.text(event.batch, &text, [(x + 5) as f32, (y + 5) as f32], 0xFF_FFFF, false);
                if s.text.focused {
                    let before: String = text.chars().take(s.text.cursor()).collect();
                    host.fill(event.batch, [(x + 5) as f32 + host.text_width(&before), (y + 4) as f32, 1.0, 10.0], 0xFF_FFFFFF);
                }
                if r.contains(left, top, mouse) && !s.text.focused {
                    let what = if s.source() == Some(Source::StationSummary) { "Station filter" } else { "Label" };
                    tip = Some(vec![what.to_owned(), "Click to edit".to_owned()]);
                }
            }
            Setting::Option => {
                host.text(event.batch, &s.option_label(), [(x + 5) as f32, (y + 5) as f32], 0xFF_FFFF, true);
                if r.contains(left, top, mouse) {
                    tip = Some(vec!["Display mode".to_owned(), "Scroll or click to change".to_owned()]);
                }
            }
        }
    }
    // Icons: what is read and written.
    let over = |x: i32, y: i32| mouse[0] >= (left + x) as f32 && mouse[0] < (left + x + 16) as f32 && mouse[1] >= (top + y) as f32 && mouse[1] < (top + y + 16) as f32;
    if over(37, 26) {
        tip = Some(vec!["Reading from".to_owned(), s.view.source_title.clone()]);
    } else if over(37, 105) {
        tip = Some(vec!["Writing to".to_owned(), s.view.target_title.clone()]);
    }
    // Confirm.
    let hovered = CONFIRM.contains(left, top, mouse);
    let (x, y) = (left + CONFIRM.x, top + CONFIRM.y);
    if textured {
        let bg = tex::button_background(true, hovered, false, false);
        blit_all(host, event.batch, &tex::icon_button(x, y, false, bg, tex::I_CONFIRM));
    } else {
        host.fill(event.batch, [x as f32, y as f32, 18.0, 18.0], if hovered { 0xFF_E6DABF } else { 0xFF_B3A488 });
        host.text(event.batch, "OK", [(x + 4) as f32, (y + 5) as f32], 0x30_2820, false);
    }
    if hovered {
        tip = Some(vec!["Confirm".to_owned()]);
    }
    if let Some(lines) = tip {
        let lines: Vec<Text> = lines.into_iter().map(Text::literal).collect();
        host.gui_tooltip(event.batch, &lines, mouse);
    }
}
