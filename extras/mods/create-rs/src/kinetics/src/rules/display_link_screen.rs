//! The Display Link's screen (`DisplayLinkScreen`, `DisplayLinkConfigurationPacket`): the source type, the target line, and the
//! source's own settings (the label or station filter, the one option), as the screen offers them. The pure part: the view the
//! server sends when it opens, the screen's state and clicks, the edit it sends back, and checking that edit against what the
//! block really offers. Drawing and the host are `machines/display_link_screen.rs`.
//!
//! Differences from Create, for the README:
//! - The station summary's two column scroll inputs are one list of layouts (as in the Wrench stand-in, `trains::display::LAYOUTS`),
//!   and a source's settings are the ones this port has (`display_link::Source::option`).
//! - The icons beside source and target are the blocks' items; clicking them does not open Ponder (their tags have no scene).

use super::display_link::{Config, Source, Target};
use super::trains::station_screen::{Rect, TextField};

pub const WIDTH: i32 = 235;
pub const HEIGHT: i32 = 162;
pub const SOURCE_SELECT: Rect = Rect::new(61, 26, 135, 16);
pub const TARGET_SELECT: Rect = Rect::new(61, 105, 135, 16);
pub const CONFIRM: Rect = Rect::new(WIDTH - 33, HEIGHT - 24, 18, 18);
pub const LABEL_LENGTH: usize = 40;
const SEP: char = '\u{1f}';

pub fn target_code(t: Target) -> &'static str {
    match t {
        Target::Sign => "sign",
        Target::Lectern => "lectern",
        Target::DisplayBoard => "board",
        Target::NixieTube => "nixie",
    }
}

pub fn target_of(code: &str) -> Option<Target> {
    [Target::Sign, Target::Lectern, Target::DisplayBoard, Target::NixieTube].into_iter().find(|t| target_code(*t) == code)
}

/// What the server tells the screen: the link, what it reads and writes, what the source block offers and the saved settings.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub pos: [i32; 3],
    pub source_block: String,
    pub target_block: String,
    /// The blocks' display names.
    pub source_title: String,
    pub target_title: String,
    pub sources: Vec<Source>,
    pub target: Option<Target>,
    /// The target's rows (`DisplayTargetStats.maxRows`).
    pub rows: usize,
    pub active: Option<Source>,
    pub config: Config,
    pub line: usize,
}

fn flag(s: &str) -> String {
    s.replace(SEP, " ")
}

impl View {
    pub fn encode(&self) -> String {
        let parts = [
            format!("{} {} {}", self.pos[0], self.pos[1], self.pos[2]),
            flag(&self.source_block),
            flag(&self.target_block),
            flag(&self.source_title),
            flag(&self.target_title),
            self.sources.iter().map(|s| s.id()).collect::<Vec<_>>().join(","),
            self.target.map_or(String::new(), |t| target_code(t).to_owned()),
            self.rows.to_string(),
            self.active.map_or(String::new(), |s| s.id().to_owned()),
            flag(&self.config.label),
            self.config.option.to_string(),
            self.config.filter.as_deref().map_or("-".to_owned(), |f| format!("={}", flag(f))),
            self.line.to_string(),
        ];
        parts.join(&SEP.to_string())
    }

    pub fn decode(text: &str) -> Option<View> {
        let p: Vec<&str> = text.split(SEP).collect();
        if p.len() != 13 {
            return None;
        }
        let mut at = p[0].split(' ').map(|n| n.parse::<i32>());
        let pos = [at.next()?.ok()?, at.next()?.ok()?, at.next()?.ok()?];
        let sources = p[5].split(',').filter(|s| !s.is_empty()).filter_map(Source::from_id).collect();
        Some(View {
            pos,
            source_block: p[1].to_owned(),
            target_block: p[2].to_owned(),
            source_title: p[3].to_owned(),
            target_title: p[4].to_owned(),
            sources,
            target: target_of(p[6]),
            rows: p[7].parse().ok()?,
            active: Source::from_id(p[8]),
            config: Config {
                label: p[9].to_owned(),
                option: p[10].parse().ok()?,
                start_time: None,
                filter: p[11].strip_prefix('=').map(str::to_owned),
            },
            line: p[12].parse().ok()?,
        })
    }
}

/// What the screen says back (`DisplayLinkConfigurationPacket`): the source (none when the block offers none), its settings and the line.
#[derive(Clone, Debug, PartialEq)]
pub struct Edit {
    pub pos: [i32; 3],
    pub source: Option<Source>,
    pub label: String,
    pub option: i32,
    pub filter: Option<String>,
    pub line: usize,
}

