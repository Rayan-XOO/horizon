//! `ClipboardScreen` as rules: the editor behind the clipboard's window (pages of checklist entries, one of them being typed
//! into), the layout of the board on `clipboard.png`, and the text the client and the server send each other
//! (`ClipboardEditPacket`). The glue (`machines/clipboard_screen.rs`) only reads the keys and the pointer and draws.
//!
//! Differences from Create, for the README:
//! - An entry is one line of text that wraps by width; Shift+Enter (a hard line break inside an entry) is not offered, and
//!   there is no text selection with the pointer or Shift (the cursor moves by the keys and by a click). Ctrl+Enter ends editing.
//! - The `#address` entries' own look (`CLIPBOARD_ADDRESS`) is drawn; there is no copy and paste (the host has no clipboard).
//! - Entry icons (`ClipboardEntry.icon`) are shown and kept, but cannot be set from the screen (Create sets them from the
//!   Clipboard's item tooltips in other mods only).

use super::clipboard::{Content, Entry, MAX_TEXT};

/// `ClipboardScreen`'s window: `setWindowSize(256, 256)`.
pub const WINDOW: i32 = 256;
/// `currentPage` goes from 0 to 50.
pub const LAST_PAGE: usize = 50;
/// What one entry's text may hold on the wire.
pub const MAX_ENTRIES: usize = 40;
/// `validateTextForEntry`: the entries' heights together stay under this.
pub const BOARD_HEIGHT: i32 = 185;
/// The width of an entry's text, and with an icon.
pub const TEXT_WIDTH: f32 = 150.0;
pub const TEXT_WIDTH_ICON: f32 = 130.0;
/// A line of text, and the least an entry takes.
pub const LINE: i32 = 9;
pub const MIN_ENTRY: i32 = 12;

/// The window's top left corner for a GUI of this size: `guiLeft`, and `guiTop - 8` (what `renderWindow` calls `y`).
pub fn corner(width: i32, height: i32) -> (i32, i32) {
    ((width - WINDOW) / 2, (height - WINDOW) / 2 - 8)
}

/// Positions in the window (relative to [`corner`]).
pub mod at {
    pub const PAGE_INDICATOR: (i32, i32) = (150, 9);
    pub const CLEAR_BUTTON: (i32, i32) = (234, 153);
    pub const CLOSE_BUTTON: (i32, i32) = (234, 175);
    pub const FORWARD: (i32, i32) = (176, 229);
    pub const BACKWARD: (i32, i32) = (53, 229);
    /// The page buttons are `PageButton`s: 23 x 13.
    pub const PAGE_BUTTON: (i32, i32) = (23, 13);
    /// The checkbox column and the text start.
    pub const CHECKBOX: (i32, i32) = (45, 51);
    pub const TEXT_X: i32 = 58;
    pub const TEXT_Y: i32 = 50;
    pub const ICON_X: i32 = 54;
    pub const ADDRESS: (i32, i32) = (44, 50);
}

/// `mouse - (guiLeft + 35, guiTop + 41)`: where the board's hit area starts, from the window's corner.
pub const HIT_ORIGIN: (i32, i32) = (35, 49);
/// The board's hit area: 183 across and 190 down, the checkbox column the first 20.
pub const HIT_SIZE: (i32, i32) = (183, 190);
pub const CHECK_COLUMN: i32 = 20;

/// The colours: `0x311A00` text, `0x31B25D` ticked, `0x8D7F6B` the empty box, `0x43ffffff` the page number.
pub mod colour {
    pub const TEXT: u32 = 0x311A00;
    pub const TICKED: u32 = 0x31B25D;
    pub const BOX: u32 = 0x8D7F6B;
    pub const BOX_TICKED: u32 = 0x668D7F6B;
    pub const PAGE_NUMBER: u32 = 0x43FFFFFF;
    pub const SELECTION: u32 = 0xA0_4C7FFF;
}

/// `entry.text` starts with `#` and has something after it: an address, drawn on its own plate.
pub fn is_address(text: &str) -> bool {
    text.strip_prefix('#').is_some_and(|rest| !rest.trim().is_empty())
}

/// The text of an address without its `#` and the space after it.
pub fn address_text(text: &str) -> &str {
    text.strip_prefix('#').map_or(text, str::trim_start)
}

