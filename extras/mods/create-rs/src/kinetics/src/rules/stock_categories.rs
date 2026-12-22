//! The Stock Ticker's category editor (`StockKeeperCategoryScreen`, `StockKeeperCategoryMenu`, `StockKeeperCategoryEditPacket`,
//! `StockKeeperCategoryRefundPacket`): the list of categories, each a List or Attribute Filter with a name, that group the items in
//! the request screen. Where everything sits, what a click does, and the messages. No game types.
//!
//! Known differences from Create, for the README:
//! - A mod screen cannot hold real item slots, so the editor's filter slot is a picture of one and the player's inventory is a
//!   picture too (the server sends the 36 slots when it opens the screen). A click on a filter in the picture puts it in the
//!   slot; nothing moves until the screen closes, when the server takes the chosen filters out of the inventory and gives back the
//!   ones that were replaced or deleted (`StockKeeperCategoryRefundPacket`, here at the end rather than at each deletion).
//! - A category that is edited and not renamed keeps its filter's own name; a new one is named as typed (`New Category` when the
//!   player typed nothing, as Create does).

use super::filter::display_name;
use super::gui_textures::{Blit, Gui};
use super::gui_textures_logistics as art;
use super::item_screen::Kind;
use super::stock_grid::Scroll;
use super::stock_screen::{parse_pos, Cue, LIST_SEP, PART_SEP, SEP};
use super::trains::station_screen::TextField;

/// `CARD_HEADER` and `CARD_WIDTH`.
pub const CARD_HEADER: i32 = 20;
pub const CARD_WIDTH: i32 = 160;
/// `slices`: the middle of the window is four slices of the sheet.
pub const SLICES: i32 = 4;
/// `editorEditBox.setMaxLength(28)`.
pub const NAME_LENGTH: usize = 28;
/// `gui.stock_ticker.new_category`.
pub const NEW_CATEGORY: &str = "New Category";
/// `gui.stock_ticker.empty_category_name_placeholder`.
pub const EMPTY_NAME: &str = "(Empty)";
pub const INVENTORY_SLOTS: usize = 36;

/// The items a category's filter can be (`mayPlace`: `FilterItem`, which the Package Filter is one of).
pub fn is_category_filter(id: &str) -> bool {
    matches!(id, "create:filter" | "create:attribute_filter" | "create:package_filter")
}

/// A filter's hover name when it has no custom name.
pub fn title_of(id: &str) -> String {
    match Kind::for_item(id) {
        Some(kind) => kind.title().to_owned(),
        None => display_name(id),
    }
}

// --- the messages -------------------------------------------------------------------------------------------------

/// A category as the ticker has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CategoryEntry {
    /// The filter's hover name.
    pub name: String,
    /// The filter item's id; empty for an empty slot.
    pub id: String,
}

/// A stack of the player's inventory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvSlot {
    pub id: String,
    pub count: u32,
    /// The stack's custom name (a filter's), if it has one.
    pub name: String,
}

/// The server opens the editor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Open {
    pub ticker: [i32; 3],
    pub entries: Vec<CategoryEntry>,
    pub inventory: Vec<Option<InvSlot>>,
}

impl Open {
    pub fn encode(&self) -> String {
        let clean = |s: &str| s.chars().map(|c| if matches!(c, SEP | LIST_SEP | PART_SEP) || c.is_control() { ' ' } else { c }).collect::<String>();
        let join = |items: Vec<String>| items.join(&LIST_SEP.to_string());
        let entries = join(self.entries.iter().map(|e| format!("{}{PART_SEP}{}", clean(&e.name), clean(&e.id))).collect());
        let inventory = join(
            self.inventory
                .iter()
                .map(|s| s.as_ref().map(|s| format!("{}{PART_SEP}{}{PART_SEP}{}", clean(&s.id), s.count, clean(&s.name))).unwrap_or_default())
                .collect(),
        );
        [
            self.ticker[0].to_string(),
            self.ticker[1].to_string(),
            self.ticker[2].to_string(),
            self.entries.len().to_string(),
            entries,
            inventory,
        ]
        .join(&SEP.to_string())
    }