impl Edit {
    pub fn encode(&self) -> String {
        [
            format!("{} {} {}", self.pos[0], self.pos[1], self.pos[2]),
            self.source.map_or(String::new(), |s| s.id().to_owned()),
            flag(&self.label),
            self.option.to_string(),
            self.filter.as_deref().map_or("-".to_owned(), |f| format!("={}", flag(f))),
            self.line.to_string(),
        ]
        .join(&SEP.to_string())
    }

    pub fn decode(text: &str) -> Option<Edit> {
        let p: Vec<&str> = text.split(SEP).collect();
        if p.len() != 6 {
            return None;
        }
        let mut at = p[0].split(' ').map(|n| n.parse::<i32>());
        let pos = [at.next()?.ok()?, at.next()?.ok()?, at.next()?.ok()?];
        Some(Edit {
            pos,
            source: Source::from_id(p[1]),
            label: p[2].chars().take(LABEL_LENGTH).collect(),
            option: p[3].parse().ok()?,
            filter: p[4].strip_prefix('=').map(|f| f.chars().take(LABEL_LENGTH).collect()),
            line: p[5].parse().ok()?,
        })
    }
}

/// `DisplayLinkConfigurationPacket.applySettings`, checked: the source must be one the block offers, the option one it has, the line
/// one the target has. `None` for the source keeps what the link had.
pub fn checked(edit: &Edit, offered: &[Source], rows: usize) -> (Option<(Source, Config)>, usize) {
    let line = edit.line.min(rows.saturating_sub(1));
    let source = edit.source.filter(|s| offered.contains(s)).map(|s| {
        let options = s.option().map_or(0, |(_, values)| values.len() as i32);
        let option = if options > 0 { edit.option.clamp(0, options - 1) } else { 0 };
        let config = Config {
            label: if s.is_single_line() && s != Source::StationSummary { edit.label.clone() } else { String::new() },
            option,
            start_time: None,
            filter: if s == Source::StationSummary { edit.filter.clone() } else { None },
        };
        (s, config)
    });
    (source, line)
}

/// Where the source's settings sit: the first line (a label, or the filter) and the second (the option); a list's option goes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    First,
    Second,
}

pub const LINE_X: i32 = 60;
pub const LINE_Y: [i32; 2] = [51, 72];

/// The width Create gives the source's option input.
pub fn option_width(s: Source) -> i32 {
    match s {
        Source::KineticSpeed => 95,
        Source::TimeOfDay => 60,
        Source::ListItems | Source::ListFluids | Source::GaugeStatus => 75,
        Source::StationSummary => 137,
        _ => 120,
    }
}

pub fn option_row(s: Source) -> Row {
    if matches!(s, Source::ListItems | Source::ListFluids | Source::GaugeStatus) { Row::First } else { Row::Second }
}

/// One setting widget on a line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Setting {
    /// The label (or station filter) text box.
    Text,
    /// The option select.
    Option,
}

/// The widgets a source has: `(row, setting, width)`.
pub fn settings(source: Source, target: Option<Target>) -> Vec<(Row, Setting, i32)> {
    let mut out = Vec::new();
    let labels = source == Source::StationSummary || target.is_some_and(|t| source.allows_labeling(t)) && source.is_single_line();
    if labels {
        out.push((Row::First, Setting::Text, 137));
    }
    if source.option().is_some() {
        out.push((option_row(source), Setting::Option, option_width(source)));
    }
    out
}

pub struct DisplayLinkScreen {
    pub view: View,
    pub source_index: usize,
    pub option: i32,
    pub line: usize,
    pub text: TextField,
    pub closed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hit {
    Confirm,
    SourceSelect,
    TargetSelect,
    Text,
    Option,
}

impl DisplayLinkScreen {
    pub fn new(view: View) -> DisplayLinkScreen {
        let source_index = view.active.and_then(|a| view.sources.iter().position(|s| *s == a)).unwrap_or(0);
        let mut text = TextField::new(LABEL_LENGTH);
        let source = view.sources.get(source_index).copied();
        text.set(&match source {
            Some(Source::StationSummary) => view.config.filter.clone().unwrap_or_default(),
            _ => view.config.label.clone(),
        });
        DisplayLinkScreen { option: view.config.option, line: view.line.min(view.rows.saturating_sub(1)), source_index, text, view, closed: false }
    }

    pub fn source(&self) -> Option<Source> {
        self.view.sources.get(self.source_index).copied()
    }

    pub fn settings(&self) -> Vec<(Row, Setting, i32)> {
        self.source().map_or(Vec::new(), |s| settings(s, self.view.target))
    }

    /// The rectangle of a setting from the window's corner.
    pub fn setting_rect(row: Row, width: i32, x: i32) -> Rect {
        Rect::new(LINE_X + x, LINE_Y[if row == Row::First { 0 } else { 1 }] - 5, width, 18)
    }