/// `Font.split` of one entry: char ranges `[start, end)` of each line, breaking at the last space that fits (the space
/// itself is dropped) or at the character that doesn't. An empty text has no lines.
pub fn split_lines(text: &str, width: f32, measure: &dyn Fn(&str) -> f32) -> Vec<(usize, usize)> {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let mut lines = Vec::new();
    if n == 0 {
        return lines;
    }
    let (mut start, mut i) = (0usize, 0usize);
    let mut last_space: Option<usize> = None;
    while i < n {
        if chars[i] == ' ' {
            last_space = Some(i);
        }
        let piece: String = chars[start..=i].iter().collect();
        if i > start && measure(&piece) > width {
            if let Some(space) = last_space.filter(|s| *s > start) {
                lines.push((start, space));
                start = space + 1;
            } else {
                lines.push((start, i));
                start = i;
            }
            last_space = None;
            i = start;
            continue;
        }
        i += 1;
    }
    lines.push((start, n));
    lines
}

/// The line of `lines` the cursor at char index `cursor` is on (the last when it is past the end).
pub fn line_of(lines: &[(usize, usize)], cursor: usize) -> usize {
    for (i, (_, end)) in lines.iter().enumerate() {
        let next_start = lines.get(i + 1).map_or(usize::MAX, |l| l.0);
        if cursor < next_start && cursor <= *end {
            return i;
        }
    }
    lines.len().saturating_sub(1)
}

/// The char index nearest to `x` pixels along a line of `text` (`StringSplitter.plainIndexAtWidth`).
pub fn index_at(text: &str, range: (usize, usize), x: f32, measure: &dyn Fn(&str) -> f32) -> usize {
    let chars: Vec<char> = text.chars().collect();
    let (start, end) = range;
    let mut best = start;
    for i in start..=end.min(chars.len()) {
        let before: String = chars[start..i].iter().collect();
        if measure(&before) <= x {
            best = i;
        } else {
            break;
        }
    }
    best
}

/// The window's editing state: `pages`, `currentEntries`, `editingIndex`, the cursor.
#[derive(Clone, Debug, PartialEq)]
pub struct Editor {
    pub pages: Vec<Vec<Entry>>,
    pub page: usize,
    /// `editingIndex`: the entry being typed into.
    pub editing: Option<usize>,
    pub cursor: usize,
    pub read_only: bool,
    /// Something changed since it was last sent.
    pub dirty: bool,
}

/// What a click on a checkbox did: the entry's new state, for the sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ticked {
    Checked,
    Cleared,
}

impl Editor {
    /// `reopenWith`: the content's pages, the page it was left at, an empty first entry to type into.
    pub fn new(content: &Content) -> Editor {
        let mut pages = content.pages.clone();
        if pages.is_empty() {
            pages.push(Vec::new());
        }
        let page = content.page.min(pages.len() - 1);
        let mut e = Editor { pages, page, editing: None, cursor: 0, read_only: content.read_only, dirty: false };
        if e.entries().is_empty() {
            e.pages[page].push(Entry::default());
            if !e.read_only {
                e.editing = Some(0);
            }
        }
        e
    }

    pub fn entries(&self) -> &[Entry] {
        &self.pages[self.page]
    }

    fn entries_mut(&mut self) -> &mut Vec<Entry> {
        &mut self.pages[self.page]
    }

    pub fn text(&self, i: usize) -> &str {
        self.entries().get(i).map_or("", |e| e.text.as_str())
    }

    fn width_of(entry: &Entry) -> f32 {
        if entry.icon.is_some() { TEXT_WIDTH_ICON } else { TEXT_WIDTH }
    }

    /// `Math.max(12, lines * 9 + 3)`, with the width an icon takes.
    pub fn entry_height(entry: &Entry, text: &str, measure: &dyn Fn(&str) -> f32) -> i32 {
        let lines = split_lines(text, Self::width_of(entry), measure).len() as i32;
        MIN_ENTRY.max(lines * LINE + 3)
    }

