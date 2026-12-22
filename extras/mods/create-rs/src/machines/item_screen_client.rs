//! The client's half of the screens of the List, Attribute and Package Filters and the Linked Controller (`FilterScreen`,
//! `AttributeFilterScreen`, `PackageFilterScreen`, `LinkedControllerScreen`, `AbstractFilterScreen`): the window the server
//! opens (`create:item_screen_open`), drawn on a mod screen of its own with Create's textures (`filters.png`, `filters_2.png`,
//! `player_inventory.png`, `curiosities_2.png`, `widgets.png`, `icons.png`; flat rectangles where a sheet is missing), and what
//! it says back (`create:item_screen_edit`). The layout, the slot rules and the messages are
//! `create_kinetics::rules::item_screen`; the server's half is `item_screen.rs`. The rules' header lists what differs from Create.
//!
//! Edits are shown at once (`View::apply`) and sent at the next client tick; the server's view then replaces the screen's, a
//! few ticks later so an older view in flight doesn't undo an edit.

use std::sync::{Mutex, PoisonError};

use create_kinetics::rules::gui_textures::{self as tex, Gui};
use create_kinetics::rules::gui_textures_screens as art;
use create_kinetics::rules::item_screen::{
    self as rules, Button, Edit, Kind, Layout, View, ADDRESS_BOX, ADDRESS_LENGTH, CLOSE_CHANNEL, EDIT_CHANNEL, OPEN_CHANNEL, PACKAGE_AT,
    SELECTED_ITEM, SELECTOR, SELECTOR_LABEL, SELECTOR_LABEL_WIDTH, VIEW_CHANNEL,
};
use create_kinetics::rules::trains::station_screen::{wrap, Rect, TextField};
use crate::compat::{
    ClientTickPostEvent, Flow, Hooks, Host, NetFromServerEvent, ScreenCharTypedPreEvent, ScreenClosingEvent, ScreenKeyPressedPreEvent,
    ScreenMouseButtonPressedPreEvent, ScreenMouseScrolledPreEvent, ScreenRenderPostEvent, Text,
};

use super::gui_draw::{blit, blit_all};

/// The mod's own screens belong to mod `create` (Ponder's, the station's and the value board's too: one is open at a time).
const MOD: &str = "create";
/// Ticks an edit holds the server's views back.
const HOLD_TICKS: u8 = 6;

struct Screens;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Screens)
}

struct Open {
    view: View,
    /// The server's latest view, kept while an edit is still on its way.
    deferred: Option<View>,
    hold: u8,
    size: [i32; 2],
    /// The inventory slot whose item is on the cursor.
    carried: Option<usize>,
    address: TextField,
    selector: usize,
    last_options: Vec<String>,
    close: bool,
}

impl Open {
    fn new(view: View) -> Open {
        let mut address = TextField::new(ADDRESS_LENGTH);
        address.set(&view.address);
        // `setFocused(addressBox)`.
        address.focus(view.kind == Kind::Package);
        Open {
            view,
            deferred: None,
            hold: 0,
            size: [0, 0],
            carried: None,
            address,
            selector: 0,
            last_options: Vec::new(),
            close: false,
        }
    }

    fn layout(&self) -> Layout {
        Layout::new(self.view.kind, self.size)
    }

    /// Shows an edit now and queues it for the server.
    fn say(&mut self, edit: Edit) {
        self.view.apply(&edit);
        self.hold = HOLD_TICKS;
        OUTBOX.lock().unwrap_or_else(PoisonError::into_inner).push(edit);
    }

    /// `onAddressEdited`: the text box's value goes to the server when it changed.
    fn address_edited(&mut self) {
        let value = self.address.value();
        if value != self.view.address {
            self.say(Edit::Address(value));
        }
    }

    fn take_view(&mut self, view: View) {
        if self.view.kind != view.kind {
            return;
        }
        if view.options != self.last_options {
            // `attributeSelector.setState(0)`: a new reference item starts at its first attribute.
            self.selector = 0;
            self.last_options = view.options.clone();
        }
        if !self.address.focused && self.address.value() != view.address {
            self.address.set(&view.address);
        }
        self.view = view;
    }
}

static CLIENT: Mutex<Option<Open>> = Mutex::new(None);
static OUTBOX: Mutex<Vec<Edit>> = Mutex::new(Vec::new());

