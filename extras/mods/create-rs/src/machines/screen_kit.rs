//! A small kit for the mod's own screens (the clipboard, the schematic table and cannon, the stock ticker, the toolbox):
//! one screen at a time lives in a static, and this module's hooks (the same ones `station_screen.rs` uses) hand it the
//! frame, the pointer, the wheel, the keys and the text, queue what it wants to say to the server and close it.
//!
//! A screen is a [`ModScreen`]. A machine opens one from its `net_from_server` with [`open`] (the server told it to by a
//! custom message, as `track_station.rs` does) and speaks with [`send`] (channel and text, sent at the next client tick: the
//! screen hooks have no `&mut Host`). The station's and the value board's screens keep their own statics: they answer only
//! while their own state is open, so they never see a frame while a kit screen is up.

use std::sync::{Mutex, MutexGuard, PoisonError};

use create_kinetics::rules::gui_textures::{Blit, Gui};
use crate::compat::{
    ClientTickPostEvent, Flow, Hooks, Host, HudBatch, NetFromServerEvent, ScreenCharTypedPreEvent, ScreenClosingEvent,
    ScreenKeyPressedPreEvent, ScreenMouseButtonPressedPreEvent, ScreenMouseScrolledPreEvent, ScreenRenderPostEvent, Text,
};

use super::gui_draw::{blit, blit_all};

/// The mod's screens belong to mod `create`.
pub const MOD: &str = "create";

/// GLFW modifier bits.
pub const SHIFT: u32 = 1;
pub const CONTROL: u32 = 2;

struct Kit;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Kit)
}

/// What a screen draws with: the host, the frame's batch, the pointer and the window's size in GUI pixels.
pub struct Ctx<'a> {
    pub host: &'a dyn Host,
    pub batch: &'a mut HudBatch,
    pub mouse: [f32; 2],
    pub size: [i32; 2],
    tip: Option<Vec<String>>,
}

impl Ctx<'_> {
    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, argb: u32) {
        self.host.fill(self.batch, [x as f32, y as f32, w as f32, h as f32], argb);
    }

    /// Text in `0xRRGGBB`.
    pub fn text(&mut self, text: &str, x: i32, y: i32, rgb: u32, shadow: bool) {
        self.host.text(self.batch, text, [x as f32, y as f32], rgb, shadow);
    }

    pub fn text_width(&self, text: &str) -> f32 {
        self.host.text_width(text)
    }

    pub fn item(&mut self, id: &str, x: i32, y: i32) -> bool {
        self.host.item(self.batch, id, [x as f32, y as f32], 16.0)
    }

    pub fn blit(&mut self, b: &Blit) -> bool {
        blit(self.host, self.batch, b)
    }

    pub fn blit_all(&mut self, bs: &[Blit]) -> bool {
        blit_all(self.host, self.batch, bs)
    }

    pub fn gui(&mut self, g: &Gui, x: i32, y: i32) -> bool {
        self.blit(&g.render(x, y))
    }

    /// An `IconButton` (18 x 18) with its icon, or a flat one carrying `label` where the sheets are missing; true when hovered.
    pub fn icon_button(&mut self, x: i32, y: i32, icon: &Gui, active: bool, green: bool, label: &str) -> bool {
        use create_kinetics::rules::gui_textures as tex;
        let hovered = active && self.inside(x, y, 18, 18);
        let background = tex::button_background(active, hovered, false, green);
        if !self.blit_all(&tex::icon_button(x, y, false, background, *icon)) {
            self.fill(x - 1, y - 1, 20, 20, 0xFF_8C7A5E);
            let colour = if !active { 0xFF_9C9686 } else if hovered { 0xFF_E6DABF } else if green { 0xFF_9CD28C } else { 0xFF_B3A488 };
            self.fill(x, y, 18, 18, colour);
            let lw = self.text_width(label) as i32;
            self.text(label, x + (18 - lw) / 2, y + 5, 0x30_2820, false);
        }
        hovered
    }

    /// A tooltip drawn after the frame.
    pub fn tooltip(&mut self, lines: Vec<String>) {
        self.tip = Some(lines);
    }

    pub fn inside(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        let (mx, my) = (self.mouse[0], self.mouse[1]);
        mx >= x as f32 && mx < (x + w) as f32 && my >= y as f32 && my < (y + h) as f32
    }
}