    /// `validateTextForEntry`: with entry `i` holding `new_text`, the board's entries still fit.
    pub fn fits(&self, i: usize, new_text: &str, measure: &dyn Fn(&str) -> f32) -> bool {
        let mut total = 0;
        for (j, entry) in self.entries().iter().enumerate() {
            let text = if j == i { new_text } else { entry.text.as_str() };
            total += MIN_ENTRY.max(split_lines(text, TEXT_WIDTH, measure).len() as i32 * LINE + 3);
        }
        total < BOARD_HEIGHT
    }

    /// `yOffsetOfEditingEntry`: the height of the entries above the one being edited.
    pub fn offset_of(&self, i: usize, measure: &dyn Fn(&str) -> f32) -> i32 {
        self.entries()[..i.min(self.entries().len())]
            .iter()
            .map(|e| MIN_ENTRY.max(split_lines(&e.text, TEXT_WIDTH, measure).len() as i32 * LINE + 3))
            .sum()
    }

    /// The entry under the pointer at `(mx, my)` relative to the window's corner (`tick`'s hover). `Some((entry, on_checkbox))`;
    /// an entry one past the last means the empty room below them. None outside the board.
    pub fn hovered(&self, mx: i32, my: i32, measure: &dyn Fn(&str) -> f32) -> Option<(usize, bool)> {
        let (mx, my) = (mx - HIT_ORIGIN.0, my - HIT_ORIGIN.1);
        if !(mx > 0 && mx < HIT_SIZE.0 && my > 0 && my < HIT_SIZE.1) {
            return None;
        }
        let check = mx < CHECK_COLUMN;
        let mut total = 0;
        for (i, entry) in self.entries().iter().enumerate() {
            total += Self::entry_height(entry, &entry.text, measure);
            if total > my {
                return Some((i, check));
            }
        }
        Some((self.entries().len(), check))
    }

    fn chars(&self) -> Vec<char> {
        self.editing.map(|i| self.text(i).chars().collect()).unwrap_or_default()
    }

    fn set_text(&mut self, text: String) {
        if let Some(i) = self.editing {
            self.entries_mut()[i].text = text;
            self.dirty = true;
        }
    }

    // --- typing -------------------------------------------------------------------------------------------------

    /// `charTyped`: a character at the cursor when the board still fits.
    pub fn type_char(&mut self, c: char, measure: &dyn Fn(&str) -> f32) -> bool {
        let Some(i) = self.editing else { return false };
        if c.is_control() || self.read_only {
            return false;
        }
        let mut chars = self.chars();
        if chars.len() >= MAX_TEXT {
            return false;
        }
        chars.insert(self.cursor.min(chars.len()), c);
        let text: String = chars.iter().collect();
        if !self.fits(i, &text, measure) {
            return false;
        }
        self.cursor = self.cursor.min(chars.len() - 1) + 1;
        self.set_text(text);
        true
    }

    /// Backspace: a char, or the whole empty entry (the one above is then edited).
    pub fn backspace(&mut self, ctrl: bool) {
        let Some(i) = self.editing else { return };
        let mut chars = self.chars();
        if chars.is_empty() && self.entries().len() > 1 {
            self.entries_mut().remove(i);
            self.editing = Some(i.saturating_sub(1));
            self.cursor = self.text(i.saturating_sub(1)).chars().count();
            self.dirty = true;
            return;
        }
        let from = if ctrl { word_start(&chars, self.cursor) } else { self.cursor.saturating_sub(1) };
        if from < self.cursor {
            chars.drain(from..self.cursor);
            self.cursor = from;
            self.set_text(chars.iter().collect());
        }
    }

    pub fn delete(&mut self, ctrl: bool) {
        if self.editing.is_none() {
            return;
        }
        let mut chars = self.chars();
        let to = if ctrl { word_end(&chars, self.cursor) } else { (self.cursor + 1).min(chars.len()) };
        if to > self.cursor {
            chars.drain(self.cursor..to);
            self.set_text(chars.iter().collect());
        }
    }

    pub fn left(&mut self, ctrl: bool) {
        let chars = self.chars();
        self.cursor = if ctrl { word_start(&chars, self.cursor) } else { self.cursor.saturating_sub(1) };
    }

    pub fn right(&mut self, ctrl: bool) {
        let chars = self.chars();
        self.cursor = if ctrl { word_end(&chars, self.cursor) } else { (self.cursor + 1).min(chars.len()) };
    }