    pub fn decode(text: &str) -> Option<Open> {
        let p: Vec<&str> = text.split(SEP).collect();
        if p.len() < 6 {
            return None;
        }
        let n: usize = p[3].parse().ok()?;
        let mut entries = Vec::new();
        if n > 0 {
            for part in p[4].split(LIST_SEP) {
                let (name, id) = part.split_once(PART_SEP)?;
                entries.push(CategoryEntry { name: name.to_owned(), id: id.to_owned() });
            }
        }
        if entries.len() != n {
            return None;
        }
        let mut inventory: Vec<Option<InvSlot>> = p[5]
            .split(LIST_SEP)
            .map(|slot| {
                let f: Vec<&str> = slot.split(PART_SEP).collect();
                (f.len() == 3 && !f[0].is_empty()).then(|| f[1].parse().ok().map(|count| InvSlot { id: f[0].to_owned(), count, name: f[2].to_owned() })).flatten()
            })
            .collect();
        inventory.resize(INVENTORY_SLOTS, None);
        inventory.truncate(INVENTORY_SLOTS);
        Some(Open { ticker: parse_pos(p[0], p[1], p[2])?, entries, inventory })
    }
}

/// One category of the list the editor sends back, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    /// A category the ticker already had, `index` in its old list; `rename` sets its custom name (blank takes it off).
    Keep { index: u32, rename: Option<String> },
    /// A filter from the inventory slot `slot`.
    Take { slot: u32, rename: Option<String> },
}

impl Edit {
    pub fn encode(&self) -> String {
        let (tag, n, rename) = match self {
            Edit::Keep { index, rename } => ("k", *index, rename),
            Edit::Take { slot, rename } => ("t", *slot, rename),
        };
        let text = rename.as_deref().unwrap_or("");
        let text: String = text.chars().map(|c| if matches!(c, SEP | LIST_SEP | PART_SEP) || c.is_control() { ' ' } else { c }).collect();
        format!("{tag}{PART_SEP}{n}{PART_SEP}{}{PART_SEP}{text}", u8::from(rename.is_some()))
    }

    pub fn decode(text: &str) -> Option<Edit> {
        let f: Vec<&str> = text.split(PART_SEP).collect();
        if f.len() != 4 {
            return None;
        }
        let n: u32 = f[1].parse().ok()?;
        let rename = match f[2] {
            "1" => Some(f[3].to_owned()),
            "0" => None,
            _ => return None,
        };
        match f[0] {
            "k" => Some(Edit::Keep { index: n, rename }),
            "t" => Some(Edit::Take { slot: n, rename }),
            _ => None,
        }
    }
}

// --- the window -------------------------------------------------------------------------------------------------------

pub const HEADER: Gui = art::STOCK_KEEPER_CATEGORY_HEADER;
pub const SLICE: Gui = art::STOCK_KEEPER_CATEGORY;
pub const FOOTER: Gui = art::STOCK_KEEPER_CATEGORY_FOOTER;
pub const EDIT_BODY: Gui = art::STOCK_KEEPER_CATEGORY_EDIT;
pub const WINDOW_WIDTH: i32 = 192;
pub const WINDOW_HEIGHT: i32 = SLICE.h * SLICES + 18 + 33;

/// A rectangle by corner and size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Area {
    pub fn has(&self, p: [f32; 2]) -> bool {
        p[0] >= self.x as f32 && p[0] < (self.x + self.w) as f32 && p[1] >= self.y as f32 && p[1] < (self.y + self.h) as f32
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub left: i32,
    pub top: i32,
}

/// What a point on the card list is over (`action`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Edit(usize),
    Delete(usize),
    Up(usize),
    Down(usize),
    New,
}

impl Layout {
    pub fn new(screen: [i32; 2]) -> Layout {
        Layout { left: (screen[0] - WINDOW_WIDTH) / 2, top: (screen[1] - WINDOW_HEIGHT) / 2 }
    }