/// One of the mod's screens.
pub trait ModScreen: Send {
    fn render(&mut self, c: &mut Ctx<'_>);
    /// A click at `mouse` (`button` 0 left, 1 right).
    fn click(&mut self, _host: &dyn Host, _size: [i32; 2], _mouse: [f32; 2], _button: i32, _modifiers: u32) {}
    fn scroll(&mut self, _host: &dyn Host, _size: [i32; 2], _mouse: [f32; 2], _dy: f64, _modifiers: u32) {}
    fn char_typed(&mut self, _host: &dyn Host, _c: char) {}
    /// A key by its vanilla name; true when the screen took it (Escape is left to the game unless it is taken).
    fn key(&mut self, _host: &dyn Host, _key: &str, _modifiers: u32) -> bool {
        false
    }
    /// What the server sent while the screen is open.
    fn net(&mut self, _channel: &str, _text: &str) {}
    /// Once a client tick; queue messages with [`send`].
    fn tick(&mut self, _host: &dyn Host) {}
    /// The screen is closing (Escape, the close button, another screen): say the last words.
    fn closing(&mut self) {}
    fn wants_close(&self) -> bool {
        false
    }
}

struct Active {
    screen: Box<dyn ModScreen>,
    size: [i32; 2],
}

static ACTIVE: Mutex<Option<Active>> = Mutex::new(None);
static OUTBOX: Mutex<Vec<(String, Vec<u8>)>> = Mutex::new(Vec::new());

fn active() -> MutexGuard<'static, Option<Active>> {
    ACTIVE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Opens `screen` as the mod's screen; false when the game would not.
pub fn open(host: &mut dyn Host, screen: Box<dyn ModScreen>) -> bool {
    if !host.mod_screen_open(MOD) {
        return false;
    }
    *active() = Some(Active { screen, size: [0, 0] });
    true
}

/// Says something to the server on `channel` at the next client tick.
pub fn send(channel: &str, text: String) {
    OUTBOX.lock().unwrap_or_else(PoisonError::into_inner).push((channel.to_owned(), text.into_bytes()));
}

/// Whether one of the kit's screens is open.
pub fn is_open() -> bool {
    active().is_some()
}

fn shown(host: &dyn Host) -> bool {
    host.mod_screen() == Some(MOD)
}

impl Kit {
    fn tick_screen(host: &mut dyn Host) {
        let mut a = active();
        let Some(open) = a.as_mut() else { return };
        if !shown(&*host) {
            // Another screen took its place without telling us.
            if let Some(mut gone) = a.take() {
                gone.screen.closing();
            }
            return;
        }
        if open.screen.wants_close() {
            if let Some(mut gone) = a.take() {
                gone.screen.closing();
            }
            drop(a);
            host.mod_screen_close(MOD);
            return;
        }
        open.screen.tick(&*host);
    }
}

impl Hooks for Kit {
    fn net_from_server(&self, _: &mut dyn Host, event: &mut NetFromServerEvent<'_>) {
        let Ok(text) = std::str::from_utf8(event.data) else { return };
        if let Some(a) = active().as_mut() {
            a.screen.net(event.channel, text);
        }
    }

    fn client_tick_post(&self, host: &mut dyn Host, _: &mut ClientTickPostEvent) {
        if !host.window() {
            return;
        }
        // The screen first, so what a closing screen says goes out in this tick: a block clicked again right away must
        // not reach the server before the edit of the screen it replaces.
        Self::tick_screen(host);
        let messages = std::mem::take(&mut *OUTBOX.lock().unwrap_or_else(PoisonError::into_inner));
        for (channel, data) in messages {
            let _ = host.net_send_to_server(&channel, &data);
        }
    }

    fn screen_closing(&self, _: &dyn Host, event: &mut ScreenClosingEvent<'_>) {
        if event.screen.id != "mod" {
            return;
        }
        if let Some(mut gone) = active().take() {
            gone.screen.closing();
        }
    }

    fn screen_render_post(&self, host: &dyn Host, event: &mut ScreenRenderPostEvent<'_>) {
        if event.screen.id != "mod" || !shown(host) {
            return;
        }
        let mut a = active();
        let Some(open) = a.as_mut() else { return };
        open.size = [event.batch.width as i32, event.batch.height as i32];
        let mouse = event.screen.mouse;
        let mut ctx = Ctx { host, batch: event.batch, mouse, size: open.size, tip: None };
        open.screen.render(&mut ctx);
        if let Some(lines) = ctx.tip.take() {
            let lines: Vec<Text> = lines.into_iter().map(Text::literal).collect();
            host.gui_tooltip(ctx.batch, &lines, mouse);
        }
    }

    fn screen_mouse_button_pressed_pre(&self, host: &dyn Host, event: &mut ScreenMouseButtonPressedPreEvent<'_>) -> Flow {
        if event.screen.id != "mod" || !shown(host) {
            return Flow::Continue;
        }
        let mut a = active();
        let Some(open) = a.as_mut() else { return Flow::Continue };
        if open.size[0] != 0 {
            let size = open.size;
            open.screen.click(host, size, event.screen.mouse, event.button, event.modifiers);
        }
        Flow::Cancel
    }

    fn screen_mouse_scrolled_pre(&self, host: &dyn Host, event: &mut ScreenMouseScrolledPreEvent<'_>) -> Flow {
        if event.screen.id != "mod" || !shown(host) {
            return Flow::Continue;
        }
        let mut a = active();
        let Some(open) = a.as_mut() else { return Flow::Continue };
        let size = open.size;
        open.screen.scroll(host, size, event.screen.mouse, event.scroll[1], event.modifiers);
        Flow::Cancel
    }

    fn screen_char_typed_pre(&self, host: &dyn Host, event: &mut ScreenCharTypedPreEvent<'_>) -> Flow {
        if event.screen.id != "mod" || !shown(host) {
            return Flow::Continue;
        }
        let mut a = active();
        let Some(open) = a.as_mut() else { return Flow::Continue };
        open.screen.char_typed(host, event.c);
        Flow::Cancel
    }

    fn screen_key_pressed_pre(&self, host: &dyn Host, event: &mut ScreenKeyPressedPreEvent<'_>) -> Flow {
        if event.screen.id != "mod" || !shown(host) {
            return Flow::Continue;
        }
        let mut a = active();
        let Some(open) = a.as_mut() else { return Flow::Continue };
        if open.screen.key(host, event.key, event.modifiers) { Flow::Cancel } else { Flow::Continue }
    }
}