    pub fn home(&mut self, measure: &dyn Fn(&str) -> f32) {
        if let Some(i) = self.editing {
            let lines = split_lines(self.text(i), TEXT_WIDTH, measure);
            if !lines.is_empty() {
                self.cursor = lines[line_of(&lines, self.cursor)].0;
            }
        }
    }

    pub fn end(&mut self, measure: &dyn Fn(&str) -> f32) {
        if let Some(i) = self.editing {
            let lines = split_lines(self.text(i), TEXT_WIDTH, measure);
            if !lines.is_empty() {
                self.cursor = lines[line_of(&lines, self.cursor)].1;
            }
        }
    }

    /// Up and down (`changeLine`): to the same distance along the line above or below.
    pub fn change_line(&mut self, by: i32, measure: &dyn Fn(&str) -> f32) {
        let Some(i) = self.editing else { return };
        let text = self.text(i).to_owned();
        let lines = split_lines(&text, TEXT_WIDTH, measure);
        if lines.is_empty() {
            return;
        }
        let here = line_of(&lines, self.cursor);
        let target = here as i32 + by;
        if target < 0 || target >= lines.len() as i32 {
            return;
        }
        let chars: Vec<char> = text.chars().collect();
        let before: String = chars[lines[here].0..self.cursor.clamp(lines[here].0, chars.len())].iter().collect();
        self.cursor = index_at(&text, lines[target as usize], measure(&before), measure);
    }

    /// Enter: a new entry under this one (unless the next one is empty already), and the cursor in it; undone when the board
    /// would not fit. Ctrl+Enter: stop editing.
    pub fn enter(&mut self, ctrl: bool, measure: &dyn Fn(&str) -> f32) {
        let Some(i) = self.editing else { return };
        if ctrl {
            self.editing = None;
            return;
        }
        let next_filled = self.entries().get(i + 1).is_none_or(|e| !e.text.is_empty());
        if next_filled {
            self.entries_mut().insert(i + 1, Entry::default());
            self.dirty = true;
        }
        let moved = i + 1;
        if self.fits(moved, " ", measure) {
            self.editing = Some(moved);
            self.cursor = 0;
        } else if next_filled {
            self.entries_mut().remove(moved);
        }
    }

    // --- clicks ---------------------------------------------------------------------------------------------------

    /// `mouseClicked` on the board at an entry: the checkbox ticks it; the text starts editing it (a new entry below the last).
    pub fn click(&mut self, entry: usize, on_checkbox: bool, measure: &dyn Fn(&str) -> f32) -> Option<Ticked> {
        if on_checkbox {
            self.editing = None;
            let e = self.entries_mut().get_mut(entry)?;
            e.checked = !e.checked;
            let now = e.checked;
            self.dirty = true;
            return Some(if now { Ticked::Checked } else { Ticked::Cleared });
        }
        if self.read_only || self.editing == Some(entry) {
            return None;
        }
        self.editing = Some(entry);
        if entry >= self.entries().len() {
            self.entries_mut().push(Entry::default());
            if !self.fits(entry, " ", measure) {
                self.entries_mut().pop();
                self.editing = None;
                return None;
            }
            self.dirty = true;
        }
        self.cursor = self.text(entry).chars().count();
        None
    }

    /// A click inside the entry being edited: the cursor goes to the character under `(x, y)` (relative to the entry's text).
    pub fn click_in_text(&mut self, x: f32, y: i32, measure: &dyn Fn(&str) -> f32) {
        let Some(i) = self.editing else { return };
        let text = self.text(i).to_owned();
        let lines = split_lines(&text, TEXT_WIDTH, measure);
        if lines.is_empty() {
            self.cursor = 0;
            return;
        }
        let line = (y.max(0) / LINE).min(lines.len() as i32 - 1) as usize;
        self.cursor = index_at(&text, lines[line], x, measure);
    }

    /// `I_CLEAR_CHECKED`: every ticked entry goes; an empty page keeps an empty entry.
    pub fn clear_checked(&mut self) {
        self.editing = None;
        self.entries_mut().retain(|e| !e.checked);
        if self.entries().is_empty() {
            self.entries_mut().push(Entry::default());
        }
        self.dirty = true;
    }