    pub fn confirm(&self) -> Area {
        Area { x: self.left + WINDOW_WIDTH - 25, y: self.top + WINDOW_HEIGHT - 25, w: 18, h: 18 }
    }
    pub fn editor_confirm(&self) -> Area {
        Area { x: self.left + 36 + 131, y: self.top + 59, w: 18, h: 18 }
    }
    pub fn name_box(&self) -> Area {
        Area { x: self.left + 47, y: self.top + 28, w: 124, h: 10 }
    }
    /// The filter slot of the editor.
    pub fn slot(&self) -> Area {
        Area { x: self.left + 16, y: self.top + 24, w: 16, h: 16 }
    }
    /// `renderPlayerInventory(leftPos + 10, topPos + 88)`.
    pub fn inventory_picture(&self) -> (i32, i32) {
        (self.left + 10, self.top + 88)
    }
    /// Inventory slot `n` (0 to 8 the hotbar, then the three rows) from `addPlayerSlots(18, 106)`.
    pub fn inventory_slot(&self, n: usize) -> Area {
        let (col, row) = if n < 9 { (n as i32, 3) } else { ((n as i32 - 9) % 9, (n as i32 - 9) / 9) };
        let y = self.top + 106 + row * 18 + if row == 3 { 4 } else { 0 };
        Area { x: self.left + 18 + col * 18, y, w: 16, h: 16 }
    }
    pub fn inventory_slot_at(&self, mouse: [f32; 2]) -> Option<usize> {
        (0..INVENTORY_SLOTS).find(|n| self.inventory_slot(*n).has(mouse))
    }
    /// Where the 3x tall Stock Ticker is drawn.
    pub fn ticker_item(&self) -> (i32, i32) {
        (self.left + WINDOW_WIDTH + 12, self.top + WINDOW_HEIGHT - 39)
    }
    /// The scissor around the cards (`enableScissor`): `[x, y, w, h]`.
    pub fn clip(&self) -> [f32; 4] {
        [(self.left + 3) as f32, (self.top + 16) as f32, 184.0, (SLICE.h * SLICES + 3) as f32]
    }
    /// Where the title is centred.
    pub fn title_centre(&self) -> i32 {
        self.left + SLICE.w / 2
    }

    /// The window as it is while the list shows: header, four slices, footer, and the "says" tab on the right.
    pub fn background(&self) -> Vec<Blit> {
        let mut y = self.top;
        let mut out = vec![HEADER.render(self.left, y)];
        y += HEADER.h;
        for _ in 0..SLICES {
            out.push(SLICE.render(self.left, y));
            y += SLICE.h;
        }
        out.push(FOOTER.render(self.left, y));
        out.push(art::STOCK_KEEPER_CATEGORY_SAYS.render(self.left + WINDOW_WIDTH - 6, y + 7));
        out
    }

    /// The window of the editor, over the list: header, the edit body, footer.
    pub fn editor_background(&self) -> Vec<Blit> {
        let mut y = self.top - 5;
        let mut out = vec![HEADER.render(self.left, y)];
        y += HEADER.h;
        out.push(EDIT_BODY.render(self.left, y));
        y += EDIT_BODY.h;
        out.push(FOOTER.render(self.left, y));
        out
    }

    /// Where card `i` is when the list is scrolled by `scroll` pixels (`renderCategories`: from 25 down, one `CARD_HEADER` each).
    pub fn card_y(&self, i: usize, scroll: f32) -> i32 {
        self.top + 25 + i as i32 * CARD_HEADER - scroll.round() as i32
    }
    /// Where the "new category" button is.
    pub fn new_button_y(&self, count: usize, scroll: f32) -> i32 {
        self.card_y(count, scroll)
    }
}

// --- the editor -------------------------------------------------------------------------------------------------------

/// Where a category's filter comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The category the ticker already had at this place of its old list.
    Existing(usize),
    /// The inventory slot it is taken from when the screen closes.
    Taken(usize),
}

/// A category in the editor's list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub source: Source,
    pub id: String,
    /// What the card shows (the filter's hover name).
    pub name: String,
    /// The custom name typed in the editor: sent to the server.
    pub rename: Option<String>,
}

impl Item {
    pub fn is_empty(&self) -> bool {
        self.id.is_empty()
    }

    /// `getHoverName().getString(20)` with `...` after a cut name; the placeholder for an empty slot.
    pub fn card_text(&self) -> String {
        if self.is_empty() {
            return EMPTY_NAME.to_owned();
        }
        let cut: String = self.name.chars().take(20).collect();
        let cut = cut.trim_end().to_owned();
        if self.name.chars().count() > 20 { format!("{cut}...") } else { cut }
    }
}

/// The editor of one category (`startEditing` to `stopEditing`).
#[derive(Clone, Debug)]
pub struct Editing {
    /// The place in the list; none for a new category.
    pub index: Option<usize>,
    pub slot: Option<Item>,
    pub name: TextField,
    original: String,
}

/// What a click or key asks of the glue.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub cues: Vec<Cue>,
    /// The screen closes (and says the list).
    pub close: bool,
    pub handled: bool,
}

#[derive(Clone, Debug)]
pub struct Editor {
    pub ticker: [i32; 3],
    pub items: Vec<Item>,
    pub inventory: Vec<Option<InvSlot>>,
    pub scroll: Scroll,
    pub editing: Option<Editing>,
}

impl Editor {
    pub fn new(open: Open) -> Editor {
        Editor {
            ticker: open.ticker,
            items: open
                .entries
                .into_iter()
                .enumerate()
                .map(|(i, e)| Item { source: Source::Existing(i), id: e.id, name: e.name, rename: None })
                .collect(),
            inventory: open.inventory,
            scroll: Scroll::default(),
            editing: None,
        }
    }