fn client() -> std::sync::MutexGuard<'static, Option<Open>> {
    CLIENT.lock().unwrap_or_else(PoisonError::into_inner)
}

fn shown(host: &dyn Host) -> bool {
    host.mod_screen() == Some(MOD)
}

impl Hooks for Screens {
    fn net_from_server(&self, host: &mut dyn Host, event: &mut NetFromServerEvent<'_>) {
        match event.channel {
            OPEN_CHANNEL => {
                let Some(view) = std::str::from_utf8(event.data).ok().and_then(View::decode) else { return };
                if host.mod_screen_open(MOD) {
                    let mut open = Open::new(view.clone());
                    open.last_options = view.options;
                    *client() = Some(open);
                }
            }
            VIEW_CHANNEL => {
                let Some(view) = std::str::from_utf8(event.data).ok().and_then(View::decode) else { return };
                if let Some(open) = client().as_mut() {
                    if open.hold > 0 {
                        open.deferred = Some(view);
                    } else {
                        open.take_view(view);
                    }
                }
            }
            CLOSE_CHANNEL => {
                if let Some(open) = client().as_mut() {
                    open.close = true;
                }
            }
            _ => {}
        }
    }

    fn client_tick_post(&self, host: &mut dyn Host, _: &mut ClientTickPostEvent) {
        if !host.window() {
            return;
        }
        let edits = std::mem::take(&mut *OUTBOX.lock().unwrap_or_else(PoisonError::into_inner));
        for edit in edits {
            let _ = host.net_send_to_server(EDIT_CHANNEL, edit.encode().as_bytes());
        }
        let mut c = client();
        let Some(open) = c.as_mut() else { return };
        if !shown(&*host) {
            // Another screen took its place.
            *c = None;
            OUTBOX.lock().unwrap_or_else(PoisonError::into_inner).push(Edit::Close);
            return;
        }
        if open.close {
            *c = None;
            drop(c);
            host.mod_screen_close(MOD);
            return;
        }
        if open.hold > 0 {
            open.hold -= 1;
            if open.hold == 0
                && let Some(view) = open.deferred.take()
            {
                open.take_view(view);
            }
        }
    }