    // --- pages ----------------------------------------------------------------------------------------------------

    pub fn can_go_forward(&self) -> bool {
        self.page < LAST_PAGE && (!self.read_only || self.page + 1 < self.pages.len())
    }

    pub fn can_go_back(&self) -> bool {
        self.page > 0
    }

    /// `changePage`: turning past the last page adds one; a page left empty on the way back goes.
    pub fn change_page(&mut self, next: bool) {
        let before = self.page;
        self.page = (self.page as i32 + if next { 1 } else { -1 }).clamp(0, LAST_PAGE as i32) as usize;
        if self.page == before {
            return;
        }
        self.editing = None;
        if self.pages.len() <= self.page {
            if self.read_only {
                self.page = before;
                return;
            }
            self.pages.push(Vec::new());
        }
        if self.entries().is_empty() {
            self.entries_mut().push(Entry::default());
            if !self.read_only {
                self.editing = Some(0);
                self.cursor = 0;
            }
        }
        if !next && self.pages.get(self.page + 1).is_some_and(|p| p.iter().all(|e| e.text.trim().is_empty())) {
            self.pages.remove(self.page + 1);
        }
    }

    /// `removed()`: blank entries and empty pages are dropped, the page left open is remembered.
    pub fn finish(&self) -> Content {
        let open = &self.pages[self.page];
        let mut pages = Vec::new();
        let mut page = 0;
        for (i, p) in self.pages.iter().enumerate() {
            let kept: Vec<Entry> = p.iter().filter(|e| !e.text.trim().is_empty()).cloned().collect();
            if std::ptr::eq(p, open) && !kept.is_empty() {
                page = pages.len();
            }
            let _ = i;
            if !kept.is_empty() {
                pages.push(kept);
            }
        }
        Content { pages, read_only: self.read_only, page }
    }
}

fn word_start(chars: &[char], from: usize) -> usize {
    let mut i = from.min(chars.len());
    while i > 0 && chars[i - 1] == ' ' {
        i -= 1;
    }
    while i > 0 && chars[i - 1] != ' ' {
        i -= 1;
    }
    i
}

fn word_end(chars: &[char], from: usize) -> usize {
    let mut i = from.min(chars.len());
    while i < chars.len() && chars[i] == ' ' {
        i += 1;
    }
    while i < chars.len() && chars[i] != ' ' {
        i += 1;
    }
    i
}

// --- the wire -----------------------------------------------------------------------------------------------------------

const FS: char = '\u{1c}';
const GS: char = '\u{1d}';
const RS: char = '\u{1e}';
const US: char = '\u{1f}';

/// Where an open clipboard is: the one in the player's main hand, or a placed one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Held,
    Block([i32; 3]),
}

fn clean(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(MAX_TEXT).collect()
}

/// `target FS read_only FS page FS pages`; the pages are separated by `GS`, the entries by `RS`, an entry's fields by `US`.
pub fn encode(target: Target, content: &Content) -> String {
    let pages: Vec<String> = content
        .pages
        .iter()
        .map(|page| {
            page.iter()
                .map(|e| {
                    let (icon, amount) = e.icon.clone().unwrap_or_default();
                    format!("{}{US}{}{US}{}{US}{}", u8::from(e.checked), clean(&e.text), clean(&icon), amount)
                })
                .collect::<Vec<_>>()
                .join(&RS.to_string())
        })
        .collect();
    let target = match target {
        Target::Held => "held".to_owned(),
        Target::Block([x, y, z]) => format!("{x} {y} {z}"),
    };
    format!("{target}{FS}{}{FS}{}{FS}{}", u8::from(content.read_only), content.page, pages.join(&GS.to_string()))
}

