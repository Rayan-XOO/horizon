//! The grid of items with counts that Create's stock screens draw (`StockKeeperRequestScreen`, and the Redstone Requester's
//! screen after it): nine columns of 20 x 20 cells, grouped under category headers, scrolled by rows, with a count in the
//! `NUMBERS` font of the `stock_keeper` sheet and a scroll bar of its own. No game types: a screen hands over how many entries
//! each list holds and gets back where everything sits, what a point hits and what to blit.
//!
//! This is the shared piece: it knows nothing of orders, searches or the network. Another screen that wants "a scrolling grid
//! of items with counts" builds a [`Grid`] from its lists, asks it for cells and draws [`count_pieces`] on each.

use super::gui_textures::{Blit, Gui};
use super::gui_textures_logistics as art;
use super::package::INF;

/// `StockKeeperRequestScreen.cols` (it also has nine rows of height, `rows`).
pub const COLS: i32 = 9;
/// `rowHeight` and `colWidth`.
pub const ROW_HEIGHT: i32 = 20;
pub const COL_WIDTH: i32 = 20;
/// A header takes one row; with no headers the first row starts four pixels down.
pub const HEADER_HEIGHT: i32 = ROW_HEIGHT;
pub const NO_HEADER_OFFSET: i32 = 4;

/// `Mth.ceil(len / (float) cols)`.
pub fn rows_of(len: usize) -> i32 {
    (len as i32 + COLS - 1) / COLS
}

// --- the counts -------------------------------------------------------------------------------------------------

/// `drawItemCount`'s text for a count: `1.5k`, `12k`, `3m`, `+` for an infinite stack, a space in front of fewer than 100.
pub fn count_text(count: u32) -> String {
    if count >= INF {
        return "+".to_owned();
    }
    if count >= 1_000_000 {
        format!("{}m", count / 1_000_000)
    } else if count >= 10_000 {
        format!("{}k", count / 1000)
    } else if count >= 1000 {
        // `((count * 10) / 1000) / 10f`: one decimal, always shown (`2.0k`).
        let tenths = (count * 10) / 1000;
        format!("{}.{}k", tenths / 10, tenths % 10)
    } else if count >= 100 {
        count.to_string()
    } else {
        format!(" {count}")
    }
}

/// One glyph of the count: the piece of the sheet and where it goes from the cell's corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glyph {
    pub piece: Gui,
    pub x: i32,
    pub y: i32,
}

/// `drawItemCount`'s blits for `text`: each character is a slice of `NUMBERS` (digits 6 apart, then `.` `k` `m` `+`), drawn at
/// `(14 + x, 10)` with `x` starting at `floor(-len * 2.5)` and growing by each glyph's width minus one.
pub fn count_pieces(text: &str) -> Vec<Glyph> {
    let numbers = art::NUMBERS;
    let mut x = (-(text.chars().count() as f64) * 2.5).floor() as i32;
    let mut out = Vec::new();
    for c in text.chars() {
        let mut width = numbers.w;
        let mut offset = (c as i32 - '0' as i32) * 6;
        match c {
            ' ' => {
                x += 4;
                continue;
            }
            '.' => {
                width = 3;
                offset = 60;
            }
            'k' => offset = 64,
            'm' => {
                width = 7;
                offset = 70;
            }
            '+' => {
                width = 9;
                offset = 84;
            }
            _ => {}
        }
        out.push(Glyph { piece: Gui { sheet: numbers.sheet, u: numbers.u + offset, v: numbers.v, w: width, h: numbers.h }, x: 14 + x, y: 10 });
        x += width - 1;
    }
    out
}

// --- the lists and their headers -----------------------------------------------------------------------------------

/// Where the lists sit (`refreshSearchResults`'s `categoryY`): a list that has items takes a header row and, unless it is hidden,
/// its rows. The headers show only when some list besides the last (the unsorted one) has items; otherwise there are none and every
/// item sits in one run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid {
    pub headers: bool,
    ys: Vec<i32>,
    lens: Vec<usize>,
    hidden: Vec<bool>,
}