    /// `removed()`: the server forgets the screen.
    fn screen_closing(&self, _: &dyn Host, event: &mut ScreenClosingEvent<'_>) {
        if event.screen.id != "mod" {
            return;
        }
        if client().take().is_some() {
            OUTBOX.lock().unwrap_or_else(PoisonError::into_inner).push(Edit::Close);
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
        if open.size[0] == 0 {
            return Flow::Cancel;
        }
        click(host, open, event.screen.mouse, event.button);
        Flow::Cancel
    }

    fn screen_mouse_scrolled_pre(&self, host: &dyn Host, event: &mut ScreenMouseScrolledPreEvent<'_>) -> Flow {
        if event.screen.id != "mod" || !shown(host) {
            return Flow::Continue;
        }
        let mut c = client();
        let Some(open) = c.as_mut() else { return Flow::Continue };
        let layout = open.layout();
        if open.view.kind == Kind::Attribute
            && !open.view.options.is_empty()
            && SELECTOR.contains(layout.left, layout.top, event.screen.mouse)
        {
            open.selector = rules::scroll_selector(open.selector, open.view.options.len(), event.scroll[1] > 0.0);
        }
        Flow::Cancel
    }

    fn screen_char_typed_pre(&self, host: &dyn Host, event: &mut ScreenCharTypedPreEvent<'_>) -> Flow {
        if event.screen.id != "mod" || !shown(host) {
            return Flow::Continue;
        }
        let mut c = client();
        let Some(open) = c.as_mut() else { return Flow::Continue };
        if open.address.focused && open.address.insert(event.c) {
            open.address_edited();
        }
        Flow::Cancel
    }

    fn screen_key_pressed_pre(&self, host: &dyn Host, event: &mut ScreenKeyPressedPreEvent<'_>) -> Flow {
        if event.screen.id != "mod" || !shown(host) {
            return Flow::Continue;
        }
        let mut c = client();
        let Some(open) = c.as_mut() else { return Flow::Continue };
        if !open.address.focused || event.key == "key.keyboard.escape" {
            return Flow::Continue;
        }
        // `PackageFilterScreen.keyPressed`: Enter lets go of the box.
        if event.key.ends_with("enter") {
            open.address.focus(false);
            return Flow::Cancel;
        }
        open.address.key(event.key);
        open.address_edited();
        Flow::Cancel
    }
}

// --- clicks ------------------------------------------------------------------------------------------------------

fn click(host: &dyn Host, open: &mut Open, mouse: [f32; 2], button: i32) {
    let layout = open.layout();
    let (left, top) = layout.corner();
    let kind = open.view.kind;
    let hit = |r: Rect| r.contains(left, top, mouse);
    // `AbstractSimiContainerScreen.mouseClicked`: a click outside the box takes the focus off it.
    let in_box = kind == Kind::Package && hit(ADDRESS_BOX);
    if !in_box {
        open.address.focus(false);
    }
    if button != 0 {
        // The right button puts the picked item down.
        open.carried = None;
        return;
    }
    if hit(layout.confirm_button()) {
        open.close = true;
        return;
    }
    if hit(layout.reset_button()) {
        open.say(Edit::Clear);
        if kind == Kind::Package {
            open.address.set("");
            // `deferFocus`
            open.address.focus(true);
        }
        return;
    }
    if in_box {
        open.address.focus(true);
        return;
    }
    for button in Button::of(kind) {
        if hit(button.at(kind))
            && let Some(edit) = button.edit(&open.view, open.selector)
        {
            open.say(edit);
            return;
        }
    }
    let (edit, carried) = rules::click_slots(&open.view, &layout, mouse, open.carried, host.has_shift_down());
    open.carried = carried;
    if let Some(edit) = edit {
        open.say(edit);
    }
}

// --- drawing -----------------------------------------------------------------------------------------------------

const DIM: u32 = 0x60_101010;
const PANEL: u32 = 0xFF_D8CCB4;
const FRAME: u32 = 0xFF_8C7A5E;
const SLOT: u32 = 0xFF_8B8B8B;
const BUTTON: u32 = 0xFF_B3A488;
const BUTTON_HOVER: u32 = 0xFF_E6DABF;
const BUTTON_GREEN: u32 = 0xFF_8DBF77;
const BUTTON_OFF: u32 = 0xFF_9C9686;
const HIGHLIGHT: u32 = 0x80_FFFFFF;
const TEXTBOX: u32 = 0xFF_34312D;

fn rect(host: &dyn Host, event: &mut ScreenRenderPostEvent<'_>, x: i32, y: i32, w: i32, h: i32, argb: u32) {
    host.fill(event.batch, [x as f32, y as f32, w as f32, h as f32], argb);
}

/// A button (`IconButton`): returns whether the pointer is on it.
#[allow(clippy::too_many_arguments)]
fn button(
    host: &dyn Host,
    event: &mut ScreenRenderPostEvent<'_>,
    corner: (i32, i32),
    at: Rect,
    active: bool,
    green: bool,
    icon: Gui,
    textured: bool,
    label: &str,
) -> bool {
    let (x, y) = (corner.0 + at.x, corner.1 + at.y);
    let hovered = active && at.contains(corner.0, corner.1, event.screen.mouse);
    if textured {
        let background = tex::button_background(active, hovered, false, green);
        blit_all(host, event.batch, &tex::icon_button(x, y, false, background, icon));
        return hovered;
    }
    rect(host, event, x - 1, y - 1, at.w + 2, at.h + 2, FRAME);
    let fill = if !active { BUTTON_OFF } else if hovered { BUTTON_HOVER } else if green { BUTTON_GREEN } else { BUTTON };
    rect(host, event, x, y, at.w, at.h, fill);
    let ink = if active { 0x30_2820 } else { 0x77_7366 };
    host.text(event.batch, label, [x as f32 + (at.w as f32 - host.text_width(label)) / 2.0, y as f32 + (at.h as f32 - 8.0) / 2.0], ink, false);
    hovered
}

/// A stack in a slot at `(x, y)`: its picture and, over one, its count.
fn stack(host: &dyn Host, event: &mut ScreenRenderPostEvent<'_>, id: &str, count: u32, x: i32, y: i32) {
    host.item(event.batch, id, [x as f32, y as f32], 16.0);
    if count > 1 {
        let text = count.to_string();
        host.text(event.batch, &text, [x as f32 + 17.0 - host.text_width(&text), y as f32 + 9.0], 0xFF_FFFF, true);
    }
}

fn name_of(id: &str) -> String {
    create_kinetics::rules::filter::display_name(id)
}

fn draw(host: &dyn Host, event: &mut ScreenRenderPostEvent<'_>, open: &mut Open) {
    let [w, h] = open.size;
    rect(host, event, 0, 0, w, h, DIM);
    let layout = open.layout();
    let (left, top) = layout.corner();
    let corner = (left, top);
    let kind = open.view.kind;
    let mouse = event.screen.mouse;
    let bg = kind.background();
    let mut tip: Option<Vec<String>> = None;

    // `renderPlayerInventory`.
    let (ix, iy) = layout.inventory_texture();
    let textured = blit(host, event.batch, &art::PLAYER_INVENTORY.render(ix, iy));
    if !textured {
        rect(host, event, ix - 2, iy - 2, art::PLAYER_INVENTORY.w + 4, art::PLAYER_INVENTORY.h + 4, FRAME);
        rect(host, event, ix, iy, art::PLAYER_INVENTORY.w, art::PLAYER_INVENTORY.h, PANEL);
        for slot in 0..rules::INVENTORY_SLOTS {
            let (sx, sy) = Layout::inventory_slot_origin(slot, kind);
            rect(host, event, left + sx, top + sy, 16, 16, SLOT);
        }
    }
    host.text(event.batch, "Inventory", [(ix + 8) as f32, (iy + 6) as f32], 0x40_4040, false);

    // The background, its title and the held item beside it.
    if !blit(host, event.batch, &bg.render(left, top)) {
        rect(host, event, left - 2, top - 2, bg.w + 4, bg.h + 4, FRAME);
        rect(host, event, left, top, bg.w, bg.h, PANEL);
        for i in 0..kind.ghost_count() {
            let (sx, sy) = kind.ghost_at(i);
            rect(host, event, left + sx, top + sy, 16, 16, SLOT);
        }
    }
    let title = kind.title();
    let title_x = match kind {
        Kind::Controller => left + 15,
        _ => left + (bg.w - 8) / 2 - host.text_width(title) as i32 / 2,
    };
    host.text(event.batch, title, [title_x as f32, (top + 4) as f32], kind.title_color(), false);
    let (at, size) = layout.held_item();
    host.item(event.batch, &open.view.held, [at[0] as f32, at[1] as f32], size);

    // The buttons.
    let reset = layout.reset_button();
    button(host, event, corner, reset, true, false, art::I_TRASH, textured, "x");
    button(host, event, corner, layout.confirm_button(), true, false, tex::I_CONFIRM, textured, "OK");
    let reference = open.view.ghosts.first().is_some_and(|g| g.is_some());
    for b in Button::of(kind) {
        let add = matches!(b, Button::Add | Button::AddInverted);
        let active = !add || (reference && open.view.can_add(open.selector));
        let green = b.is_current(&open.view);
        let label = if add { "+" } else { &b.name(kind)[..1] };
        if button(host, event, corner, b.at(kind), active, green, b.icon(), textured, label) {
            let mut lines = vec![b.name(kind).to_owned()];
            if let Some(description) = b.description(kind) {
                if host.has_shift_down() {
                    lines.extend(wrap(description, 200.0, &|s| host.text_width(s)));
                } else {
                    lines.push("Hold [Shift] for Summary".to_owned());
                }
            }
            tip = Some(lines);
        }
    }

    // The Attribute Filter's selector and the Package Filter's address box.
    match kind {
        Kind::Attribute => {
            let (lx, ly) = (left + SELECTOR_LABEL.0, top + SELECTOR_LABEL.1);
            if let Some(label) = open.view.options.get(open.selector).filter(|_| reference) {
                let shown = trim(host, label, SELECTOR_LABEL_WIDTH);
                host.text(event.batch, &shown, [lx as f32, ly as f32], 0xF3_EBDE, true);
                if SELECTOR.contains(left, top, mouse) {
                    tip = Some(open.view.options.iter().cloned().collect());
                }
            } else {
                host.text(event.batch, "Add Reference Item", [lx as f32, ly as f32], 0xF3_EBDE, true);
            }
        }
        Kind::Package => {
            let (bx, by) = (left + ADDRESS_BOX.x, top + ADDRESS_BOX.y);
            if !textured {
                rect(host, event, bx - 1, by - 2, ADDRESS_BOX.w + 2, ADDRESS_BOX.h + 4, TEXTBOX);
            }
            field(host, event, &open.address, bx, by);
            host.item(event.batch, "create:cardboard_package_12x12", [(left + PACKAGE_AT.0) as f32, (top + PACKAGE_AT.1) as f32], 16.0);
        }
        _ => {}
    }

    // The ghost slots.
    for i in 0..kind.ghost_count() {
        let (sx, sy) = kind.ghost_at(i);
        let (x, y) = (left + sx, top + sy);
        if let Some(id) = open.view.shown(i) {
            let count = if kind == Kind::Attribute && i == 1 { open.view.selected_count() as u32 } else { 1 };
            // "0" isn't drawn over the name tag: `renderItemDecorations` shows the number it is given, 0 included.
            stack(host, event, id, count.max(1), x, y);
            if id == SELECTED_ITEM && i == 1 {
                let text = open.view.selected_count().to_string();
                host.text(event.batch, &text, [x as f32 + 17.0 - host.text_width(&text), y as f32 + 9.0], 0xFF_FFFF, true);
            }
        }
        if Rect::new(sx, sy, 16, 16).contains(left, top, mouse) {
            rect(host, event, x, y, 16, 16, HIGHLIGHT);
            if open.carried.is_none() {
                tip = ghost_tip(&open.view, i);
            }
        }
    }

    // The player's inventory.
    for slot in 0..rules::INVENTORY_SLOTS {
        let (sx, sy) = Layout::inventory_slot_origin(slot, kind);
        let (x, y) = (left + sx, top + sy);
        if let Some((id, count)) = &open.view.inventory[slot] {
            stack(host, event, id, *count, x, y);
            if open.carried == Some(slot) {
                rect(host, event, x, y, 16, 16, 0x60_FFD060);
            }
        }
        if Rect::new(sx, sy, 16, 16).contains(left, top, mouse) {
            rect(host, event, x, y, 16, 16, HIGHLIGHT);
            if open.carried.is_none()
                && let Some((id, _)) = &open.view.inventory[slot]
            {
                tip = Some(vec![name_of(id)]);
            }
        }
    }

    // The copy on the cursor.
    if let Some(id) = open.carried.and_then(|slot| open.view.inventory_item(slot)) {
        host.item(event.batch, id, [mouse[0] - 8.0, mouse[1] - 8.0], 16.0);
    } else if let Some(lines) = tip {
        let lines: Vec<Text> = lines.into_iter().map(Text::literal).collect();
        host.gui_tooltip(event.batch, &lines, mouse);
    }
}

/// `ghost slot` tooltip: the item's name, and for the Linked Controller which frequency the slot is.
fn ghost_tip(view: &View, slot: usize) -> Option<Vec<String>> {
    if view.kind == Kind::Attribute && slot == 1 {
        let mut lines = vec![if view.selected.is_empty() { "No Attributes selected" } else { "Selected Attributes:" }.to_owned()];
        lines.extend(view.selected.iter().map(|s| format!("- {}", s.label)));
        return Some(lines);
    }
    let mut lines = Vec::new();
    if let Some(id) = view.shown(slot) {
        lines.push(name_of(id));
    }
    if view.kind == Kind::Controller {
        lines.push(rules::frequency_line(slot));
    }
    (!lines.is_empty()).then_some(lines)
}

/// `Label.setTextAndTrim(text, true, width)`: cut with an ellipsis to fit.
fn trim(host: &dyn Host, text: &str, width: i32) -> String {
    if host.text_width(text) <= width as f32 {
        return text.to_owned();
    }
    let mut cut: Vec<char> = text.chars().collect();
    while !cut.is_empty() && host.text_width(&format!("{}...", cut.iter().collect::<String>())) > width as f32 {
        cut.pop();
    }
    format!("{}...", cut.iter().collect::<String>())
}

/// An `EditBox` line: the text and the cursor.
fn field(host: &dyn Host, event: &mut ScreenRenderPostEvent<'_>, f: &TextField, x: i32, y: i32) {
    let text = f.value();
    host.text(event.batch, &text, [x as f32, y as f32], 0xFF_FFFF, false);
    if f.focused {
        let before: String = text.chars().take(f.cursor()).collect();
        rect(host, event, x + host.text_width(&before) as i32, y - 1, 1, 10, 0xFF_FFFFFF);
    }
}