/// The reverse, with the limits a server needs: at most 51 pages of 40 entries.
pub fn decode(text: &str) -> Option<(Target, Content)> {
    let mut parts = text.splitn(4, FS);
    let target = parts.next()?;
    let target = if target == "held" {
        Target::Held
    } else {
        let mut n = target.split(' ').map(|n| n.parse::<i32>().ok());
        Target::Block([n.next()??, n.next()??, n.next()??])
    };
    let read_only = parts.next()? == "1";
    let page: usize = parts.next()?.parse().ok()?;
    let pages_text = parts.next()?;
    let mut pages = Vec::new();
    if !pages_text.is_empty() {
        for p in pages_text.split(GS).take(LAST_PAGE + 1) {
            let mut entries = Vec::new();
            if !p.is_empty() {
                for e in p.split(RS).take(MAX_ENTRIES) {
                    let mut f = e.split(US);
                    let checked = f.next()? == "1";
                    let text = clean(f.next()?);
                    let icon = clean(f.next().unwrap_or(""));
                    let amount: i32 = f.next().and_then(|a| a.parse().ok()).unwrap_or(0);
                    entries.push(Entry { checked, text, icon: (!icon.is_empty()).then_some((icon, amount)) });
                }
            }
            pages.push(entries);
        }
    }
    Some((target, Content { pages, read_only, page: page.min(LAST_PAGE) }))
}