impl Grid {
    /// `lens`: how many items each list shows after the search; `hidden`: whether the player folded the list.
    pub fn new(lens: Vec<usize>, hidden: Vec<bool>) -> Grid {
        let n = lens.len();
        let mut hidden = hidden;
        hidden.resize(n, false);
        let mut ys = vec![0; n];
        let mut y = 0;
        let mut any = false;
        for i in 0..n {
            ys[i] = y;
            if lens[i] == 0 {
                continue;
            }
            if i + 1 < n {
                any = true;
            }
            y += ROW_HEIGHT;
            if !hidden[i] {
                y += rows_of(lens[i]) * ROW_HEIGHT;
            }
        }
        if !any {
            // `categories.clear()`
            return Grid { headers: false, ys: vec![0; n], lens, hidden: vec![false; n] };
        }
        Grid { headers: true, ys, lens, hidden }
    }

    pub fn lists(&self) -> usize {
        self.lens.len()
    }

    pub fn len_of(&self, list: usize) -> usize {
        self.lens.get(list).copied().unwrap_or(0)
    }

    pub fn is_hidden(&self, list: usize) -> bool {
        self.hidden.get(list).copied().unwrap_or(false)
    }

    pub fn is_empty(&self) -> bool {
        self.lens.iter().all(|len| *len == 0)
    }

    /// `getMaxScroll`: the rows the lists take, and what does not fit in the window (`window_height - 84`).
    pub fn max_scroll(&self, window_height: i32) -> i32 {
        let visible = window_height - 84;
        let mut total_rows = 2;
        for (i, len) in self.lens.iter().enumerate() {
            if *len == 0 {
                continue;
            }
            total_rows += 1;
            if self.is_hidden(i) {
                continue;
            }
            total_rows += rows_of(*len);
        }
        ((total_rows * ROW_HEIGHT - visible + 50) / ROW_HEIGHT).max(0)
    }

    /// Where a list's header row is, from the top of the items (`itemsY`).
    pub fn header_y(&self, list: usize) -> i32 {
        self.ys.get(list).copied().unwrap_or(0)
    }

    /// Where item `index` of `list` sits from `(itemsX, itemsY)`.
    pub fn cell(&self, list: usize, index: usize) -> (i32, i32) {
        let first = if self.headers { HEADER_HEIGHT } else { NO_HEADER_OFFSET };
        ((index as i32 % COLS) * COL_WIDTH, self.header_y(list) + first + (index as i32 / COLS) * ROW_HEIGHT)
    }

    /// `getHoveredSlot` for the lists: the cell under a point `col` columns over and `local_y` below `itemsY`, with the list
    /// scrolled to `scroll` rows. The first list (in order) that holds the slot wins; a negative slot ends the search.
    pub fn hover(&self, col: i32, local_y: i32, scroll: f32) -> Option<(usize, usize)> {
        let first = if self.headers { HEADER_HEIGHT } else { NO_HEADER_OFFSET };
        for list in 0..self.lens.len() {
            if self.headers && self.is_hidden(list) {
                continue;
            }
            let y = if self.headers { self.ys[list] } else { 0 };
            let row = ((local_y - first - y) as f32 / ROW_HEIGHT as f32 + scroll).floor() as i32;
            let slot = row * COLS + col;
            if slot < 0 {
                return None;
            }
            if self.lens[list] as i32 <= slot {
                continue;
            }
            return Some((list, slot as usize));
        }
        None
    }

    /// The list whose header row is under `local_y` (`mouseClicked`'s category hiding), when it has items.
    pub fn header_at(&self, local_y: i32, scroll: f32) -> Option<usize> {
        if !self.headers {
            return None;
        }
        (0..self.lens.len()).find(|&list| {
            ((local_y - self.ys[list]) as f32 / ROW_HEIGHT as f32 + scroll).floor() as i32 == 0 && self.lens[list] > 0
        })
    }
}

