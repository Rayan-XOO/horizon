//! The client's half of the Stock Ticker's screens (`StockKeeperRequestScreen`, `StockKeeperCategoryScreen`): the windows the server
//! opens (`create:stock_down`), drawn on the mod's screen kit with Create's textures (`stock_keeper.png`, `stock_keeper_categories.png`,
//! `player_inventory.png`, `icons.png`; flat rectangles where a sheet is missing), and what they say back (`create:stock_up`). Every
//! number, the order list, the search, the grid and the editor's rules are `create_kinetics::rules::stock_screen`, `stock_categories`
//! and `stock_grid`; the server's half is `stock_screen.rs`. The header of `stock_screen.rs` in the rules lists what differs from Create.
//!
//! The grid is clipped by hand (`clip_blit`): a cell's slot, a count and a header's strip are cut at the scissor, and an item or a line
//! of text shows only where it fits inside it.

use std::sync::atomic::{AtomicBool, Ordering};

use create_kinetics::rules::filter::display_name;
use create_kinetics::rules::gui_textures::{self as tex, Blit};
use create_kinetics::rules::gui_textures_logistics as art;
use create_kinetics::rules::stock_categories::{self as cats, Editor, Hit};
use create_kinetics::rules::stock_ticker::ORDER_ENTRIES;
use create_kinetics::rules::stock_grid::{count_pieces, count_text, COL_WIDTH, ROW_HEIGHT};
use create_kinetics::rules::stock_screen::{
    self as rules, banner, fade, window_height, Browser, Cue, Down, Hover, Layout, Up, DOWN_CHANNEL, UP_CHANNEL, WINDOW_WIDTH,
};
use create_kinetics::rules::trains::station_screen::TextField;
use create_kinetics::rules::ui_sounds::UiSound;
use crate::compat::{Flow, Hooks, Host, NetFromServerEvent, ScreenMouseButtonReleasedPreEvent};

use super::screen_kit::{self as kit, Ctx, ModScreen, CONTROL, SHIFT};
use super::soundscape::ui_sound;

/// The scroll bar's handle is held (the kit has no drag events: the screen follows the pointer while this is set).
static DRAG: AtomicBool = AtomicBool::new(false);

struct Client;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Client)
}

impl Hooks for Client {
    /// The server opens a screen.
    fn net_from_server(&self, host: &mut dyn Host, event: &mut NetFromServerEvent<'_>) {
        if event.channel != DOWN_CHANNEL || !host.window() {
            return;
        }
        let Some(message) = std::str::from_utf8(event.data).ok().and_then(Down::decode) else { return };
        match message {
            Down::Open(open) => {
                DRAG.store(false, Ordering::Relaxed);
                if kit::open(host, Box::new(Request::new(open))) {
                    play(Cue::Open);
                }
            }
            Down::Categories(open) => {
                kit::open(host, Box::new(Categories { editor: Editor::new(open), close: false }));
            }
            _ => {}
        }
    }

    fn screen_mouse_button_released_pre(&self, _: &dyn Host, event: &mut ScreenMouseButtonReleasedPreEvent<'_>) -> Flow {
        if event.button == 0 {
            DRAG.store(false, Ordering::Relaxed);
        }
        Flow::Continue
    }
}

fn play(cue: Cue) {
    for sound in cue.sounds() {
        ui_sound(UiSound { event: sound.event, volume: sound.volume, pitch: sound.pitch });
    }
}

fn say(up: &Up) {
    kit::send(UP_CHANNEL, up.encode());
}

// --- drawing helpers ----------------------------------------------------------------------------------------------------

fn inside(clip: [f32; 4], y: i32, h: i32) -> bool {
    y as f32 >= clip[1] && (y + h) as f32 <= clip[1] + clip[3]
}

/// A blit cut at the scissor.
fn clipped(c: &mut Ctx<'_>, clip: [f32; 4], blit: &Blit) {
    if let Some(cut) = tex::clip_blit(blit, clip) {
        c.blit(&cut);
    }
}

fn centred(c: &mut Ctx<'_>, text: &str, centre: i32, y: i32, rgb: u32) {
    let w = c.text_width(text) as i32;
    c.text(text, centre - w / 2, y, rgb, false);
}

/// An `EditBox` line: the text (or the hint when it is empty and not focused) and the cursor.
fn field(c: &mut Ctx<'_>, f: &TextField, x: i32, y: i32, rgb: u32) {
    let text = f.value();
    c.text(&text, x, y, rgb, false);
    if f.focused {
        let before: String = text.chars().take(f.cursor()).collect();
        let at = x + c.text_width(&before) as i32;
        c.fill(at, y - 1, 1, 10, 0xFF_FFFFFF);
    }
}