    /// `action`: what the point is over on the list, with the list scrolled by `scroll` pixels. A port of its arithmetic.
    pub fn hit(&self, layout: &Layout, mouse: [f32; 2]) -> Option<Hit> {
        if self.editing.is_some() {
            return None;
        }
        let (mx, my) = (mouse[0] as i32, mouse[1] as i32);
        // Prevent actions outside the window for them.
        if mx < layout.left || mx >= layout.left + WINDOW_WIDTH || my < layout.top + 15 || my >= layout.top + 99 {
            return None;
        }
        let mut x = mx - layout.left - 20;
        let mut y = my - layout.top - 24;
        if !(0..196).contains(&x) || !(0..143).contains(&y) {
            return None;
        }
        y += self.scroll.value as i32;
        let n = self.items.len();
        for i in 0..n {
            if y >= CARD_HEADER {
                y -= CARD_HEADER;
                if y < 0 {
                    return None;
                }
                continue;
            }
            let field = 140;
            if x > 0 && x <= field && y > 0 && y <= 16 {
                return Some(Hit::Edit(i));
            }
            if x > field && x <= field + 16 && y > 0 && y <= 16 {
                return Some(Hit::Delete(i));
            }
            if x > 158 && x < 170 {
                if y > 2 && y <= 10 && i > 0 {
                    return Some(Hit::Up(i));
                }
                if y > 10 && y <= 22 && i < n - 1 {
                    return Some(Hit::Down(i));
                }
            }
            x -= 18;
            y -= 28;
            if x < 0 || y < 0 || x > 160 {
                return None;
            }
        }
        if x > 0 && x <= 16 && y > 0 && y <= 16 {
            return Some(Hit::New);
        }
        None
    }

    /// `startEditing`: the box shows the category's name (`New Category` for a new or empty one).
    pub fn start_editing(&mut self, index: Option<usize>) {
        let item = index.and_then(|i| self.items.get(i)).cloned();
        let shown = match &item {
            Some(item) if !item.is_empty() => item.name.clone(),
            _ => NEW_CATEGORY.to_owned(),
        };
        let mut name = TextField::new(NAME_LENGTH);
        name.set(&shown);
        self.editing = Some(Editing { index, slot: item.filter(|i| !i.is_empty()), name, original: shown });
    }

    /// `stopEditing`: an empty slot removes the category; a filter in it is kept, named as the box says.
    pub fn stop_editing(&mut self) {
        let Some(editing) = self.editing.take() else { return };
        match (editing.slot, editing.index) {
            (None, Some(index)) => {
                if index < self.items.len() {
                    self.items.remove(index);
                }
            }
            (None, None) => {}
            (Some(mut item), index) => {
                let value = editing.name.value();
                let changed = index.is_none() || value != editing.original;
                if changed {
                    item.name = if value.trim().is_empty() { title_of(&item.id) } else { value.clone() };
                    item.rename = Some(if value.trim().is_empty() { String::new() } else { value });
                }
                match index {
                    Some(index) if index < self.items.len() => self.items[index] = item,
                    _ => self.items.push(item),
                }
            }
        }
        let max = self.max_scroll();
        self.scroll.clamp(max.max(0.0).ceil() as i32);
    }

    /// `mouseScrolled`'s limit: `40 - (3 + 80) + categories * 20 + 24`.
    pub fn max_scroll(&self) -> f32 {
        (40 - (3 + SLICE.h * SLICES) + self.items.len() as i32 * CARD_HEADER + 24) as f32
    }

    pub fn wheel(&mut self, scroll_y: f64) {
        if self.editing.is_some() {
            return;
        }
        let max = self.max_scroll();
        if max > 0.0 {
            let target = (self.scroll.target - (scroll_y * 12.0) as f32).clamp(0.0, max);
            self.scroll.chase(target.trunc(), 0.7);
        } else {
            self.scroll.chase(0.0, 0.7);
        }
    }

    /// Whether inventory slot `n` holds a filter that can go in a category and that no category already takes.
    pub fn available(&self, n: usize) -> bool {
        let Some(Some(stack)) = self.inventory.get(n) else { return false };
        if !is_category_filter(&stack.id) {
            return false;
        }
        let taken = |item: &Item| item.source == Source::Taken(n);
        !self.items.iter().any(taken) && !self.editing.as_ref().and_then(|e| e.slot.as_ref()).is_some_and(taken)
    }