// --- the scroll bar ---------------------------------------------------------------------------------------------------

/// The scroll bar's numbers (`renderBg`): it sits at `itemsX + cols * colWidth`, `15` below the window's top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bar {
    pub window_h: i32,
    pub total_h: i32,
    pub size: i32,
}

impl Bar {
    pub fn new(window_height: i32, max_scroll: i32) -> Bar {
        let window_h = window_height - 92;
        let total_h = max_scroll * ROW_HEIGHT + window_h;
        let size = ((window_h as f32 / total_h as f32 * (window_h - 2) as f32).floor() as i32).max(5);
        Bar { window_h, total_h, size }
    }

    /// Drawn only when the handle is shorter than the track.
    pub fn visible(&self) -> bool {
        self.size < self.window_h - 2
    }

    /// How far down the handle is for a scroll of `scroll` rows.
    pub fn offset(&self, scroll: f32) -> i32 {
        ((scroll * ROW_HEIGHT as f32) / self.total_h as f32 * (self.window_h - 2) as f32).round() as i32
    }

    /// `mouseDragged`: the scroll the handle's centre at `mouse_y` (from the window's top) stands for.
    pub fn target_for(&self, mouse_y: f32, max_scroll: i32) -> f32 {
        let target = (mouse_y - 15.0 - self.size as f32 / 2.0) * self.total_h as f32 / (self.window_h - 2) as f32 / ROW_HEIGHT as f32;
        target.clamp(0.0, max_scroll as f32)
    }

    /// The handle: a stretched pad with the top, the grip (when long enough) and the bottom on it.
    pub fn blits(&self, x: i32, y: i32, scroll: f32) -> Vec<Blit> {
        let y = y + self.offset(scroll);
        let mut out = vec![art::STOCK_KEEPER_REQUEST_SCROLL_PAD.stretched(x, y, art::STOCK_KEEPER_REQUEST_SCROLL_PAD.w, self.size)];
        out.push(art::STOCK_KEEPER_REQUEST_SCROLL_TOP.render(x, y));
        if self.size > 16 {
            out.push(art::STOCK_KEEPER_REQUEST_SCROLL_MID.render(x, y + self.size / 2 - 4));
        }
        out.push(art::STOCK_KEEPER_REQUEST_SCROLL_BOT.render(x, y + self.size - 5));
        out
    }
}

// --- the scroll position ---------------------------------------------------------------------------------------------

/// `LerpedFloat.linear().chase(target, speed, Chaser.EXP)` as the screens use it: the value closes in on the target each tick and
/// snaps once it is within 1/16 of a row (`containerTick`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scroll {
    pub value: f32,
    pub target: f32,
    speed: f32,
}

impl Scroll {
    /// `startWithValue`.
    pub fn start_with(&mut self, value: f32) {
        self.value = value;
        self.target = value;
        self.speed = 0.0;
    }

    /// `chase(target, speed, Chaser.EXP)`.
    pub fn chase(&mut self, target: f32, speed: f32) {
        self.target = target;
        self.speed = speed;
    }

    /// `tickChaser`, then the screen's snap.
    pub fn tick(&mut self) {
        if self.speed > 0.0 {
            self.value += (self.target - self.value) * self.speed;
        }
        if (self.value - self.target).abs() < 1.0 / 16.0 {
            self.value = self.target;
        }
    }

    /// `LerpedFloat.settled`.
    pub fn settled(&self) -> bool {
        (self.value - self.target).abs() < 1e-3
    }

    /// `clampScrollBar`: a target past the end is brought back at once.
    pub fn clamp(&mut self, max: i32) {
        let new = self.target.clamp(0.0, max as f32);
        if new != self.target {
            self.start_with(new);
        }
    }