// --- the request screen ----------------------------------------------------------------------------------------------------

struct Request {
    b: Browser,
    close: bool,
}

impl Request {
    fn new(open: rules::Open) -> Request {
        // The window's height is set at the first frame, when the screen's size is known.
        Request { b: Browser::new(open, 240), close: false }
    }

    fn outcome(&mut self, out: rules::Outcome) {
        for cue in out.cues {
            play(cue);
        }
        for up in &out.up {
            say(up);
        }
        if out.drag {
            DRAG.store(true, Ordering::Relaxed);
        }
    }

    fn fit(&mut self, size: [i32; 2]) {
        if self.b.window_h != window_height(size[1]) {
            self.b.resize(size[1]);
        }
    }

    /// One cell of the grid or the order: the slot, the item (a little larger under the pointer) and the count.
    #[allow(clippy::too_many_arguments)]
    fn entry(&self, c: &mut Ctx<'_>, clip: [f32; 4], x: i32, y: i32, id: &str, count: u32, shown: u32, slot: bool, hovered: bool) {
        if slot {
            clipped(c, clip, &art::STOCK_KEEPER_REQUEST_SLOT.render(x, y));
        }
        if shown != 0 && inside(clip, y, ROW_HEIGHT) {
            let size = if hovered { 16.0 * 1.075 } else { 16.0 };
            let at = [x as f32 + 10.0 - size / 2.0, y as f32 + 10.0 - size / 2.0];
            c.host.item(c.batch, id, at, size);
        }
        if shown > 1 {
            let _ = count;
            for glyph in count_pieces(&count_text(shown)) {
                clipped(c, clip, &glyph.piece.render(x + glyph.x, y + glyph.y));
            }
        }
    }
}