    /// A click on a filter of the inventory picture: it goes in the editor's slot.
    pub fn put_in_slot(&mut self, n: usize) -> bool {
        if !self.available(n) {
            return false;
        }
        let Some(Some(stack)) = self.inventory.get(n).cloned() else { return false };
        let Some(editing) = self.editing.as_mut() else { return false };
        let name = if stack.name.is_empty() { title_of(&stack.id) } else { stack.name.clone() };
        editing.slot = Some(Item { source: Source::Taken(n), id: stack.id, name: name.clone(), rename: None });
        // `containerTick`: a box still on the default text takes the filter's own name.
        if editing.name.value() == NEW_CATEGORY && !stack.name.is_empty() {
            editing.name.set(&name);
            editing.original = name;
        }
        true
    }

    /// `mouseClicked`.
    pub fn click(&mut self, layout: &Layout, mouse: [f32; 2], button: i32) -> Outcome {
        let mut out = Outcome { handled: true, ..Outcome::default() };
        let lmb = button == 0;
        if self.editing.is_some() {
            if lmb && layout.editor_confirm().has(mouse) {
                self.stop_editing();
                out.cues.push(Cue::Click);
                return out;
            }
            if lmb && layout.name_box().has(mouse) {
                if let Some(e) = self.editing.as_mut() {
                    let was = e.name.focused;
                    e.name.focus(true);
                    if !was {
                        e.name.select_all();
                    }
                }
                return out;
            }
            if lmb && layout.slot().has(mouse) {
                if let Some(e) = self.editing.as_mut() {
                    e.slot = None;
                }
                return out;
            }
            if lmb && let Some(n) = layout.inventory_slot_at(mouse) {
                self.put_in_slot(n);
                return out;
            }
            if let Some(e) = self.editing.as_mut() {
                e.name.focus(false);
            }
            return out;
        }
        if lmb && layout.confirm().has(mouse) {
            out.close = true;
            out.cues.push(Cue::Click);
            return out;
        }
        let hit = self.hit(layout, mouse);
        let Some(hit) = hit else {
            out.handled = false;
            return out;
        };
        // Any hit on the list clicks, but only the left button acts.
        out.cues.push(Cue::Click);
        if !lmb {
            return out;
        }
        self.act(hit, false);
        out
    }

    /// What a left click on a card does; `shift` moves to the end of the list.
    pub fn act(&mut self, hit: Hit, shift: bool) {
        match hit {
            Hit::Edit(i) => self.start_editing(Some(i)),
            Hit::Delete(i) => {
                if i < self.items.len() {
                    self.items.remove(i);
                }
            }
            Hit::Up(i) => {
                if i > 0 && i < self.items.len() {
                    let item = self.items.remove(i);
                    self.items.insert(if shift { 0 } else { i - 1 }, item);
                }
            }
            Hit::Down(i) => {
                if i < self.items.len() {
                    let item = self.items.remove(i);
                    let at = if shift { self.items.len() } else { i + 1 };
                    self.items.insert(at.min(self.items.len()), item);
                }
            }
            Hit::New => self.start_editing(None),
        }
        let max = self.max_scroll();
        self.scroll.clamp(max.max(0.0).ceil() as i32);
    }

    /// The tooltip of what the point is over (`action` with a graphics).
    pub fn tooltip(&self, layout: &Layout, mouse: [f32; 2]) -> Option<Vec<String>> {
        if let Some(editing) = &self.editing {
            if layout.slot().has(mouse) && editing.slot.is_none() {
                return Some(vec![
                    "Category Filter".to_owned(),
                    "Place a List or Attribute Filter".to_owned(),
                    "to specify which items are included".to_owned(),
                ]);
            }
            if layout.name_box().has(mouse) && !editing.name.focused {
                return Some(vec!["Category Name".to_owned(), "Left-Click to Edit".to_owned()]);
            }
            return None;
        }
        match self.hit(layout, mouse)? {
            Hit::Edit(i) => {
                let item = self.items.get(i)?;
                Some(vec![if item.is_empty() { EMPTY_NAME.to_owned() } else { item.name.clone() }, "Left-Click to Edit".to_owned()])
            }
            Hit::Delete(_) => Some(vec!["Delete Category".to_owned()]),
            Hit::Up(_) => Some(vec!["Move up".to_owned(), "Shift moves to top".to_owned()]),
            Hit::Down(_) => Some(vec!["Move down".to_owned(), "Shift moves to bottom".to_owned()]),
            Hit::New => Some(vec![NEW_CATEGORY.to_owned()]),
        }
    }