    /// The option's name now shown.
    pub fn option_label(&self) -> String {
        self.source().and_then(|s| s.option()).and_then(|(_, values)| values.get(self.option.max(0) as usize).map(|v| (*v).to_owned())).unwrap_or_default()
    }

    pub fn line_label(&self) -> String {
        self.view.target.map_or(String::new(), |t| t.line_text(self.line))
    }

    pub fn source_label(&self) -> String {
        self.source().map_or(String::new(), |s| s.name().to_owned())
    }

    pub fn hit(&self, rel: (i32, i32)) -> Option<Hit> {
        let p = [rel.0 as f32, rel.1 as f32];
        let at = |r: Rect| r.contains(0, 0, p);
        if at(CONFIRM) {
            return Some(Hit::Confirm);
        }
        for (row, kind, w) in self.settings() {
            if at(DisplayLinkScreen::setting_rect(row, w, 0)) {
                return Some(if kind == Setting::Text { Hit::Text } else { Hit::Option });
            }
        }
        if self.view.sources.len() > 1 && at(SOURCE_SELECT) {
            return Some(Hit::SourceSelect);
        }
        if self.view.rows > 1 && self.view.target.is_some() && at(TARGET_SELECT) {
            return Some(Hit::TargetSelect);
        }
        None
    }

    /// Changes the source: the option goes back to the first, the label stays (the saved settings are one compound in Create).
    pub fn step_source(&mut self, delta: i32) {
        let n = self.view.sources.len() as i32;
        if n < 2 {
            return;
        }
        let was = self.source();
        self.source_index = (self.source_index as i32 + delta).rem_euclid(n) as usize;
        self.option = 0;
        // The text box now holds the other kind of text (label or filter).
        let (was_filter, now_filter) = (was == Some(Source::StationSummary), self.source() == Some(Source::StationSummary));
        if was_filter != now_filter {
            let keep = if now_filter { self.view.config.filter.clone().unwrap_or_default() } else { self.view.config.label.clone() };
            self.text.set(&keep);
        }
    }

    pub fn step_option(&mut self, delta: i32) {
        let Some((_, values)) = self.source().and_then(|s| s.option()) else { return };
        self.option = (self.option + delta).rem_euclid(values.len() as i32);
    }

    pub fn step_line(&mut self, delta: i32) {
        if self.view.rows > 1 {
            self.line = (self.line as i32 + delta).rem_euclid(self.view.rows as i32) as usize;
        }
    }

    pub fn click(&mut self, rel: (i32, i32), button: i32) {
        self.text.focus(false);
        let delta = if button == 1 { -1 } else { 1 };
        match self.hit(rel) {
            Some(Hit::Confirm) if button == 0 => self.closed = true,
            Some(Hit::SourceSelect) => self.step_source(delta),
            Some(Hit::TargetSelect) => self.step_line(-delta),
            Some(Hit::Option) => self.step_option(delta),
            Some(Hit::Text) => {
                self.text.focus(true);
                self.text.select_all();
            }
            _ => {}
        }
    }

    /// The wheel: the selects step (the target line is `inverted`).
    pub fn scrolled(&mut self, rel: (i32, i32), dy: f32) {
        let delta = if dy > 0.0 { 1 } else { -1 };
        match self.hit(rel) {
            Some(Hit::SourceSelect) => self.step_source(delta),
            Some(Hit::TargetSelect) => self.step_line(-delta),
            Some(Hit::Option) => self.step_option(delta),
            _ => {}
        }
    }

    pub fn typed(&mut self, c: char) -> bool {
        self.text.focused && self.text.insert(c)
    }

    /// A key; Enter ends the text edit. True when the screen kept it.
    pub fn key(&mut self, key: &str) -> bool {
        if !self.text.focused {
            return false;
        }
        if key.ends_with("enter") {
            self.text.focus(false);
            return true;
        }
        self.text.key(key);
        true
    }