impl ModScreen for Request {
    fn render(&mut self, c: &mut Ctx<'_>) {
        self.fit(c.size);
        let l = Layout::new(c.size);
        if DRAG.load(Ordering::Relaxed) {
            self.b.drag(&l, c.mouse[1]);
        }
        let b = &self.b;
        let (x, y, h) = (l.x, l.y, l.h);
        let clip = l.clip();
        let scroll_px = (b.scroll.value * ROW_HEIGHT as f32).round() as i32;

        // The window.
        if !c.blit_all(&l.background()) {
            c.fill(x, y, WINDOW_WIDTH, h, 0xFF_C9B79A);
            c.fill(x + 7, y + 17, 212, h - 97, 0xFF_9F8A6B);
        }
        let title = "Stock Keeper";
        centred(c, title, x + WINDOW_WIDTH / 2, y + 4, 0x714A40);

        // The address box.
        let address = l.address();
        if b.address.value().trim().is_empty() && !b.address.focused {
            c.text("Package Address", address.x, address.y, 0xCDBCA8, false);
        } else {
            field(c, &b.address, address.x, address.y, 0x714A40);
        }

        // Where the order goes when it is programmed onto an item: nothing to draw without the item's model, the label says it.
        let hover = l.hover(b, c.mouse);

        // The order.
        for index in 0..b.order.items.len().min(ORDER_ENTRIES) {
            let Some((id, count)) = b.ordered(index) else { continue };
            let hovered = hover == Some(Hover::Order(index));
            let id = id.to_owned();
            self.entry(c, [0.0, 0.0, c.size[0] as f32, c.size[1] as f32], l.items_x() + index as i32 * COL_WIDTH, l.order_y(), &id, count.max(0) as u32, count.max(0) as u32, false, hovered);
        }
        if b.order.items.len() > ORDER_ENTRIES {
            let more = format!("[+{}]", b.order.items.len() - ORDER_ENTRIES);
            c.text(&more, x + WINDOW_WIDTH - 40, l.order_y() + 21, 0xF8F8EC, false);
        }

        // Send.
        let just_sent = b.just_sent();
        if l.confirm().has(c.mouse) && !just_sent {
            let (hx, hy) = l.send_hover_at();
            c.gui(&art::STOCK_KEEPER_REQUEST_SEND_HOVER, hx, hy);
        }
        let label = if b.open.program { "Configure" } else { "Send" };
        let label_x = x + WINDOW_WIDTH - 42 - c.text_width(label) as i32 / 2;
        if just_sent {
            let alpha = fade(b.success_ticks, 5.0);
            if b.success_ticks < 10 && alpha < 0.5 {
                c.text(label, label_x + (alpha * alpha * 50.0) as i32, y + h - 35, 0x252525, false);
            }
            let message = fade(b.success_ticks, 10.0);
            if message > 0.0 {
                let text = "Request Sent!";
                let width = c.text_width(text) as i32;
                let msg_x = x + WINDOW_WIDTH / 2 - (width + 10) / 2;
                let msg_y = l.order_y() + 5;
                let mut pieces = banner(msg_x, msg_y, width);
                for piece in &mut pieces {
                    piece.alpha = message;
                }
                c.blit_all(&pieces);
                if message > 0.5 {
                    c.text(text, msg_x + 5, msg_y, 0x8C5D4B, false);
                }
            }
        } else {
            c.text(label, label_x, y + h - 35, 0x252525, false);
        }

        // The scrolling part.
        c.blit_all(&l.grid_background());
        let search = l.search();
        let search_y = search.y - scroll_px;
        clipped(c, clip, &art::STOCK_KEEPER_REQUEST_SEARCH.render(x + 42, search_y - 5));
        if inside(clip, search_y, 9) {
            if b.search.value().trim().is_empty() && !b.search.focused {
                centred(c, "Search Items", x + WINDOW_WIDTH / 2, search_y, 0x4A2D31);
            } else {
                field(c, &b.search, search.x, search_y, 0x4A2D31);
            }
        }
        if b.open.admin {
            let lock = if b.locked { &art::STOCK_KEEPER_REQUEST_LOCKED } else { &art::STOCK_KEEPER_REQUEST_UNLOCKED };
            clipped(c, clip, &lock.render(l.lock_x(), l.beside_search_y() - scroll_px));
        }

        // Something isn't right.
        if b.grid.is_empty() {
            let alpha = ((b.empty_ticks as f32 - 10.0) / 5.0).clamp(0.0, 1.0);
            if alpha > 0.5 {
                let text = b.trouble();
                let width = c.text_width(text) as i32;
                let (tx, ty) = (x + WINDOW_WIDTH / 2 - width / 2, l.items_y() + 20 - scroll_px);
                if inside(clip, ty, 10) {
                    c.text(text, tx + 1, ty + 1, 0x4A2D31, false);
                    c.text(text, tx, ty, 0xF8F8EC, false);
                }
            }
        }

        // The items.
        for list in 0..b.grid.lists() {
            let len = b.grid.len_of(list);
            if len == 0 {
                continue;
            }
            if b.grid.headers {
                let hy = l.items_y() + b.grid.header_y(list) - scroll_px;
                let folded = b.is_hidden_list(list);
                let arrow = if folded { &art::STOCK_KEEPER_CATEGORY_HIDDEN } else { &art::STOCK_KEEPER_CATEGORY_SHOWN };
                clipped(c, clip, &arrow.render(l.items_x(), hy + 6));
                if inside(clip, hy + 7, 9) {
                    let name = b.list_name(list);
                    c.text(&name, l.items_x() + 10, hy + 8, 0x4A2D31, false);
                    c.text(&name, l.items_x() + 9, hy + 7, 0xF8F8EC, false);
                }
                if folded {
                    continue;
                }
            }
            for index in 0..len {
                let (cx, cy) = b.grid.cell(list, index);
                let (px, py) = (l.items_x() + cx, l.items_y() + cy - scroll_px);
                if (py + ROW_HEIGHT) as f32 <= clip[1] {
                    continue;
                }
                if py as f32 >= clip[1] + clip[3] {
                    break;
                }
                let Some(entry) = b.entry(list, index) else { continue };
                let shown = b.shown_count(entry);
                let id = entry.id.clone();
                let hovered = hover == Some(Hover::Item(list, index));
                self.entry(c, clip, px, py, &id, entry.count, shown, true, hovered);
            }
        }

        // The scroll bar.
        let bar = b.bar();
        if bar.visible() {
            c.blit_all(&bar.blits(l.bar_x(), l.bar_y(), b.scroll.value));
        }

        // Tooltips.
        match hover {
            Some(Hover::Order(i)) => {
                if let Some((id, _)) = b.ordered(i) {
                    c.tooltip(vec![display_name(id)]);
                }
            }
            Some(Hover::Item(list, i)) => {
                if let Some(entry) = b.entry(list, i) {
                    c.tooltip(vec![display_name(&entry.id)]);
                }
            }
            None => {}
        }
        let (mx, my) = (c.mouse[0] as i32, c.mouse[1] as i32);
        if b.scroll.value < 1.0 && my > l.beside_search_y() && my <= l.beside_search_y() + 15 && b.open.admin && mx > l.lock_x() && mx <= l.lock_x() + 15 {
            c.tooltip(vec![
                if b.locked { "Network is locked" } else { "Network is open" }.to_owned(),
                "Locking prevents other Players".to_owned(),
                "from ordering items directly".to_owned(),
                "Click to toggle".to_owned(),
            ]);
        }
        if b.address.value().trim().is_empty() && !b.address.focused && address.has(c.mouse) {
            c.tooltip(vec!["Send items to...".to_owned(), "Left-Click to Edit".to_owned()]);
        }
    }