    /// `mouseScrolled` over the lists: a step of `ceil(|scroll_y|)` rows, down for a negative wheel, rounded and clamped.
    pub fn wheel(&mut self, scroll_y: f64, max: i32) {
        let direction = (scroll_y.abs().ceil() * -scroll_y.signum()) as i32;
        let target = ((self.target + direction as f32).round()).clamp(0.0, max as f32);
        self.chase(target, 0.5);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_are_written_as_create_writes_them() {
        assert_eq!(count_text(5), " 5");
        assert_eq!(count_text(64), " 64");
        assert_eq!(count_text(100), "100");
        assert_eq!(count_text(999), "999");
        assert_eq!(count_text(1000), "1.0k");
        assert_eq!(count_text(1500), "1.5k");
        assert_eq!(count_text(9999), "9.9k");
        assert_eq!(count_text(10_000), "10k");
        assert_eq!(count_text(25_600), "25k");
        assert_eq!(count_text(1_000_000), "1m");
        assert_eq!(count_text(INF), "+");
    }

    #[test]
    fn a_count_is_centred_on_the_cell_with_each_glyph_in_its_place_on_the_sheet() {
        // " 5": the space is four wide, then the digit 5 (offset 30), at 14 + floor(-5) + 4 = 13.
        let glyphs = count_pieces(" 5");
        assert_eq!(glyphs.len(), 1);
        assert_eq!((glyphs[0].piece.u, glyphs[0].piece.w, glyphs[0].x, glyphs[0].y), (48 + 30, 5, 13, 10));
        // "1.5k": 14 + floor(-10) = 4, each glyph advances by its width - 1.
        let glyphs = count_pieces("1.5k");
        let at: Vec<(i32, i32, i32)> = glyphs.iter().map(|g| (g.piece.u - 48, g.piece.w, g.x)).collect();
        assert_eq!(at, vec![(6, 5, 4), (60, 3, 8), (30, 5, 10), (64, 5, 14)]);
        // "+" is nine wide, "m" seven.
        assert_eq!((count_pieces("+")[0].piece.u - 48, count_pieces("+")[0].piece.w), (84, 9));
        assert_eq!((count_pieces("3m")[1].piece.u - 48, count_pieces("3m")[1].piece.w), (70, 7));
    }

    #[test]
    fn headers_show_only_when_a_real_category_has_items() {
        // Two categories and the unsorted list: items in the unsorted one alone make no headers.
        let flat = Grid::new(vec![0, 0, 12], vec![false; 3]);
        assert!(!flat.headers);
        assert_eq!(flat.cell(2, 0), (0, 4));
        assert_eq!(flat.cell(2, 10), (20, 24));
        let grouped = Grid::new(vec![3, 0, 12], vec![false; 3]);
        assert!(grouped.headers);
        // list 0: header at 0, one row; list 1 empty takes nothing; list 2's header follows at 40.
        assert_eq!(grouped.header_y(0), 0);
        assert_eq!(grouped.header_y(2), 40);
        assert_eq!(grouped.cell(0, 2), (40, 20));
        assert_eq!(grouped.cell(2, 9), (0, 40 + 20 + 20));
    }

    #[test]
    fn a_hidden_list_gives_up_its_rows() {
        let grid = Grid::new(vec![20, 5], vec![true, false]);
        assert_eq!(grid.header_y(1), 20);
        let open = Grid::new(vec![20, 5], vec![false, false]);
        assert_eq!(open.header_y(1), 20 + 3 * 20);
        assert!(grid.max_scroll(200) <= open.max_scroll(200));
    }

    #[test]
    fn the_scroll_range_is_what_does_not_fit() {
        // window 200: 116 visible. 2 rows + header + 30 items = 4 rows -> 7 rows = 140; (140 - 116 + 50) / 20 = 3.
        let grid = Grid::new(vec![30], vec![false]);
        assert_eq!(grid.max_scroll(200), 3);
        // a short list never scrolls: (2 + 1 + 1) * 20 = 80 - 116 + 50 = 14 -> 0.
        assert_eq!(Grid::new(vec![3], vec![false]).max_scroll(200), 0);
        assert_eq!(Grid::new(vec![], vec![]).max_scroll(200), 0);
    }

    #[test]
    fn a_point_finds_its_cell_in_the_list_it_belongs_to() {
        let grid = Grid::new(vec![3, 12], vec![false, false]);
        // With headers: list 0's first row is 20 down; the cell at column 1 of it is item 1.
        assert_eq!(grid.hover(1, 22, 0.0), Some((0, 1)));
        // Column 5 of the first row has no item in list 0 (3 only) and the next list starts at 60: it is not list 1's either.
        assert_eq!(grid.hover(5, 22, 0.0), None);
        // list 1: header at 40 + 20 = 60? list 0 took 20 + 20 = 40, so list 1's header is at 40, its first row at 60.
        assert_eq!(grid.header_y(1), 40);
        assert_eq!(grid.hover(2, 62, 0.0), Some((1, 2)));
        assert_eq!(grid.hover(0, 82, 0.0), Some((1, 9)));
        // Scrolled one row, the same point is one row further on.
        assert_eq!(grid.hover(0, 62, 1.0), Some((1, 9)));
        // Above everything.
        assert_eq!(grid.hover(0, 5, 0.0), None);
    }

    #[test]
    fn a_header_row_is_found_by_its_height() {
        let grid = Grid::new(vec![3, 12], vec![false, false]);
        assert_eq!(grid.header_at(5, 0.0), Some(0));
        assert_eq!(grid.header_at(45, 0.0), Some(1));
        assert_eq!(grid.header_at(25, 0.0), None);
        assert_eq!(Grid::new(vec![0, 4], vec![false; 2]).header_at(5, 0.0), None);
    }

    #[test]
    fn the_scroll_bar_is_as_long_as_the_window_is_of_the_content() {
        let bar = Bar::new(200, 3);
        // window_h 108, total 168: 108 / 168 * 106 = 68.
        assert_eq!((bar.window_h, bar.total_h, bar.size), (108, 168, 68));
        assert!(bar.visible());
        assert!(!Bar::new(200, 0).visible());
        assert_eq!(bar.offset(0.0), 0);
        assert_eq!(bar.offset(3.0), 38);
        // Dragging the handle's centre to the middle of the track.
        let t = bar.target_for(15.0 + 34.0, 3);
        assert!(t.abs() < 1e-3);
        assert_eq!(bar.target_for(1000.0, 3), 3.0);
        let pieces = bar.blits(10, 15, 0.0);
        assert_eq!(pieces.len(), 4);
        assert_eq!(pieces[0].dst, [10.0, 15.0, 5.0, 68.0]);
        assert_eq!(pieces[2].dst[1], 15.0 + 34.0 - 4.0);
        assert_eq!(pieces[3].dst[1], 15.0 + 68.0 - 5.0);
    }

    #[test]
    fn the_scroll_chases_its_target_and_snaps() {
        let mut s = Scroll::default();
        s.wheel(-1.0, 3);
        assert_eq!(s.target, 1.0);
        assert!(!s.settled());
        for _ in 0..8 {
            s.tick();
        }
        assert!(s.settled());
        assert_eq!(s.value, 1.0);
        // The wheel up, and past the ends.
        s.wheel(1.0, 3);
        assert_eq!(s.target, 0.0);
        s.wheel(1.0, 3);
        assert_eq!(s.target, 0.0);
        s.start_with(2.0);
        s.wheel(-5.0, 3);
        assert_eq!(s.target, 3.0);
        s.start_with(5.0);
        s.clamp(3);
        assert_eq!((s.value, s.target), (3.0, 3.0));
    }
}