    /// `onClose`: what goes to the server.
    pub fn edit(&self) -> Edit {
        let source = self.source();
        let text = self.text.value();
        let summary = source == Some(Source::StationSummary);
        Edit {
            pos: self.view.pos,
            source,
            label: if summary { self.view.config.label.clone() } else { text.clone() },
            option: self.option,
            filter: if summary { Some(text) } else { self.view.config.filter.clone() },
            line: self.line,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> View {
        View {
            pos: [1, 2, 3],
            source_block: "create:cuckoo_clock".into(),
            target_block: "minecraft:oak_sign".into(),
            source_title: "Cuckoo Clock".into(),
            target_title: "Oak Sign".into(),
            sources: vec![Source::TimeOfDay, Source::Stopwatch],
            target: Some(Target::Sign),
            rows: 4,
            active: Some(Source::Stopwatch),
            config: Config { label: "Time".into(), option: 1, start_time: None, filter: None },
            line: 2,
        }
    }

    #[test]
    fn the_view_and_the_edit_survive_their_encoding() {
        let v = view();
        assert_eq!(View::decode(&v.encode()), Some(v.clone()));
        let mut v2 = v;
        v2.config.filter = Some("Home *".into());
        v2.active = None;
        assert_eq!(View::decode(&v2.encode()), Some(v2));
        let e = Edit { pos: [-1, 64, 9], source: Some(Source::StationSummary), label: String::new(), option: 2, filter: Some("A*".into()), line: 1 };
        assert_eq!(Edit::decode(&e.encode()), Some(e));
        assert_eq!(Edit::decode("junk"), None);
        assert_eq!(View::decode("junk"), None);
    }

    #[test]
    fn the_screen_starts_on_the_active_source_with_its_settings() {
        let s = DisplayLinkScreen::new(view());
        assert_eq!(s.source(), Some(Source::Stopwatch));
        assert_eq!(s.line_label(), "Line 3");
        assert_eq!(s.text.value(), "Time");
        // A stopwatch has a label and no option.
        assert_eq!(s.settings(), vec![(Row::First, Setting::Text, 137)]);
    }

    #[test]
    fn stepping_the_source_resets_its_option_and_gives_the_next_settings() {
        let mut s = DisplayLinkScreen::new(view());
        s.step_source(1);
        assert_eq!(s.source(), Some(Source::TimeOfDay));
        assert_eq!(s.settings(), vec![(Row::First, Setting::Text, 137), (Row::Second, Setting::Option, 60)]);
        s.step_option(1);
        assert_eq!(s.option_label(), "24-hour");
        s.step_option(1);
        assert_eq!(s.option_label(), "12-hour");
        s.step_source(1);
        assert_eq!(s.option, 0);
    }

    #[test]
    fn clicks_land_on_the_selects_the_text_and_confirm() {
        let mut s = DisplayLinkScreen::new(view());
        s.click((100, 30), 0);
        assert_eq!(s.source(), Some(Source::TimeOfDay));
        s.click((100, 110), 0);
        assert_eq!(s.line, 1);
        s.click((100, 110), 1);
        assert_eq!(s.line, 2);
        s.click((100, 50), 0);
        assert!(s.text.focused);
        assert!(s.typed('!'));
        assert!(s.key("key.keyboard.enter"));
        assert_eq!(s.edit().label, "!");
        s.click((CONFIRM.x + 2, CONFIRM.y + 2), 0);
        assert!(s.closed);
    }

    #[test]
    fn a_single_source_has_no_select_and_one_row_no_line_select() {
        let mut v = view();
        v.sources = vec![Source::KineticSpeed];
        v.rows = 1;
        v.config.option = 0;
        let mut s = DisplayLinkScreen::new(v);
        assert_eq!(s.hit((100, 30)), None);
        assert_eq!(s.hit((100, 110)), None);
        s.click((100, 70), 0);
        assert_eq!(s.option_label(), "Include Direction");
    }

    #[test]
    fn the_station_summary_edits_its_filter_not_a_label() {
        let mut v = view();
        v.sources = vec![Source::StationSummary];
        v.active = Some(Source::StationSummary);
        v.config = Config { label: "x".into(), option: 0, start_time: None, filter: Some("Home".into()) };
        let mut s = DisplayLinkScreen::new(v);
        assert_eq!(s.text.value(), "Home");
        s.click((100, 50), 0);
        s.typed('2');
        let e = s.edit();
        assert_eq!(e.filter.as_deref(), Some("2"));
        assert_eq!(s.settings().len(), 2);
    }

    #[test]
    fn an_edit_is_held_to_what_the_block_offers() {
        let e = Edit { pos: [0; 3], source: Some(Source::KineticStress), label: "L".into(), option: 9, filter: Some("f".into()), line: 7 };
        let (source, line) = checked(&e, &[Source::KineticStress], 4);
        let (src, cfg) = source.unwrap();
        assert_eq!(src, Source::KineticStress);
        assert_eq!(cfg.option, 4);
        assert_eq!(cfg.label, "L");
        assert_eq!(cfg.filter, None);
        assert_eq!(line, 3);
        // A source the block does not have is ignored.
        assert_eq!(checked(&e, &[Source::TimeOfDay], 1), (None, 0));
        // A list takes no label.
        let list = Edit { source: Some(Source::ListItems), ..e };
        assert_eq!(checked(&list, &[Source::ListItems], 4).0.unwrap().1.label, "");
    }
}