    fn click(&mut self, host: &dyn Host, size: [i32; 2], mouse: [f32; 2], button: i32, modifiers: u32) {
        self.fit(size);
        let l = Layout::new(size);
        let max = |id: &str| host.max_stack_size(id).unwrap_or(64);
        let out = self.b.click(&l, mouse, button, modifiers & SHIFT != 0, modifiers & CONTROL != 0, &max);
        self.outcome(out);
    }

    fn scroll(&mut self, _: &dyn Host, size: [i32; 2], mouse: [f32; 2], dy: f64, modifiers: u32) {
        self.fit(size);
        let l = Layout::new(size);
        let out = self.b.wheel(&l, mouse, dy, modifiers & SHIFT != 0, modifiers & CONTROL != 0);
        self.outcome(out);
    }

    fn char_typed(&mut self, _: &dyn Host, c: char) {
        self.b.char_typed(c);
    }

    fn key(&mut self, _: &dyn Host, key: &str, modifiers: u32) -> bool {
        let out = self.b.key(key, modifiers & SHIFT != 0);
        let handled = out.handled;
        self.outcome(out);
        handled
    }

    fn net(&mut self, channel: &str, text: &str) {
        if channel != DOWN_CHANNEL {
            return;
        }
        match Down::decode(text) {
            Some(Down::Stock(chunk)) => self.b.receive(chunk),
            Some(Down::Tags { query, kids }) => self.b.receive_tags(query, kids),
            Some(Down::Close) => self.close = true,
            _ => {}
        }
    }

    fn tick(&mut self, _: &dyn Host) {
        for up in self.b.tick() {
            say(&up);
        }
    }

    fn closing(&mut self) {
        DRAG.store(false, Ordering::Relaxed);
        say(&self.b.leave());
    }

    fn wants_close(&self) -> bool {
        self.close
    }
}

// --- the category screen -----------------------------------------------------------------------------------------------------

struct Categories {
    editor: Editor,
    close: bool,
}

impl Categories {
    fn play(&self, cues: Vec<Cue>) {
        for cue in cues {
            play(cue);
        }
    }
}