    pub fn char_typed(&mut self, c: char) -> bool {
        match self.editing.as_mut() {
            Some(e) if e.name.focused => {
                e.name.insert(c);
                true
            }
            _ => false,
        }
    }

    /// `keyPressed`: Enter in the box, Escape or the inventory key leave the editor; the box takes the text keys.
    pub fn key(&mut self, key: &str) -> Outcome {
        let mut out = Outcome::default();
        let Some(editing) = self.editing.as_mut() else { return out };
        let enter = key.ends_with("enter");
        let escape = key == "key.keyboard.escape";
        let inventory = key == "key.keyboard.e" && !editing.name.focused;
        if (enter && editing.name.focused) || escape || inventory {
            self.stop_editing();
            out.handled = true;
            return out;
        }
        if editing.name.focused {
            editing.name.key(key);
            out.handled = true;
        }
        out
    }

    /// `containerTick`'s part for the editor: the scroll moves.
    pub fn tick(&mut self) {
        self.scroll.tick();
    }

    /// What the screen says when it closes: the categories in order, each kept or taken.
    pub fn edits(&self) -> Vec<Edit> {
        self.items
            .iter()
            .map(|item| match item.source {
                Source::Existing(index) => Edit::Keep { index: index as u32, rename: item.rename.clone() },
                Source::Taken(slot) => Edit::Take { slot: slot as u32, rename: item.rename.clone() },
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open() -> Open {
        let mut inventory = vec![None; INVENTORY_SLOTS];
        inventory[0] = Some(InvSlot { id: "create:filter".into(), count: 1, name: String::new() });
        inventory[10] = Some(InvSlot { id: "create:attribute_filter".into(), count: 1, name: "Food".into() });
        inventory[11] = Some(InvSlot { id: "minecraft:stone".into(), count: 64, name: String::new() });
        Open {
            ticker: [4, 5, 6],
            entries: vec![
                CategoryEntry { name: "Ores".into(), id: "create:filter".into() },
                CategoryEntry { name: "A very long category name indeed".into(), id: "create:attribute_filter".into() },
                CategoryEntry { name: "Tools".into(), id: "create:filter".into() },
            ],
            inventory,
        }
    }

    fn layout() -> Layout {
        Layout::new([400, 300])
    }

    /// The point of card `i`'s name field, `dy` down in it.
    fn field(l: &Layout, i: usize, x: i32) -> [f32; 2] {
        [(l.left + 20 + x) as f32, (l.top + 24 + i as i32 * CARD_HEADER + 8) as f32]
    }

    #[test]
    fn the_messages_survive_the_wire() {
        let o = open();
        assert_eq!(Open::decode(&o.encode()), Some(o));
        let none = Open { entries: vec![], ..open() };
        assert_eq!(Open::decode(&none.encode()), Some(none));
        let edits = vec![
            Edit::Keep { index: 2, rename: None },
            Edit::Keep { index: 0, rename: Some("Metals".into()) },
            Edit::Take { slot: 10, rename: Some(String::new()) },
            Edit::Take { slot: 3, rename: None },
        ];
        for e in edits {
            assert_eq!(Edit::decode(&e.encode()), Some(e.clone()), "{e:?}");
        }
        assert_eq!(Edit::decode("x\u{1d}1\u{1d}0\u{1d}"), None);
        assert_eq!(Open::decode("1\u{1f}2"), None);
    }

    #[test]
    fn only_filters_can_be_categories() {
        assert!(is_category_filter("create:filter"));
        assert!(is_category_filter("create:attribute_filter"));
        assert!(!is_category_filter("minecraft:stone"));
        assert_eq!(title_of("create:filter"), "List Filter");
    }

    #[test]
    fn the_window_is_four_slices_between_a_header_and_a_footer() {
        assert_eq!((WINDOW_WIDTH, WINDOW_HEIGHT), (192, 131));
        let l = layout();
        assert_eq!((l.left, l.top), (104, 84));
        let bg = l.background();
        assert_eq!(bg.len(), 7);
        assert_eq!(bg[1].dst[1], (l.top + 18) as f32);
        assert_eq!(bg[5].dst[1], (l.top + 98) as f32);
        // The "says" tab sits 6 pixels inside the right edge, 7 below the footer's top.
        assert_eq!(bg[6].dst[..2], [(l.left + 186) as f32, (l.top + 105) as f32]);
        assert_eq!(l.confirm(), Area { x: l.left + 167, y: l.top + 106, w: 18, h: 18 });
    }

    #[test]
    fn the_inventory_picture_has_three_rows_and_a_hotbar() {
        let l = layout();
        assert_eq!(l.inventory_slot(9), Area { x: l.left + 18, y: l.top + 106, w: 16, h: 16 });
        assert_eq!(l.inventory_slot(35), Area { x: l.left + 18 + 8 * 18, y: l.top + 106 + 36, w: 16, h: 16 });
        assert_eq!(l.inventory_slot(0), Area { x: l.left + 18, y: l.top + 106 + 58, w: 16, h: 16 });
        assert_eq!(l.inventory_slot_at([(l.left + 20) as f32, (l.top + 108) as f32]), Some(9));
    }

    #[test]
    fn a_card_is_hit_where_create_hits_it() {
        let e = Editor::new(open());
        let l = layout();
        assert_eq!(e.hit(&l, field(&l, 0, 30)), Some(Hit::Edit(0)));
        assert_eq!(e.hit(&l, field(&l, 2, 30)), Some(Hit::Edit(2)));
        assert_eq!(e.hit(&l, field(&l, 1, 150)), Some(Hit::Delete(1)));
        // The arrows: up at y 3..10 of the card, down at 11..22; none for the ends.
        let arrow = |i: usize, dy: i32| [(l.left + 20 + 165) as f32, (l.top + 24 + i as i32 * CARD_HEADER + dy) as f32];
        assert_eq!(e.hit(&l, arrow(1, 5)), Some(Hit::Up(1)));
        assert_eq!(e.hit(&l, arrow(1, 15)), Some(Hit::Down(1)));
        assert_eq!(e.hit(&l, arrow(0, 5)), None);
        assert_eq!(e.hit(&l, arrow(2, 15)), None);
        // Outside the window and above its list.
        assert_eq!(e.hit(&l, [(l.left - 5) as f32, (l.top + 40) as f32]), None);
        assert_eq!(e.hit(&l, [(l.left + 40) as f32, (l.top + 10) as f32]), None);
    }

    #[test]
    fn the_new_button_comes_after_the_last_card() {
        let mut e = Editor::new(Open { entries: vec![], ..open() });
        let l = layout();
        // With no cards the button is hit 1 to 16 below the list's first row and 1 to 16 over from x = 20.
        assert_eq!(e.hit(&l, [(l.left + 20 + 8) as f32, (l.top + 24 + 8) as f32]), Some(Hit::New));
        e.act(Hit::New, false);
        assert!(e.editing.is_some());
        assert_eq!(e.editing.as_ref().unwrap().name.value(), NEW_CATEGORY);
    }

    #[test]
    fn a_card_moves_by_one_or_to_the_end() {
        let mut e = Editor::new(open());
        e.act(Hit::Down(0), false);
        assert_eq!(e.items.iter().map(|i| i.name.as_str()).collect::<Vec<_>>()[..1], ["A very long category name indeed"]);
        e.act(Hit::Up(2), true);
        assert_eq!(e.items[0].name, "Tools");
        e.act(Hit::Down(0), true);
        assert_eq!(e.items[2].name, "Tools");
        e.act(Hit::Delete(1), false);
        assert_eq!(e.items.len(), 2);
    }

    #[test]
    fn a_long_name_is_cut_on_the_card() {
        let e = Editor::new(open());
        assert_eq!(e.items[0].card_text(), "Ores");
        assert_eq!(e.items[1].card_text(), "A very long category...");
        let empty = Item { source: Source::Existing(9), id: String::new(), name: String::new(), rename: None };
        assert_eq!(empty.card_text(), EMPTY_NAME);
    }

    #[test]
    fn the_editor_takes_a_filter_from_the_inventory_and_names_the_category() {
        let mut e = Editor::new(open());
        let l = layout();
        e.act(Hit::New, false);
        // Only a filter that nothing else uses can go in the slot.
        assert!(!e.put_in_slot(11));
        assert!(!e.put_in_slot(5));
        assert!(e.put_in_slot(10));
        // The filter's own name replaces the default text.
        assert_eq!(e.editing.as_ref().unwrap().name.value(), "Food");
        // Click the name box, type: the text is selected, so typing replaces it.
        e.click(&l, [(l.left + 50) as f32, (l.top + 30) as f32], 0);
        assert!(e.editing.as_ref().unwrap().name.focused);
        e.char_typed('F');
        e.char_typed('o');
        assert_eq!(e.editing.as_ref().unwrap().name.value(), "Fo");
        // Enter in the box confirms the category.
        let out = e.key("key.keyboard.enter");
        assert!(out.handled);
        assert!(e.editing.is_none());
        assert_eq!(e.items.len(), 4);
        assert_eq!(e.items[3].name, "Fo");
        assert_eq!(
            e.edits().last(),
            Some(&Edit::Take { slot: 10, rename: Some("Fo".into()) })
        );
        // The slot is used now.
        assert!(!e.available(10));
        assert!(e.available(0));
    }

    #[test]
    fn an_empty_slot_removes_the_category_and_a_changed_name_renames_it() {
        let mut e = Editor::new(open());
        e.start_editing(Some(0));
        assert_eq!(e.editing.as_ref().unwrap().name.value(), "Ores");
        // Confirmed untouched: nothing to send but the keeping.
        e.stop_editing();
        assert_eq!(e.edits()[0], Edit::Keep { index: 0, rename: None });
        e.start_editing(Some(0));
        e.editing.as_mut().unwrap().name.set("Metals");
        e.stop_editing();
        assert_eq!(e.edits()[0], Edit::Keep { index: 0, rename: Some("Metals".into()) });
        assert_eq!(e.items[0].name, "Metals");
        // A blank name takes the custom name off.
        e.start_editing(Some(0));
        e.editing.as_mut().unwrap().name.set("  ");
        e.stop_editing();
        assert_eq!(e.items[0].name, "List Filter");
        assert_eq!(e.edits()[0], Edit::Keep { index: 0, rename: Some(String::new()) });
        // Clearing the slot drops the category.
        e.start_editing(Some(1));
        e.editing.as_mut().unwrap().slot = None;
        e.stop_editing();
        assert_eq!(e.items.len(), 2);
        assert_eq!(e.edits(), vec![Edit::Keep { index: 0, rename: Some(String::new()) }, Edit::Keep { index: 2, rename: None }]);
    }

    #[test]
    fn a_new_category_with_no_name_typed_is_called_new_category() {
        let mut e = Editor::new(open());
        e.act(Hit::New, false);
        assert!(e.put_in_slot(0));
        e.stop_editing();
        assert_eq!(e.items.last().unwrap().name, NEW_CATEGORY);
        assert_eq!(e.edits().last(), Some(&Edit::Take { slot: 0, rename: Some(NEW_CATEGORY.into()) }));
        // A new one with an empty slot adds nothing.
        e.act(Hit::New, false);
        e.stop_editing();
        assert_eq!(e.items.len(), 4);
    }

    #[test]
    fn the_wheel_scrolls_only_a_list_that_does_not_fit() {
        let mut e = Editor::new(Open { entries: vec![], ..open() });
        e.wheel(-1.0);
        assert_eq!(e.scroll.target, 0.0);
        e.items = (0..8).map(|i| Item { source: Source::Existing(i), id: "create:filter".into(), name: format!("c{i}"), rename: None }).collect();
        // 40 - 83 + 160 + 24 = 141.
        assert_eq!(e.max_scroll(), 141.0);
        e.wheel(-1.0);
        assert_eq!(e.scroll.target, 12.0);
        e.wheel(1.0);
        e.wheel(1.0);
        assert_eq!(e.scroll.target, 0.0);
    }

    #[test]
    fn the_tooltips_say_what_the_point_is_over() {
        let e = Editor::new(open());
        let l = layout();
        assert_eq!(e.tooltip(&l, field(&l, 0, 30)), Some(vec!["Ores".to_owned(), "Left-Click to Edit".to_owned()]));
        assert_eq!(e.tooltip(&l, field(&l, 0, 150)), Some(vec!["Delete Category".to_owned()]));
        assert_eq!(e.tooltip(&l, [0.0, 0.0]), None);
        let mut editing = Editor::new(open());
        editing.act(Hit::New, false);
        assert_eq!(editing.tooltip(&l, [(l.left + 20) as f32, (l.top + 30) as f32]).unwrap()[0], "Category Filter");
    }

    #[test]
    fn the_confirm_button_closes_the_list_and_ignores_the_editor_beneath() {
        let mut e = Editor::new(open());
        let l = layout();
        let out = e.click(&l, [(l.left + 170) as f32, (l.top + 110) as f32], 0);
        assert!(out.close);
        e.act(Hit::Edit(0), false);
        // While editing, the list's confirm is not a button.
        let out = e.click(&l, [(l.left + 170) as f32, (l.top + 110) as f32], 0);
        assert!(!out.close);
        let out = e.click(&l, [(l.left + 170) as f32, (l.top + 62) as f32], 0);
        assert!(e.editing.is_none());
        assert_eq!(out.cues, vec![Cue::Click]);
    }
}