/// What a server does with an edit: refused when the clipboard it holds is read only (only the page it was left at may change).
pub fn accept(existing: &Content, sent: Content) -> Option<Content> {
    if existing.read_only {
        return (sent.pages == existing.pages).then(|| Content { page: sent.page.min(existing.pages.len().saturating_sub(1)), ..existing.clone() });
    }
    let mut sent = sent;
    sent.read_only = false;
    Some(sent)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every character is 6 pixels wide.
    fn m(s: &str) -> f32 {
        s.chars().count() as f32 * 6.0
    }

    fn entry(text: &str) -> Entry {
        Entry { checked: false, text: text.into(), icon: None }
    }

    fn editor(texts: &[&str]) -> Editor {
        Editor::new(&Content { pages: vec![texts.iter().map(|t| entry(t)).collect()], read_only: false, page: 0 })
    }

    #[test]
    fn an_empty_clipboard_opens_editing_a_blank_entry() {
        let e = Editor::new(&Content::default());
        assert_eq!(e.editing, Some(0));
        assert_eq!(e.entries().len(), 1);
        let ro = Editor::new(&Content { read_only: true, ..Content::default() });
        assert_eq!(ro.editing, None);
    }

    #[test]
    fn text_wraps_at_spaces_and_hard_breaks_long_words() {
        // 150 px is 25 characters here.
        assert_eq!(split_lines("", 150.0, &m), vec![]);
        assert_eq!(split_lines("short", 150.0, &m), vec![(0, 5)]);
        let lines = split_lines("aaaa bbbb cccc dddd eeee ffff gggg", 150.0, &m);
        assert_eq!(lines, vec![(0, 24), (25, 34)]);
        let hard = split_lines(&"x".repeat(60), 150.0, &m);
        assert_eq!(hard, vec![(0, 25), (25, 50), (50, 60)]);
    }

    #[test]
    fn the_cursor_finds_its_line() {
        let lines = split_lines("aaaa bbbb cccc dddd eeee ffff gggg", 150.0, &m);
        assert_eq!(line_of(&lines, 3), 0);
        assert_eq!(line_of(&lines, 24), 0);
        assert_eq!(line_of(&lines, 25), 1);
        assert_eq!(line_of(&lines, 34), 1);
        let hard = split_lines(&"x".repeat(60), 150.0, &m);
        assert_eq!(line_of(&hard, 25), 1);
        assert_eq!(index_at("hello world", (0, 11), 20.0, &m), 3);
    }

    #[test]
    fn typing_moves_the_cursor_and_stops_when_the_board_is_full() {
        let mut e = editor(&[""]);
        e.editing = Some(0);
        for c in "milk".chars() {
            assert!(e.type_char(c, &m));
        }
        assert_eq!(e.text(0), "milk");
        assert_eq!(e.cursor, 4);
        e.left(false);
        e.type_char('X', &m);
        assert_eq!(e.text(0), "milXk");
        assert!(!e.type_char('\n', &m));
        // Seven entries of one line each fill the board (7 * 12 = 84 < 185); entries of three lines do not.
        let long = "x".repeat(70);
        let mut full = editor(&[&long, &long, &long, &long, &long, &long]);
        full.editing = Some(0);
        assert!(!full.fits(0, &"x".repeat(80), &m));
        assert!(full.fits(0, "x", &m));
    }

    #[test]
    fn backspace_removes_a_char_then_an_empty_entry() {
        let mut e = editor(&["a", "bc"]);
        e.editing = Some(1);
        e.cursor = 2;
        e.backspace(false);
        assert_eq!(e.text(1), "b");
        e.backspace(false);
        e.backspace(false);
        assert_eq!(e.entries().len(), 1);
        assert_eq!(e.editing, Some(0));
        assert_eq!(e.cursor, 1);
        // The last entry is never removed.
        e.backspace(false);
        e.backspace(false);
        assert_eq!(e.entries().len(), 1);
    }

    #[test]
    fn word_keys_jump_over_words() {
        let mut e = editor(&["one two three"]);
        e.editing = Some(0);
        e.cursor = 13;
        e.backspace(true);
        assert_eq!(e.text(0), "one two ");
        e.left(true);
        assert_eq!(e.cursor, 4);
        e.delete(true);
        assert_eq!(e.text(0), "one  ");
    }

    #[test]
    fn enter_adds_an_entry_below_or_stops_with_control() {
        let mut e = editor(&["a", "b"]);
        e.editing = Some(0);
        e.enter(false, &m);
        assert_eq!(e.entries().len(), 3);
        assert_eq!(e.editing, Some(1));
        assert_eq!(e.text(1), "");
        // The next entry is an empty one already: it is only moved to.
        e.editing = Some(0);
        e.enter(false, &m);
        assert_eq!(e.entries().len(), 3);
        assert_eq!(e.editing, Some(1));
        e.enter(true, &m);
        assert_eq!(e.editing, None);
    }

    #[test]
    fn clicking_the_checkbox_ticks_and_the_text_edits() {
        let mut e = editor(&["a", "b"]);
        assert_eq!(e.click(0, true, &m), Some(Ticked::Checked));
        assert!(e.entries()[0].checked);
        assert_eq!(e.click(0, true, &m), Some(Ticked::Cleared));
        assert_eq!(e.click(1, false, &m), None);
        assert_eq!(e.editing, Some(1));
        assert_eq!(e.cursor, 1);
        // Below the last entry a new one starts.
        e.click(2, false, &m);
        assert_eq!(e.entries().len(), 3);
        assert_eq!(e.editing, Some(2));
        let mut ro = Editor::new(&Content { pages: vec![vec![entry("a")]], read_only: true, page: 0 });
        assert_eq!(ro.click(0, false, &m), None);
        assert_eq!(ro.editing, None);
        assert_eq!(ro.click(0, true, &m), Some(Ticked::Checked));
    }

    #[test]
    fn the_pointer_finds_the_entry_by_height() {
        let long = "x".repeat(60);
        let e = editor(&["a", &long, "c"]);
        // Entry 0 is 12 high, entry 1 has 3 lines: 30; the board starts at (35, 49) from the corner.
        assert_eq!(e.hovered(36 + 25, 50, &m), Some((0, false)));
        assert_eq!(e.hovered(40, 49 + 13, &m), Some((1, true)));
        assert_eq!(e.hovered(60, 49 + 12 + 29, &m), Some((1, false)));
        assert_eq!(e.hovered(60, 49 + 12 + 31, &m), Some((2, false)));
        assert_eq!(e.hovered(60, 49 + 12 + 30 + 13, &m), Some((3, false)));
        assert_eq!(e.hovered(10, 60, &m), None);
    }

    #[test]
    fn clearing_checked_keeps_an_empty_entry() {
        let mut e = editor(&["a", "b"]);
        e.click(0, true, &m);
        e.click(1, true, &m);
        e.clear_checked();
        assert_eq!(e.entries().len(), 1);
        assert_eq!(e.text(0), "");
        assert!(e.dirty);
    }

    #[test]
    fn pages_turn_grow_and_shrink() {
        let mut e = editor(&["a"]);
        e.change_page(true);
        assert_eq!(e.page, 1);
        assert_eq!(e.pages.len(), 2);
        assert_eq!(e.editing, Some(0));
        e.change_page(false);
        // The page left blank went.
        assert_eq!(e.pages.len(), 1);
        assert!(!e.can_go_back());
        let mut ro = Editor::new(&Content { pages: vec![vec![entry("a")]], read_only: true, page: 0 });
        assert!(!ro.can_go_forward());
        ro.change_page(true);
        assert_eq!(ro.page, 0);
        let mut last = editor(&["a"]);
        last.page = LAST_PAGE;
        last.pages = vec![vec![entry("a")]; LAST_PAGE + 1];
        assert!(!last.can_go_forward());
    }

    #[test]
    fn finishing_drops_blank_entries_and_pages_and_remembers_the_page() {
        let mut e = editor(&["a", "  ", "b"]);
        e.change_page(true);
        e.type_char('z', &m);
        e.change_page(true);
        // pages: [a, b], [z], [blank]
        let content = e.finish();
        assert_eq!(content.pages.len(), 2);
        assert_eq!(content.pages[0].len(), 2);
        assert_eq!(content.pages[1][0].text, "z");
        // The open page (the blank third) is gone: the page stays where it was.
        assert_eq!(content.page, 0);
        e.change_page(false);
        assert_eq!(e.finish().page, 1);
    }

    #[test]
    fn addresses_are_told_by_their_hash() {
        assert!(is_address("#Farm"));
        assert!(!is_address("#"));
        assert!(!is_address("#  "));
        assert!(!is_address("Farm"));
        assert_eq!(address_text("#  Farm"), "Farm");
    }

    #[test]
    fn the_wire_round_trips_and_is_limited() {
        let content = Content {
            pages: vec![
                vec![Entry { checked: true, text: "milk".into(), icon: Some(("minecraft:milk_bucket".into(), 3)) }, entry("eggs")],
                vec![],
                vec![entry("x")],
            ],
            read_only: false,
            page: 2,
        };
        let text = encode(Target::Block([1, -2, 3]), &content);
        let (target, back) = decode(&text).unwrap();
        assert_eq!(target, Target::Block([1, -2, 3]));
        assert_eq!(back, content);
        assert_eq!(decode(&encode(Target::Held, &Content::default())).unwrap().1, Content { pages: vec![], ..Content::default() });
        assert!(decode("garbage").is_none());
        let many = Content { pages: vec![vec![entry("a"); 100]; 80], ..Content::default() };
        let (_, cut) = decode(&encode(Target::Held, &many)).unwrap();
        assert_eq!(cut.pages.len(), LAST_PAGE + 1);
        assert_eq!(cut.pages[0].len(), MAX_ENTRIES);
    }

    #[test]
    fn control_characters_cannot_cross_the_wire() {
        let mut c = Content::default();
        c.pages.push(vec![entry("a\u{1f}b\u{1e}c\nd")]);
        let (_, back) = decode(&encode(Target::Held, &c)).unwrap();
        assert_eq!(back.pages[0][0].text, "abcd");
    }

    #[test]
    fn a_read_only_clipboard_refuses_edits() {
        let existing = Content { pages: vec![vec![entry("a")], vec![entry("b")]], read_only: true, page: 0 };
        let mut edited = existing.clone();
        edited.pages[0][0].text = "hacked".into();
        assert!(accept(&existing, edited).is_none());
        let turned = Content { page: 1, ..existing.clone() };
        assert_eq!(accept(&existing, turned).unwrap().page, 1);
        let open = Content { pages: vec![vec![entry("a")]], read_only: false, page: 0 };
        let sent = Content { read_only: true, ..open.clone() };
        assert!(!accept(&open, sent).unwrap().read_only);
    }

    #[test]
    fn the_window_is_centred_with_the_board_eight_up() {
        assert_eq!(corner(640, 360), (192, 44));
    }

    #[test]
    fn the_cursor_moves_between_wrapped_lines() {
        let mut e = editor(&["aaaa bbbb cccc dddd eeee ffff gggg"]);
        e.editing = Some(0);
        e.cursor = 3;
        e.change_line(1, &m);
        assert_eq!(e.cursor, 28);
        e.change_line(1, &m);
        assert_eq!(e.cursor, 28);
        e.change_line(-1, &m);
        assert_eq!(e.cursor, 3);
        e.end(&m);
        assert_eq!(e.cursor, 24);
        e.home(&m);
        assert_eq!(e.cursor, 0);
    }
}