impl ModScreen for Categories {
    fn render(&mut self, c: &mut Ctx<'_>) {
        let l = cats::Layout::new(c.size);
        let e = &self.editor;
        let clip = l.clip();
        let center = l.title_centre();

        // The list window.
        if !c.blit_all(&l.background()) {
            c.fill(l.left, l.top, cats::WINDOW_WIDTH, cats::WINDOW_HEIGHT, 0xFF_C9B79A);
        }
        centred(c, "Stock Ticker", center, l.top + 4, 0x3D3C48);
        let (ix, iy) = l.ticker_item();
        c.host.item(c.batch, "create:stock_ticker", [ix as f32, iy as f32], 48.0);

        let scroll = e.scroll.value;
        for (i, item) in e.items.iter().enumerate() {
            let cy = l.card_y(i, scroll);
            if ((cy + cats::CARD_HEADER) as f32) < clip[1] || cy as f32 > clip[1] + clip[3] {
                continue;
            }
            clipped(c, clip, &art::STOCK_KEEPER_CATEGORY_ENTRY.render(l.left + 7, cy));
            if i > 0 {
                clipped(c, clip, &art::STOCK_KEEPER_CATEGORY_UP.render(l.left + 7 + cats::CARD_WIDTH + 12, cy + cats::CARD_HEADER - 18));
            }
            if i + 1 < e.items.len() {
                clipped(c, clip, &art::STOCK_KEEPER_CATEGORY_DOWN.render(l.left + 7 + cats::CARD_WIDTH + 12, cy + cats::CARD_HEADER - 9));
            }
            if !item.is_empty() && inside(clip, cy + 1, 16) {
                c.item(&item.id, l.left + 7 + 14, cy + 1);
            }
            if inside(clip, cy + 5, 9) {
                c.text(&item.card_text(), l.left + 7 + 35, cy + 5, 0x656565, false);
            }
        }
        let by = l.new_button_y(e.items.len(), scroll);
        if (by + 18) as f32 > clip[1] && (by as f32) < clip[1] + clip[3] {
            clipped(c, clip, &art::STOCK_KEEPER_CATEGORY_NEW.render(l.left + 7, by));
        }
        if e.editing.is_none() {
            let confirm = l.confirm();
            c.icon_button(confirm.x, confirm.y, &tex::I_CONFIRM, true, false, "OK");
        }

        // The editor over it.
        if let Some(editing) = &e.editing {
            c.fill(0, 0, c.size[0], c.size[1], 0xC0_101010);
            if !c.blit_all(&l.editor_background()) {
                c.fill(l.left, l.top - 5, cats::WINDOW_WIDTH, 120, 0xFF_C9B79A);
            }
            let (px, py) = l.inventory_picture();
            if !c.gui(&tex::PLAYER_INVENTORY, px, py) {
                c.fill(px, py, 176, 108, 0xFF_8B8B8B);
            }
            centred(c, "Category Editor", center, l.top - 1, 0x3D3C48);
            let confirm = l.editor_confirm();
            c.icon_button(confirm.x, confirm.y, &tex::I_CONFIRM, true, false, "OK");
            let name = l.name_box();
            field(c, &editing.name, name.x, name.y, 0xEEEEEE);
            let slot = l.slot();
            if let Some(item) = &editing.slot {
                c.item(&item.id, slot.x, slot.y);
            }
            for n in 0..cats::INVENTORY_SLOTS {
                let Some(Some(stack)) = e.inventory.get(n) else { continue };
                let area = l.inventory_slot(n);
                c.item(&stack.id, area.x, area.y);
                if stack.count > 1 {
                    let count = stack.count.to_string();
                    let w = c.text_width(&count) as i32;
                    c.text(&count, area.x + 17 - w, area.y + 9, 0xFF_FFFF, true);
                }
                if !e.available(n) {
                    c.fill(area.x, area.y, 16, 16, 0x80_333333);
                }
            }
            if let Some(n) = l.inventory_slot_at(c.mouse)
                && let Some(Some(stack)) = e.inventory.get(n)
            {
                let name = if stack.name.is_empty() { display_name(&stack.id) } else { stack.name.clone() };
                c.tooltip(vec![name]);
                return;
            }
        }
        if let Some(lines) = e.tooltip(&l, c.mouse) {
            c.tooltip(lines);
        }
    }

    fn click(&mut self, _: &dyn Host, size: [i32; 2], mouse: [f32; 2], button: i32, modifiers: u32) {
        let l = cats::Layout::new(size);
        // A click on an arrow with Shift goes to the end of the list.
        if button == 0 && modifiers & SHIFT != 0 && self.editor.editing.is_none() {
            match self.editor.hit(&l, mouse) {
                Some(hit @ (Hit::Up(_) | Hit::Down(_))) => {
                    self.editor.act(hit, true);
                    play(Cue::Click);
                    return;
                }
                _ => {}
            }
        }
        let out = self.editor.click(&l, mouse, button);
        self.play(out.cues);
        if out.close {
            self.close = true;
        }
    }

    fn scroll(&mut self, _: &dyn Host, _: [i32; 2], _: [f32; 2], dy: f64, _: u32) {
        self.editor.wheel(dy);
    }

    fn char_typed(&mut self, _: &dyn Host, c: char) {
        self.editor.char_typed(c);
    }

    fn key(&mut self, _: &dyn Host, key: &str, _: u32) -> bool {
        let out = self.editor.key(key);
        self.play(out.cues);
        out.handled
    }

    fn net(&mut self, channel: &str, text: &str) {
        if channel == DOWN_CHANNEL && matches!(Down::decode(text), Some(Down::Close)) {
            self.close = true;
        }
    }

    fn tick(&mut self, _: &dyn Host) {
        self.editor.tick();
    }

    /// `removed()`: the categories go to the server.
    fn closing(&mut self) {
        say(&Up::Categories(self.editor.edits()));
    }

    fn wants_close(&self) -> bool {
        self.close
    }
}
