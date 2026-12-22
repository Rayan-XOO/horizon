//! The Schedule editor's logic (`ScheduleScreen`, `ScheduleEditPacket`, content/trains/schedule/): the list of cards, which part of
//! a card a click lands on (`ScheduleScreen.action`), the edits (add, remove, duplicate, move, conditions, the loop and the saved
//! progress), the editor over the list (the type selector and each instruction's or condition's fields, `initConfigurationWidgets`),
//! and the messages between the screen and the server. Drawing is `machines/schedule_screen.rs`.
//!
//! Differences from Create, for the README:
//! - Create's ghost item slots (cargo filters, redstone link frequencies) are filled by dragging from the inventory shown under the
//!   editor. A mod screen has no slots, so the inventory is a grid of the player's distinct items sent with the screen: click a slot,
//!   then an item; a right click on the slot clears it.
//! - No stop suggestions (`DestinationSuggestions`) and no per-instruction icons; the summaries are the command stand-in's English.
//! - Scroll inputs also step on a click (left up, right down) as well as on the wheel.

use super::schedule::{Schedule, ScheduleEntry, ScheduleInstruction, WaitCondition};
use super::schedule_edit::{describe_condition, describe_instruction, new_stop};
use super::schedule_nbt::{read_schedule, write_schedule};
use super::station_screen::{Rect, TextField};
use crate::rules::snbt::{self, Value};

pub const WIDTH: i32 = 256;
pub const HEIGHT: i32 = 226;
pub const CARD_HEADER: i32 = 22;
pub const CARD_WIDTH: i32 = 195;
/// The list's clip, from the window's corner (`enableScissor(16, 16, 236, 189)`).
pub const LIST_CLIP: Rect = Rect::new(16, 16, 220, 173);
pub const CONFIRM: Rect = Rect::new(WIDTH - 42, HEIGHT - 30, 18, 18);
pub const CYCLIC: Rect = Rect::new(21, 196, 18, 18);
pub const RESET: Rect = Rect::new(45, 196, 18, 18);
pub const SKIP: Rect = Rect::new(63, 196, 18, 18);
/// Entries and conditions beyond these in a message are dropped.
pub const MAX_ENTRIES: usize = 200;
pub const MAX_COLUMN: usize = 40;

pub type Measure<'a> = &'a dyn Fn(&str) -> f32;

// --- names ------------------------------------------------------------------------------------------------------------

pub const INSTRUCTION_NAMES: [&str; 5] = ["Travel to Station", "Deliver Packages", "Fetch Packages", "Update Schedule Title", "Limit Max Speed"];
pub const CONDITION_NAMES: [&str; 9] = [
    "Delay",
    "Time of Day",
    "Fluid Cargo Threshold",
    "Item Cargo Threshold",
    "Redstone Link",
    "Seated Player Count",
    "Idle Cargo",
    "Chunk Unloaded",
    "Station Powered",
];

pub fn instruction_type(i: &ScheduleInstruction) -> usize {
    super::schedule::INSTRUCTION_TYPES.iter().position(|t| *t == i.id()).unwrap_or(0)
}

pub fn condition_type(c: &WaitCondition) -> usize {
    super::schedule::CONDITION_TYPES.iter().position(|t| *t == c.id()).unwrap_or(0)
}

/// What a card or a condition shows (`getSummary`): an item icon and its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    pub item: Option<String>,
    pub text: String,
}

pub fn instruction_summary(i: &ScheduleInstruction) -> Summary {
    let item = match i {
        ScheduleInstruction::Destination { .. } => "create:track_station",
        ScheduleInstruction::PackageDelivery | ScheduleInstruction::PackageRetrieval { .. } => "create:cardboard_package_12x12",
        ScheduleInstruction::Rename { .. } => "minecraft:name_tag",
        ScheduleInstruction::Throttle { .. } => "create:train_controls",
    };
    Summary { item: Some(item.to_owned()), text: describe_instruction(i) }
}

pub fn condition_summary(c: &WaitCondition) -> Summary {
    let item = match c {
        WaitCondition::Delay(_) | WaitCondition::TimeOfDay(_) => Some("minecraft:clock".to_owned()),
        WaitCondition::Idle(_) => Some("minecraft:hopper".to_owned()),
        WaitCondition::FluidThreshold(t) => Some(t.filter.clone().unwrap_or_else(|| "minecraft:bucket".to_owned())),
        WaitCondition::ItemThreshold(t) => t.filter.clone(),
        WaitCondition::RedstoneLink { frequency, .. } => frequency.iter().find(|f| !f.is_empty()).cloned().or(Some("create:redstone_link".to_owned())),
        WaitCondition::PlayerCount { .. } => Some("create:seat".to_owned()),
        WaitCondition::Unloaded => Some("minecraft:barrier".to_owned()),
        WaitCondition::Powered => Some("minecraft:redstone".to_owned()),
    };
    Summary { item, text: describe_condition(c) }
}

// --- the cards' geometry ----------------------------------------------------------------------------------------------

pub fn max_rows(entry: &ScheduleEntry) -> usize {
    entry.conditions.iter().map(Vec::len).max().unwrap_or(0)
}

pub fn card_height(entry: &ScheduleEntry) -> i32 {
    CARD_HEADER + if entry.instruction.supports_conditions() { 24 + max_rows(entry) as i32 * 18 } else { 4 }
}

/// `getFieldSize`.
pub fn field_size(min: i32, s: &Summary, measure: Measure<'_>) -> i32 {
    (measure(&s.text) as i32 + if s.item.is_some() { 20 } else { 0 } + 16).max(min)
}

pub fn column_width(column: &[WaitCondition], measure: Measure<'_>) -> i32 {
    column.iter().map(|c| field_size(32, &condition_summary(c), measure)).max().unwrap_or(0)
}

pub fn scrollable(entry: &ScheduleEntry, measure: Measure<'_>) -> bool {
    let x: i32 = 26 + entry.conditions.iter().map(|c| column_width(c, measure) + 10).sum::<i32>();
    x + 16 > CARD_WIDTH - 26
}

/// `getConditionScroll`: how far the conditions are moved left for the horizontal position `scroll_index` (in columns).
pub fn condition_scroll(entry: &ScheduleEntry, scroll_index: f32, measure: Measure<'_>) -> f32 {
    let mut offset = 0.0;
    let mut index = scroll_index;
    for column in &entry.conditions {
        let part = index.min(1.0);
        offset += (column_width(column, measure) + 10) as f32 * part;
        index -= part;
    }
    offset
}

/// Where each card starts in the list (from the list's top, before the scroll) and the list's height.
pub fn card_tops(schedule: &Schedule) -> (Vec<i32>, i32) {
    let mut y = 25;
    let mut tops = Vec::new();
    for (i, e) in schedule.entries.iter().enumerate() {
        tops.push(y);
        y += card_height(e);
        if i + 1 < schedule.entries.len() {
            y += 10;
        }
    }
    (tops, y)
}

/// The furthest the list scrolls (`mouseScrolled`'s `max`).
pub fn max_scroll(schedule: &Schedule) -> f32 {
    let mut max = 40 - 173;
    for e in &schedule.entries {
        max += CARD_HEADER + 24 + max_rows(e) as i32 * 18 + 10;
    }
    max as f32
}

/// `LerpedFloat.chase(target, speed, EXP)`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Chase {
    pub value: f32,
    pub target: f32,
    pub speed: f32,
}

impl Chase {
    pub fn new(speed: f32) -> Chase {
        Chase { value: 0.0, target: 0.0, speed }
    }

    pub fn tick(&mut self) {
        let d = self.target - self.value;
        self.value = if d.abs() < 1e-3 { self.target } else { self.value + d * self.speed };
    }
}

// --- what a click lands on --------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hit {
    EditInstruction(usize),
    RemoveEntry(usize),
    Duplicate(usize),
    MoveUp(usize),
    MoveDown(usize),
    ScrollLeft(usize),
    ScrollRight(usize),
    EditCondition { entry: usize, column: usize, row: usize },
    AddCondition { entry: usize, column: usize },
    AddAlternative(usize),
    AddEntry,
}

/// `ScheduleScreen.action`: what is under the pointer (`rel` from the window's corner), with the list scrolled by `scroll` and each
/// card's conditions by `hscroll` (target columns).
pub fn hit(schedule: &Schedule, rel: (i32, i32), scroll: f32, hscroll: &[f32], measure: Measure<'_>) -> Option<Hit> {
    let mut x = rel.0 - 25;
    let mut y = rel.1 - 25;
    if !(0..205).contains(&x) || !(0..173).contains(&y) {
        return None;
    }
    y += scroll as i32;
    let entries = &schedule.entries;
    for (i, entry) in entries.iter().enumerate() {
        let card = card_height(entry);
        if y >= card + 5 {
            y -= card + 10;
            if y < 0 {
                return None;
            }
            continue;
        }
        let size = field_size(100, &instruction_summary(&entry.instruction), measure);
        if x > 25 && x <= 25 + size && y > 4 && y <= 20 {
            return Some(Hit::EditInstruction(i));
        }
        if x > 180 && x <= 192 {
            if y > 0 && y <= 14 {
                return Some(Hit::RemoveEntry(i));
            }
            if y > card - 14 {
                return Some(Hit::Duplicate(i));
            }
        }
        if x > 194 {
            if y > 7 && y <= 20 && i > 0 {
                return Some(Hit::MoveUp(i));
            }
            if y > 20 && y <= 33 && i + 1 < entries.len() {
                return Some(Hit::MoveDown(i));
            }
        }
        let target = hscroll.get(i).copied().unwrap_or(0.0);
        let center = (card - 8 + CARD_HEADER) / 2;
        if y > center - 1 && y <= center + 7 && scrollable(entry, measure) {
            if x > 12 && x <= 19 && target != 0.0 {
                return Some(Hit::ScrollLeft(i));
            }
            if x > 177 && x <= 184 && target != (entry.conditions.len() as f32 - 1.0) {
                return Some(Hit::ScrollRight(i));
            }
        }
        x -= 18;
        y -= 28;
        if x < 0 || y < 0 || x > 160 || !entry.instruction.supports_conditions() {
            return None;
        }
        x += condition_scroll(entry, 0.0, measure) as i32 - 8;
        // `getConditionScroll(entry, 0, i)` is the first column's own scroll in Create: it reads the chase's value at the
        // partial tick 0; the target is what a click is made against once the chase has settled.
        let _ = target;
        for (j, column) in entry.conditions.iter().enumerate() {
            if x < 0 {
                return None;
            }
            let w = column_width(column, measure);
            if x >= w {
                x -= w + 10;
                continue;
            }
            let row = y / 18;
            if (row as usize) < column.len() {
                return Some(Hit::EditCondition { entry: i, column: j, row: row as usize });
            }
            if y > 18 * column.len() as i32 && y <= 18 * column.len() as i32 + 10 && x >= w / 2 - 5 && x < w / 2 + 5 {
                return Some(Hit::AddCondition { entry: i, column: j });
            }
            return None;
        }
        if x < 0 || x > 15 || y > 20 {
            return None;
        }
        return Some(Hit::AddAlternative(i));
    }
    if x < 18 || x > 33 || y > 14 {
        return None;
    }
    Some(Hit::AddEntry)
}

/// Whether a condition can be removed (`canRemove`: it is not the last one of the stop).
pub fn can_remove(entry: &ScheduleEntry, column: usize) -> bool {
    entry.conditions.get(column).is_some_and(|c| c.len() > 1) || entry.conditions.len() > 1
}

/// The hover tooltip a hit has (`action` with a graphics).
pub fn tooltip(schedule: &Schedule, hit: &Hit) -> Vec<String> {
    let click = "Click to edit".to_owned();
    match hit {
        Hit::EditInstruction(i) => {
            let name = schedule.entries.get(*i).map_or("", |e| INSTRUCTION_NAMES[instruction_type(&e.instruction)]);
            vec![name.to_owned(), String::new(), click]
        }
        Hit::RemoveEntry(_) => vec!["Remove this entry".into()],
        Hit::Duplicate(_) => vec!["Duplicate this entry".into()],
        Hit::MoveUp(_) => vec!["Move Up".into()],
        Hit::MoveDown(_) => vec!["Move Down".into()],
        Hit::ScrollLeft(_) | Hit::ScrollRight(_) => Vec::new(),
        Hit::EditCondition { entry, column, row } => {
            let mut lines = vec!["Condition type".to_owned()];
            if let Some(c) = schedule.entries.get(*entry).and_then(|e| e.conditions.get(*column)).and_then(|c| c.get(*row)) {
                lines.push(CONDITION_NAMES[condition_type(c)].to_owned());
            }
            lines.push(String::new());
            lines.push(click);
            if schedule.entries.get(*entry).is_some_and(|e| can_remove(e, *column)) {
                lines.push("Right-click to remove".to_owned());
            }
            lines
        }
        Hit::AddCondition { .. } => vec!["Add another condition".into()],
        Hit::AddAlternative(_) => vec!["Add an alternative condition".into()],
        Hit::AddEntry => vec!["Add a new schedule entry".into()],
    }
}

// --- list edits -------------------------------------------------------------------------------------------------------

pub fn remove_entry(s: &mut Schedule, i: usize) {
    if i < s.entries.len() {
        s.entries.remove(i);
    }
    clamp_progress(s);
}

/// The copy goes in front of the card (`entries.add(indexOf(entry), clone)`).
pub fn duplicate_entry(s: &mut Schedule, i: usize) {
    if let Some(e) = s.entries.get(i).cloned() {
        s.entries.insert(i, e);
    }
}

pub fn move_entry(s: &mut Schedule, i: usize, up: bool) -> bool {
    let j = if up { i.checked_sub(1) } else { Some(i + 1).filter(|j| *j < s.entries.len()) };
    match j {
        Some(j) if i < s.entries.len() => {
            s.entries.swap(i, j);
            true
        }
        _ => false,
    }
}

/// Right click on a condition: it goes, and an emptied column with it.
pub fn remove_condition(s: &mut Schedule, entry: usize, column: usize, row: usize) -> bool {
    let Some(e) = s.entries.get_mut(entry) else { return false };
    if !can_remove(e, column) {
        return false;
    }
    let Some(c) = e.conditions.get_mut(column) else { return false };
    if row < c.len() {
        c.remove(row);
    }
    if c.is_empty() {
        e.conditions.remove(column);
    }
    true
}

/// `containerTick`: the saved progress stays within the stops.
pub fn clamp_progress(s: &mut Schedule) {
    s.saved_progress = if s.entries.is_empty() { 0 } else { s.saved_progress.clamp(0, s.entries.len() as i32 - 1) };
}

pub fn skip_progress(s: &mut Schedule) {
    if !s.entries.is_empty() {
        s.saved_progress = (s.saved_progress + 1) % s.entries.len() as i32;
    }
}

// --- the editor's fields ----------------------------------------------------------------------------------------------

/// What the editor is editing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Slot {
    Entry(usize),
    Condition { entry: usize, column: usize, row: usize },
    NewCondition { entry: usize, column: usize },
    NewAlternative(usize),
    NewEntry,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    Instruction(ScheduleInstruction),
    Condition(WaitCondition),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldKind {
    /// `ScrollInput`: `min..max_excl` stepped by `step` (`shift_step` with shift).
    Scroll { min: i32, max_excl: i32, step: i32, shift_step: i32, suffix: &'static str },
    /// `SelectionScrollInput`.
    Select { options: Vec<String> },
    /// An `EditBox`, digits only when `numeric`.
    Text { max: usize, numeric: bool },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldSpec {
    pub key: &'static str,
    /// From the editor line's left (`window + 77`).
    pub x: i32,
    pub w: i32,
    pub kind: FieldKind,
    pub title: &'static str,
}

fn scroll(key: &'static str, x: i32, w: i32, min: i32, max_excl: i32, shift_step: i32, title: &'static str) -> FieldSpec {
    FieldSpec { key, x, w, kind: FieldKind::Scroll { min, max_excl, step: 1, shift_step, suffix: "" }, title }
}

fn select(key: &'static str, x: i32, w: i32, options: &[&str], title: &'static str) -> FieldSpec {
    FieldSpec { key, x, w, kind: FieldKind::Select { options: options.iter().map(|s| (*s).to_owned()).collect() }, title }
}

/// `initConfigurationWidgets` of the input.
pub fn fields(input: &Input) -> Vec<FieldSpec> {
    use WaitCondition as C;
    match input {
        Input::Instruction(i) => match i {
            ScheduleInstruction::Destination { .. } | ScheduleInstruction::PackageRetrieval { .. } | ScheduleInstruction::Rename { .. } => {
                vec![FieldSpec { key: "Text", x: 0, w: 121, kind: FieldKind::Text { max: 64, numeric: false }, title: "" }]
            }
            ScheduleInstruction::Throttle { .. } => vec![FieldSpec {
                key: "Value",
                x: 0,
                w: 50,
                kind: FieldKind::Scroll { min: 5, max_excl: 101, step: 5, shift_step: 25, suffix: "%" },
                title: "Max Speed",
            }],
            ScheduleInstruction::PackageDelivery => Vec::new(),
        },
        Input::Condition(c) => match c {
            C::Delay(_) | C::Idle(_) => vec![
                scroll("Value", 0, 31, 0, 121, 15, "Duration"),
                select("TimeUnit", 36, 85, &["Ticks", "Seconds", "Minutes"], "Time Unit"),
            ],
            C::TimeOfDay(_) => vec![
                scroll("Hour", 0, 16, 0, 24, 6, "Hour"),
                scroll("Minute", 18, 16, 0, 60, 6, "Minute"),
                select(
                    "Rotation",
                    52,
                    62,
                    &["Every 24 hours", "Every 12 hours", "Every 6 hours", "Every 4 hours", "Every 3 hours", "Every 2 hours", "Every hour", "Every 45 minutes", "Every 30 minutes", "Every 15 minutes"],
                    "Rotation",
                ),
            ],
            C::FluidThreshold(_) | C::ItemThreshold(_) => {
                let measure: &[&str] = if matches!(c, C::FluidThreshold(_)) { &["Buckets"] } else { &["Items", "Stacks"] };
                vec![
                    select("Operator", 0, 24, &[">", "<", "="], "Train holds"),
                    FieldSpec { key: "Threshold", x: 29, w: 41, kind: FieldKind::Text { max: 9, numeric: true }, title: "" },
                    select("Measure", 71, 50, measure, "Measure"),
                ]
            }
            C::RedstoneLink { .. } => vec![select("Inverted", 20, 101, &["Powered", "Unpowered"], "Frequency state")],
            C::PlayerCount { .. } => vec![
                scroll("Count", 0, 31, 0, 21, 5, "Players"),
                select("Exact", 36, 85, &["Exactly", "Or Above"], "Condition"),
            ],
            C::Unloaded | C::Powered => Vec::new(),
        },
    }
}

pub fn int_value(input: &Input, key: &str) -> i32 {
    use WaitCondition as C;
    match (input, key) {
        (Input::Instruction(ScheduleInstruction::Throttle { value }), "Value") => *value,
        (Input::Condition(C::Delay(t) | C::Idle(t)), "Value") => t.value,
        (Input::Condition(C::Delay(t) | C::Idle(t)), "TimeUnit") => t.unit,
        (Input::Condition(C::TimeOfDay(t)), "Hour") => t.hour,
        (Input::Condition(C::TimeOfDay(t)), "Minute") => t.minute,
        (Input::Condition(C::TimeOfDay(t)), "Rotation") => t.rotation,
        (Input::Condition(C::FluidThreshold(t) | C::ItemThreshold(t)), "Operator") => t.operator,
        (Input::Condition(C::FluidThreshold(t) | C::ItemThreshold(t)), "Measure") => t.measure,
        (Input::Condition(C::RedstoneLink { inverted, .. }), "Inverted") => *inverted,
        (Input::Condition(C::PlayerCount { count, .. }), "Count") => *count,
        (Input::Condition(C::PlayerCount { exact, .. }), "Exact") => *exact,
        _ => 0,
    }
}

pub fn set_int(input: &mut Input, key: &str, v: i32) {
    use WaitCondition as C;
    match (input, key) {
        (Input::Instruction(ScheduleInstruction::Throttle { value }), "Value") => *value = v,
        (Input::Condition(C::Delay(t) | C::Idle(t)), "Value") => t.value = v,
        (Input::Condition(C::Delay(t) | C::Idle(t)), "TimeUnit") => t.unit = v,
        (Input::Condition(C::TimeOfDay(t)), "Hour") => t.hour = v,
        (Input::Condition(C::TimeOfDay(t)), "Minute") => t.minute = v,
        (Input::Condition(C::TimeOfDay(t)), "Rotation") => t.rotation = v,
        (Input::Condition(C::FluidThreshold(t) | C::ItemThreshold(t)), "Operator") => t.operator = v,
        (Input::Condition(C::FluidThreshold(t) | C::ItemThreshold(t)), "Measure") => t.measure = v,
        (Input::Condition(C::RedstoneLink { inverted, .. }), "Inverted") => *inverted = v,
        (Input::Condition(C::PlayerCount { count, .. }), "Count") => *count = v,
        (Input::Condition(C::PlayerCount { exact, .. }), "Exact") => *exact = v,
        _ => {}
    }
}

pub fn text_value(input: &Input, key: &str) -> String {
    use WaitCondition as C;
    match (input, key) {
        (
            Input::Instruction(
                ScheduleInstruction::Destination { text } | ScheduleInstruction::PackageRetrieval { text } | ScheduleInstruction::Rename { text },
            ),
            "Text",
        ) => text.clone(),
        (Input::Condition(C::FluidThreshold(t) | C::ItemThreshold(t)), "Threshold") => t.threshold.clone(),
        _ => String::new(),
    }
}

pub fn set_text(input: &mut Input, key: &str, v: &str) {
    use WaitCondition as C;
    match (input, key) {
        (
            Input::Instruction(
                ScheduleInstruction::Destination { text } | ScheduleInstruction::PackageRetrieval { text } | ScheduleInstruction::Rename { text },
            ),
            "Text",
        ) => *text = v.to_owned(),
        (Input::Condition(C::FluidThreshold(t) | C::ItemThreshold(t)), "Threshold") => t.threshold = v.to_owned(),
        _ => {}
    }
}

/// `slotsTargeted`.
pub fn slot_count(input: &Input) -> usize {
    match input {
        Input::Condition(WaitCondition::FluidThreshold(_) | WaitCondition::ItemThreshold(_)) => 1,
        Input::Condition(WaitCondition::RedstoneLink { .. }) => 2,
        _ => 0,
    }
}

pub fn slot_item(input: &Input, i: usize) -> Option<String> {
    match input {
        Input::Condition(WaitCondition::FluidThreshold(t) | WaitCondition::ItemThreshold(t)) if i == 0 => t.filter.clone(),
        Input::Condition(WaitCondition::RedstoneLink { frequency, .. }) => frequency.get(i).filter(|f| !f.is_empty()).cloned(),
        _ => None,
    }
}

pub fn set_slot_item(input: &mut Input, i: usize, item: Option<String>) {
    match input {
        Input::Condition(WaitCondition::FluidThreshold(t) | WaitCondition::ItemThreshold(t)) if i == 0 => t.filter = item,
        Input::Condition(WaitCondition::RedstoneLink { frequency, .. }) => {
            if let Some(f) = frequency.get_mut(i) {
                *f = item.unwrap_or_default();
            }
        }
        _ => {}
    }
}

/// The items the inventory grid offers a slot: a fluid filter is a container (a bucket or bottle) where there is one.
pub fn picker_items(all: &[String], fluid: bool) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in all {
        if !out.contains(id) {
            out.push(id.clone());
        }
    }
    if fluid {
        let containers: Vec<String> = out.iter().filter(|i| i.ends_with("bucket") || i.ends_with("bottle") || i.ends_with("potion")).cloned().collect();
        if !containers.is_empty() {
            out = containers;
        }
    }
    out.truncate(36);
    out
}

pub const EDITOR_TYPE: Rect = Rect::new(56, 65, 143, 16);
pub const EDITOR_CONFIRM: Rect = Rect::new(224, 87, 18, 18);
pub const EDITOR_DELETE: Rect = Rect::new(11, 87, 18, 18);
/// The editor line's left edge and the strip's top.
pub const LINE_X: i32 = 77;
pub const LINE_Y: i32 = 87;

pub fn field_rect(spec: &FieldSpec) -> Rect {
    Rect::new(LINE_X + spec.x, LINE_Y, spec.w, 18)
}

pub fn slot_rect(i: usize) -> Rect {
    Rect::new(53 + 20 * i as i32, 87, 18, 18)
}

/// The inventory grid's cell `i` (`addPlayerSlots(46, 140)`: three rows, then the hotbar row apart).
pub fn picker_rect(i: usize) -> Rect {
    let (col, row) = ((i % 9) as i32, (i / 9) as i32);
    Rect::new(46 + col * 18, if row == 3 { 198 } else { 140 + row * 18 }, 18, 18)
}

/// Create's digital clock (`getDigitalDisplay`, 24 hour).
pub fn digital(hour: i32, minute: i32) -> String {
    format!("{hour:02}:{minute:02}")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditorHit {
    Type,
    Field(usize),
    Slot(usize),
    Picker(usize),
    Confirm,
    Delete,
}

#[derive(Clone, Debug)]
pub struct Editor {
    pub slot: Slot,
    pub input: Input,
    pub allow_delete: bool,
    pub fields: Vec<FieldSpec>,
    /// The `EditBox` of the input's text field, if it has one.
    pub text: Option<TextField>,
    /// The ghost slot the next picked item goes to.
    pub slot_focus: usize,
}

impl Editor {
    pub fn new(slot: Slot, input: Input, allow_delete: bool) -> Editor {
        let mut e = Editor { slot, input, allow_delete, fields: Vec::new(), text: None, slot_focus: 0 };
        e.rebuild();
        e
    }

    fn rebuild(&mut self) {
        self.fields = fields(&self.input);
        self.text = self.fields.iter().find_map(|f| match f.kind {
            FieldKind::Text { max, .. } => {
                let mut t = TextField::new(max);
                t.set(&text_value(&self.input, f.key));
                Some(t)
            }
            _ => None,
        });
        self.slot_focus = 0;
    }

    pub fn type_index(&self) -> usize {
        match &self.input {
            Input::Instruction(i) => instruction_type(i),
            Input::Condition(c) => condition_type(c),
        }
    }

    pub fn type_count(&self) -> usize {
        match &self.input {
            Input::Instruction(_) => INSTRUCTION_NAMES.len(),
            Input::Condition(_) => CONDITION_NAMES.len(),
        }
    }

    pub fn type_name(&self) -> &'static str {
        match &self.input {
            Input::Instruction(i) => INSTRUCTION_NAMES[instruction_type(i)],
            Input::Condition(c) => CONDITION_NAMES[condition_type(c)],
        }
    }

    /// The type selector's callback: a fresh input of that type (nothing when it is the same one).
    pub fn set_type(&mut self, index: usize) {
        let index = index % self.type_count();
        if index == self.type_index() {
            return;
        }
        self.input = match &self.input {
            Input::Instruction(_) => Input::Instruction(ScheduleInstruction::from_id(super::schedule::INSTRUCTION_TYPES[index])),
            Input::Condition(_) => Input::Condition(WaitCondition::from_id(super::schedule::CONDITION_TYPES[index]).unwrap_or(WaitCondition::Unloaded)),
        };
        self.rebuild();
    }

    pub fn step_type(&mut self, delta: i32) {
        let n = self.type_count() as i32;
        self.set_type((self.type_index() as i32 + delta).rem_euclid(n) as usize);
    }

    /// Steps field `i` (a click or the wheel): `delta` is +1 or -1; scroll fields clamp, selections wrap.
    pub fn step_field(&mut self, i: usize, delta: i32, shift: bool) {
        let Some(spec) = self.fields.get(i).cloned() else { return };
        let v = int_value(&self.input, spec.key);
        match &spec.kind {
            FieldKind::Scroll { min, max_excl, step, shift_step, .. } => {
                let by = if shift { *shift_step } else { *step };
                set_int(&mut self.input, spec.key, (v + delta * by).clamp(*min, *max_excl - 1));
            }
            FieldKind::Select { options } => {
                set_int(&mut self.input, spec.key, (v + delta).rem_euclid(options.len() as i32));
            }
            FieldKind::Text { .. } => {}
        }
    }

    /// What a field shows (its label).
    pub fn field_label(&self, i: usize) -> String {
        let Some(spec) = self.fields.get(i) else { return String::new() };
        let v = int_value(&self.input, spec.key);
        match &spec.kind {
            FieldKind::Scroll { suffix, .. } => {
                if spec.key == "Hour" {
                    digital(v, int_value(&self.input, "Minute"))
                } else if spec.key == "Minute" {
                    String::new()
                } else {
                    format!("{v}{suffix}")
                }
            }
            FieldKind::Select { options } => options.get(v.rem_euclid(options.len() as i32) as usize).cloned().unwrap_or_default(),
            FieldKind::Text { .. } => String::new(),
        }
    }

    /// What is under the pointer (`rel` from the window's corner).
    pub fn hit(&self, rel: (i32, i32), picker_len: usize) -> Option<EditorHit> {
        let p = [rel.0 as f32, rel.1 as f32];
        let at = |r: Rect| r.contains(0, 0, p);
        if at(EDITOR_CONFIRM) {
            return Some(EditorHit::Confirm);
        }
        if self.allow_delete && at(EDITOR_DELETE) {
            return Some(EditorHit::Delete);
        }
        if at(EDITOR_TYPE) {
            return Some(EditorHit::Type);
        }
        for (i, f) in self.fields.iter().enumerate() {
            if at(field_rect(f)) {
                return Some(EditorHit::Field(i));
            }
        }
        for i in 0..slot_count(&self.input) {
            if at(slot_rect(i)) {
                return Some(EditorHit::Slot(i));
            }
        }
        (0..picker_len).find(|i| at(picker_rect(*i))).map(EditorHit::Picker)
    }

    /// Writes the text box into the input (every edit).
    pub fn sync_text(&mut self) {
        let Some(t) = &self.text else { return };
        let Some(spec) = self.fields.iter().find(|f| matches!(f.kind, FieldKind::Text { .. })) else { return };
        let value = t.value();
        set_text(&mut self.input, spec.key, &value);
    }

    pub fn text_focused(&self) -> bool {
        self.text.as_ref().is_some_and(|t| t.focused)
    }

    /// `onEditorClose(true)`: the input goes into the schedule where it was opened.
    pub fn confirm(mut self, s: &mut Schedule) {
        self.sync_text();
        match (self.slot, self.input) {
            (Slot::Entry(i), Input::Instruction(instr)) => {
                if let Some(e) = s.entries.get_mut(i) {
                    e.instruction = instr;
                }
            }
            (Slot::Condition { entry, column, row }, Input::Condition(c)) => {
                if let Some(col) = s.entries.get_mut(entry).and_then(|e| e.conditions.get_mut(column)) {
                    if row < col.len() {
                        col[row] = c;
                    }
                }
            }
            (Slot::NewCondition { entry, column }, Input::Condition(c)) => {
                if let Some(col) = s.entries.get_mut(entry).and_then(|e| e.conditions.get_mut(column)) {
                    col.push(c);
                }
            }
            (Slot::NewAlternative(entry), Input::Condition(c)) => {
                if let Some(e) = s.entries.get_mut(entry) {
                    e.conditions.push(vec![c]);
                }
            }
            (Slot::NewEntry, Input::Instruction(instr)) => s.entries.push(new_stop(instr)),
            _ => {}
        }
    }

    /// `onEditorClose(false)`: the trash button (an edited condition goes, a new one is not added).
    pub fn delete(self, s: &mut Schedule) {
        if let Slot::Condition { entry, column, row } = self.slot {
            remove_condition(s, entry, column, row);
        }
    }
}

/// What a click on the list starts editing.
pub fn start_editing(s: &Schedule, hit: &Hit) -> Option<Editor> {
    use WaitCondition::Delay;
    let delay = || Input::Condition(Delay(Default::default()));
    Some(match hit {
        Hit::EditInstruction(i) => Editor::new(Slot::Entry(*i), Input::Instruction(s.entries.get(*i)?.instruction.clone()), false),
        Hit::EditCondition { entry, column, row } => {
            let e = s.entries.get(*entry)?;
            let c = e.conditions.get(*column)?.get(*row)?.clone();
            Editor::new(Slot::Condition { entry: *entry, column: *column, row: *row }, Input::Condition(c), can_remove(e, *column))
        }
        Hit::AddCondition { entry, column } => Editor::new(Slot::NewCondition { entry: *entry, column: *column }, delay(), true),
        Hit::AddAlternative(entry) => Editor::new(Slot::NewAlternative(*entry), delay(), true),
        Hit::AddEntry => Editor::new(Slot::NewEntry, Input::Instruction(ScheduleInstruction::from_id("destination")), true),
        _ => return None,
    })
}

// --- the whole screen's state -------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Out {
    /// The confirm button: close the screen (which saves).
    Close,
}

pub struct ScheduleScreen {
    pub schedule: Schedule,
    pub items: Vec<String>,
    pub scroll: Chase,
    pub hscroll: Vec<Chase>,
    pub editor: Option<Editor>,
}

impl ScheduleScreen {
    pub fn new(schedule: Schedule, items: Vec<String>) -> ScheduleScreen {
        let mut s = ScheduleScreen { schedule, items, scroll: Chase::new(0.3), hscroll: Vec::new(), editor: None };
        s.sync();
        s
    }

    fn sync(&mut self) {
        self.hscroll.resize(self.schedule.entries.len(), Chase::new(0.5));
        for (c, e) in self.hscroll.iter_mut().zip(&self.schedule.entries) {
            c.target = c.target.min((e.conditions.len() as f32 - 1.0).max(0.0));
        }
        clamp_progress(&mut self.schedule);
        let max = max_scroll(&self.schedule).max(0.0);
        self.scroll.target = self.scroll.target.clamp(0.0, max);
    }

    pub fn tick(&mut self) {
        self.sync();
        self.scroll.tick();
        for c in &mut self.hscroll {
            c.tick();
        }
    }

    pub fn targets(&self) -> Vec<f32> {
        self.hscroll.iter().map(|c| c.target).collect()
    }

    /// The picker's items for the open editor.
    pub fn picker(&self) -> Vec<String> {
        match &self.editor {
            Some(e) if slot_count(&e.input) > 0 => picker_items(&self.items, matches!(e.input, Input::Condition(WaitCondition::FluidThreshold(_)))),
            _ => Vec::new(),
        }
    }

    pub fn hover(&self, rel: (i32, i32), measure: Measure<'_>) -> Option<Hit> {
        if self.editor.is_some() {
            return None;
        }
        hit(&self.schedule, rel, self.scroll.value, &self.targets(), measure)
    }

    /// A click at `rel` (from the window's corner): button 0 left, 1 right.
    pub fn click(&mut self, rel: (i32, i32), button: i32, shift: bool, measure: Measure<'_>) -> Vec<Out> {
        let mut out = Vec::new();
        if self.editor.is_some() {
            self.click_editor(rel, button, shift);
            return out;
        }
        let p = [rel.0 as f32, rel.1 as f32];
        let at = |r: Rect| r.contains(0, 0, p);
        if button == 0 && at(CONFIRM) {
            out.push(Out::Close);
            return out;
        }
        if button == 0 && at(CYCLIC) {
            self.schedule.cyclic = !self.schedule.cyclic;
            return out;
        }
        if button == 0 && at(RESET) && self.schedule.saved_progress > 0 {
            self.schedule.saved_progress = 0;
            return out;
        }
        if button == 0 && at(SKIP) && self.schedule.entries.len() > 1 {
            skip_progress(&mut self.schedule);
            return out;
        }
        let Some(h) = hit(&self.schedule, rel, self.scroll.value, &self.targets(), measure) else { return out };
        match (&h, button) {
            (Hit::RemoveEntry(i), 0) => remove_entry(&mut self.schedule, *i),
            (Hit::Duplicate(i), 0) => duplicate_entry(&mut self.schedule, *i),
            (Hit::MoveUp(i), 0) => {
                move_entry(&mut self.schedule, *i, true);
            }
            (Hit::MoveDown(i), 0) => {
                move_entry(&mut self.schedule, *i, false);
            }
            (Hit::ScrollLeft(i), 0) => {
                if let Some(c) = self.hscroll.get_mut(*i) {
                    c.target = (c.target - 1.0).max(0.0);
                }
            }
            (Hit::ScrollRight(i), 0) => {
                let n = self.schedule.entries.get(*i).map_or(1, |e| e.conditions.len());
                if let Some(c) = self.hscroll.get_mut(*i) {
                    c.target = (c.target + 1.0).min(n as f32 - 1.0);
                }
            }
            (Hit::EditCondition { entry, column, row }, 1) => {
                remove_condition(&mut self.schedule, *entry, *column, *row);
            }
            (_, 0) => self.editor = start_editing(&self.schedule, &h),
            _ => {}
        }
        self.sync();
        out
    }

    fn click_editor(&mut self, rel: (i32, i32), button: i32, shift: bool) {
        let picker = self.picker();
        let Some(editor) = &mut self.editor else { return };
        if let Some(t) = &mut editor.text {
            t.focus(false);
        }
        let delta = if button == 1 { -1 } else { 1 };
        match editor.hit(rel, picker.len()) {
            Some(EditorHit::Confirm) if button == 0 => {
                if let Some(e) = self.editor.take() {
                    e.confirm(&mut self.schedule);
                }
            }
            Some(EditorHit::Delete) if button == 0 => {
                if let Some(e) = self.editor.take() {
                    e.delete(&mut self.schedule);
                }
            }
            Some(EditorHit::Type) => editor.step_type(delta),
            Some(EditorHit::Field(i)) => {
                if matches!(editor.fields[i].kind, FieldKind::Text { .. }) {
                    if let Some(t) = &mut editor.text {
                        t.focus(true);
                        t.select_all();
                    }
                } else {
                    editor.step_field(i, delta, shift);
                }
            }
            Some(EditorHit::Slot(i)) => {
                if button == 1 {
                    set_slot_item(&mut editor.input, i, None);
                }
                editor.slot_focus = i;
            }
            Some(EditorHit::Picker(i)) if button == 0 => {
                let focus = editor.slot_focus;
                set_slot_item(&mut editor.input, focus, picker.get(i).cloned());
            }
            _ => {}
        }
        self.sync();
    }

    /// The wheel at `rel`: `dy` positive is up.
    pub fn scrolled(&mut self, rel: (i32, i32), dy: f32, shift: bool, measure: Measure<'_>) {
        let picker = self.picker();
        let delta = if dy > 0.0 { 1 } else { -1 };
        if let Some(editor) = &mut self.editor {
            match editor.hit(rel, picker.len()) {
                Some(EditorHit::Type) => editor.step_type(delta),
                Some(EditorHit::Field(i)) => editor.step_field(i, delta, shift),
                _ => {}
            }
            return;
        }
        if shift {
            // `hasShiftDown`: the card's conditions scroll sideways.
            let mut y = rel.1 - 25 + self.scroll.value as i32;
            for (i, e) in self.schedule.entries.iter().enumerate() {
                let card = CARD_HEADER + 24 + max_rows(e) as i32 * 18;
                if y >= card {
                    y -= card + 9;
                    if y < 0 {
                        break;
                    }
                    continue;
                }
                if !scrollable(e, measure) || y < 24 || rel.0 < 25 || rel.0 > 205 {
                    break;
                }
                let n = e.conditions.len() as f32;
                if let Some(c) = self.hscroll.get_mut(i) {
                    if dy > 0.0 && c.target != 0.0 {
                        c.target -= 1.0;
                    } else if dy < 0.0 && c.target != n - 1.0 {
                        c.target += 1.0;
                    }
                }
                return;
            }
        }
        let max = max_scroll(&self.schedule);
        self.scroll.target = if max > 0.0 { (self.scroll.target - dy * 12.0).clamp(0.0, max).trunc() } else { 0.0 };
    }

    /// A typed character, for the editor's text box.
    pub fn typed(&mut self, c: char) -> bool {
        let Some(e) = &mut self.editor else { return false };
        let numeric = e.fields.iter().any(|f| matches!(f.kind, FieldKind::Text { numeric: true, .. }));
        let Some(t) = &mut e.text else { return false };
        if !t.focused {
            return false;
        }
        if !numeric || c.is_ascii_digit() {
            t.insert(c);
        }
        e.sync_text();
        true
    }

    /// A key (vanilla's name). True when the screen took it (Enter confirms the editor, as `keyPressed` does).
    pub fn key(&mut self, key: &str) -> bool {
        let Some(e) = &mut self.editor else { return false };
        if !e.text_focused() {
            return false;
        }
        if key.ends_with("enter") {
            if let Some(e) = self.editor.take() {
                e.confirm(&mut self.schedule);
            }
            self.sync();
            return true;
        }
        let took = e.text.as_mut().is_some_and(|t| t.key(key));
        e.sync_text();
        took
    }

    /// Whether Escape should close the whole screen: not while the editor is open (it only leaves the editor, without applying).
    pub fn escape(&mut self) -> bool {
        if self.editor.take().is_some() {
            return false;
        }
        true
    }
}

// --- the messages -----------------------------------------------------------------------------------------------------

const SEP: char = '\u{1f}';

fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        if c == '"' || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

/// SNBT text of the subset the schedule's tree uses.
pub fn to_snbt(v: &Value) -> String {
    match v {
        Value::Byte(n) => format!("{n}b"),
        Value::Short(n) => format!("{n}s"),
        Value::Int(n) => n.to_string(),
        Value::Long(n) => format!("{n}l"),
        Value::Float(n) => format!("{n}f"),
        Value::Double(n) => format!("{n}d"),
        Value::Str(s) => quote(s),
        Value::List(items) => format!("[{}]", items.iter().map(to_snbt).collect::<Vec<_>>().join(",")),
        Value::Compound(fields) => format!("{{{}}}", fields.iter().map(|(k, v)| format!("{}:{}", quote(k), to_snbt(v))).collect::<Vec<_>>().join(",")),
        _ => "0".to_owned(),
    }
}

pub fn encode_schedule(s: &Schedule) -> String {
    to_snbt(&write_schedule(s))
}

/// Reads a schedule from a message, cut down to the limits.
pub fn decode_schedule(text: &str) -> Option<Schedule> {
    let (value, _) = snbt::parse(text).ok()?;
    let Value::Compound(fields) = value else { return None };
    let mut s = read_schedule(&fields);
    s.entries.truncate(MAX_ENTRIES);
    for e in &mut s.entries {
        e.conditions.truncate(MAX_COLUMN);
        for c in &mut e.conditions {
            c.truncate(MAX_COLUMN);
        }
        e.conditions.retain(|c| !c.is_empty());
    }
    clamp_progress(&mut s);
    Some(s)
}

/// The server's message that opens the screen: the schedule, then the ids of the player's items.
pub fn encode_open(s: &Schedule, items: &[String]) -> String {
    format!("{}{SEP}{}", encode_schedule(s), items.join(","))
}

pub fn decode_open(text: &str) -> Option<(Schedule, Vec<String>)> {
    let (schedule, items) = text.split_once(SEP)?;
    let items = items.split(',').filter(|i| !i.is_empty()).map(str::to_owned).collect();
    Some((decode_schedule(schedule)?, items))
}

/// The distinct item ids of `(id, count)` stacks, schedules left out.
pub fn item_ids(stacks: &[(String, u32)]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (id, _) in stacks {
        if !out.contains(id) && id != "create:schedule" {
            out.push(id.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::trains::schedule::{Threshold, TimedWait};

    fn measure(s: &str) -> f32 {
        s.chars().count() as f32 * 6.0
    }

    fn two_stops() -> Schedule {
        let mut s = Schedule::default();
        s.entries.push(new_stop(ScheduleInstruction::Destination { text: "A".into() }));
        s.entries.push(new_stop(ScheduleInstruction::Destination { text: "B".into() }));
        s
    }

    #[test]
    fn a_card_is_as_tall_as_its_rows_make_it() {
        let mut s = two_stops();
        assert_eq!(card_height(&s.entries[0]), 22 + 24 + 18);
        s.entries[0].conditions[0].push(WaitCondition::Powered);
        assert_eq!(card_height(&s.entries[0]), 22 + 24 + 36);
        s.entries.push(new_stop(ScheduleInstruction::Throttle { value: 50 }));
        assert_eq!(card_height(&s.entries[2]), 26);
    }

    #[test]
    fn clicks_find_the_parts_of_the_first_card() {
        let s = two_stops();
        let h = |x, y| hit(&s, (x, y), 0.0, &[0.0, 0.0], &measure);
        // The card starts at (25, 25): its summary strip, the buttons on its right, the first condition, its append button.
        assert_eq!(h(25 + 40, 25 + 10), Some(Hit::EditInstruction(0)));
        assert_eq!(h(25 + 186, 25 + 5), Some(Hit::RemoveEntry(0)));
        assert_eq!(h(25 + 186, 25 + 60), Some(Hit::Duplicate(0)));
        assert_eq!(h(25 + 196, 25 + 25), Some(Hit::MoveDown(0)));
        assert_eq!(h(25 + 196, 25 + 12), None);
        assert!(matches!(h(25 + 40, 25 + 32), Some(Hit::EditCondition { entry: 0, column: 0, row: 0 })));
        assert_eq!(h(25 + 100, 25 + 100), None);
    }

    #[test]
    fn the_second_card_moves_up_and_the_first_down() {
        let s = two_stops();
        let top = 25 + card_height(&s.entries[0]) + 10;
        assert_eq!(hit(&s, (25 + 196, top + 12), 0.0, &[0.0; 2], &measure), Some(Hit::MoveUp(1)));
        assert_eq!(hit(&s, (25 + 196, 25 + 25), 0.0, &[0.0; 2], &measure), Some(Hit::MoveDown(0)));
    }

    #[test]
    fn the_plus_after_the_last_card_adds_an_entry() {
        let s = Schedule::default();
        assert_eq!(hit(&s, (25 + 20, 25 + 5), 0.0, &[], &measure), Some(Hit::AddEntry));
        assert_eq!(hit(&s, (25 + 100, 25 + 5), 0.0, &[], &measure), None);
        assert_eq!(hit(&s, (5, 5), 0.0, &[], &measure), None);
    }

    #[test]
    fn list_edits_keep_the_progress_inside() {
        let mut s = two_stops();
        s.saved_progress = 1;
        remove_entry(&mut s, 1);
        assert_eq!(s.saved_progress, 0);
        duplicate_entry(&mut s, 0);
        assert_eq!(s.entries.len(), 2);
        assert!(!move_entry(&mut s, 0, true));
        assert!(move_entry(&mut s, 0, false));
        skip_progress(&mut s);
        assert_eq!(s.saved_progress, 1);
        skip_progress(&mut s);
        assert_eq!(s.saved_progress, 0);
    }

    #[test]
    fn the_last_condition_of_a_stop_can_not_be_removed() {
        let mut s = two_stops();
        assert!(!remove_condition(&mut s, 0, 0, 0));
        s.entries[0].conditions[0].push(WaitCondition::Powered);
        assert!(remove_condition(&mut s, 0, 0, 1));
        assert_eq!(s.entries[0].conditions[0].len(), 1);
        s.entries[0].conditions.push(vec![WaitCondition::Unloaded]);
        assert!(remove_condition(&mut s, 0, 0, 0));
        assert_eq!(s.entries[0].conditions, vec![vec![WaitCondition::Unloaded]]);
    }

    #[test]
    fn adding_an_entry_through_the_editor() {
        let mut screen = ScheduleScreen::new(Schedule::default(), Vec::new());
        screen.click((25 + 20, 25 + 5), 0, false, &measure);
        let editor = screen.editor.as_mut().unwrap();
        assert_eq!(editor.type_name(), "Travel to Station");
        assert_eq!(editor.fields.len(), 1);
        editor.text.as_mut().unwrap().focus(true);
        for c in "Mine".chars() {
            assert!(screen.typed(c));
        }
        assert!(screen.key("key.keyboard.enter"));
        assert!(screen.editor.is_none());
        assert_eq!(screen.schedule.entries[0].instruction, ScheduleInstruction::Destination { text: "Mine".into() });
        assert_eq!(screen.schedule.entries[0].conditions.len(), 1);
    }

    #[test]
    fn changing_the_type_makes_a_fresh_input_with_its_fields() {
        let mut e = Editor::new(Slot::NewAlternative(0), Input::Condition(WaitCondition::Delay(TimedWait::default())), true);
        assert_eq!(e.fields.iter().map(|f| f.key).collect::<Vec<_>>(), vec!["Value", "TimeUnit"]);
        e.step_field(0, 1, true);
        assert_eq!(int_value(&e.input, "Value"), 20);
        e.step_field(1, 1, false);
        assert_eq!(int_value(&e.input, "TimeUnit"), 2);
        e.step_field(1, 1, false);
        assert_eq!(int_value(&e.input, "TimeUnit"), 0);
        e.set_type(3);
        assert_eq!(e.type_name(), "Item Cargo Threshold");
        assert_eq!(slot_count(&e.input), 1);
        assert!(e.text.is_some());
        assert_eq!(e.fields.iter().map(|f| f.key).collect::<Vec<_>>(), vec!["Operator", "Threshold", "Measure"]);
        e.step_type(-1);
        assert_eq!(e.type_name(), "Fluid Cargo Threshold");
    }

    #[test]
    fn scroll_fields_clamp_and_selections_wrap() {
        let mut e = Editor::new(Slot::NewEntry, Input::Instruction(ScheduleInstruction::Throttle { value: 100 }), true);
        e.step_field(0, 1, false);
        assert_eq!(int_value(&e.input, "Value"), 100);
        e.step_field(0, -1, true);
        assert_eq!(int_value(&e.input, "Value"), 75);
        assert_eq!(e.field_label(0), "75%");
        let mut c = Editor::new(Slot::NewEntry, Input::Condition(WaitCondition::TimeOfDay(Default::default())), true);
        c.step_field(0, 1, true);
        assert_eq!(c.field_label(0), "14:00");
        c.step_field(2, -1, false);
        assert_eq!(int_value(&c.input, "Rotation"), 4);
    }

    #[test]
    fn a_ghost_slot_takes_the_picked_item_and_a_right_click_clears_it() {
        let mut s = Schedule::default();
        s.entries.push(new_stop(ScheduleInstruction::Destination { text: "A".into() }));
        s.entries[0].conditions[0][0] = WaitCondition::ItemThreshold(Threshold::default());
        let mut screen = ScheduleScreen::new(s, vec!["minecraft:iron_ingot".into(), "minecraft:bucket".into()]);
        let edit = Hit::EditCondition { entry: 0, column: 0, row: 0 };
        screen.editor = start_editing(&screen.schedule, &edit);
        assert_eq!(screen.picker().len(), 2);
        let cell = picker_rect(1);
        screen.click((cell.x + 2, cell.y + 2), 0, false, &measure);
        assert_eq!(slot_item(&screen.editor.as_ref().unwrap().input, 0).as_deref(), Some("minecraft:bucket"));
        let slot = slot_rect(0);
        screen.click((slot.x + 2, slot.y + 2), 1, false, &measure);
        assert_eq!(slot_item(&screen.editor.as_ref().unwrap().input, 0), None);
        let cell = picker_rect(0);
        screen.click((cell.x + 2, cell.y + 2), 0, false, &measure);
        screen.click((EDITOR_CONFIRM.x + 2, EDITOR_CONFIRM.y + 2), 0, false, &measure);
        match &screen.schedule.entries[0].conditions[0][0] {
            WaitCondition::ItemThreshold(t) => assert_eq!(t.filter.as_deref(), Some("minecraft:iron_ingot")),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_fluid_filter_offers_containers_and_the_grid_takes_36() {
        let items: Vec<String> = ["minecraft:stone", "minecraft:water_bucket", "minecraft:stone"].iter().map(|s| (*s).to_owned()).collect();
        assert_eq!(picker_items(&items, false), vec!["minecraft:stone", "minecraft:water_bucket"]);
        assert_eq!(picker_items(&items, true), vec!["minecraft:water_bucket"]);
        let many: Vec<String> = (0..50).map(|i| format!("a:{i}")).collect();
        assert_eq!(picker_items(&many, false).len(), 36);
        assert_eq!(picker_rect(27), Rect::new(46, 198, 18, 18));
    }

    #[test]
    fn the_buttons_below_toggle_the_loop_and_the_progress() {
        let mut screen = ScheduleScreen::new(two_stops(), Vec::new());
        screen.click((CYCLIC.x + 3, CYCLIC.y + 3), 0, false, &measure);
        assert!(!screen.schedule.cyclic);
        screen.click((SKIP.x + 3, SKIP.y + 3), 0, false, &measure);
        assert_eq!(screen.schedule.saved_progress, 1);
        screen.click((RESET.x + 3, RESET.y + 3), 0, false, &measure);
        assert_eq!(screen.schedule.saved_progress, 0);
        let out = screen.click((CONFIRM.x + 3, CONFIRM.y + 3), 0, false, &measure);
        assert_eq!(out, vec![Out::Close]);
    }

    #[test]
    fn the_wheel_scrolls_the_list_within_its_length() {
        let mut s = Schedule::default();
        for _ in 0..6 {
            s.entries.push(new_stop(ScheduleInstruction::Destination { text: "A".into() }));
        }
        let mut screen = ScheduleScreen::new(s, Vec::new());
        screen.scrolled((100, 100), -1.0, false, &measure);
        assert_eq!(screen.scroll.target, 12.0);
        screen.scrolled((100, 100), 5.0, false, &measure);
        assert_eq!(screen.scroll.target, 0.0);
        let mut empty = ScheduleScreen::new(Schedule::default(), Vec::new());
        empty.scrolled((100, 100), -1.0, false, &measure);
        assert_eq!(empty.scroll.target, 0.0);
    }

    #[test]
    fn a_schedule_travels_as_snbt_and_is_cut_to_limits() {
        let mut s = two_stops();
        s.entries[0].conditions[0].push(WaitCondition::ItemThreshold(Threshold { filter: Some("minecraft:coal".into()), ..Threshold::default() }));
        s.entries.push(new_stop(ScheduleInstruction::Rename { text: "say \"hi\"".into() }));
        s.cyclic = false;
        s.saved_progress = 1;
        let text = encode_schedule(&s);
        assert_eq!(decode_schedule(&text), Some(s.clone()));
        let (back, items) = decode_open(&encode_open(&s, &["a:b".into(), "c:d".into()])).unwrap();
        assert_eq!(back, s);
        assert_eq!(items, vec!["a:b", "c:d"]);
        assert_eq!(decode_schedule("nonsense"), None);
        let mut big = Schedule::default();
        for _ in 0..(MAX_ENTRIES + 5) {
            big.entries.push(new_stop(ScheduleInstruction::PackageDelivery));
        }
        assert_eq!(decode_schedule(&encode_schedule(&big)).unwrap().entries.len(), MAX_ENTRIES);
    }

    #[test]
    fn escape_leaves_the_editor_first() {
        let mut screen = ScheduleScreen::new(Schedule::default(), Vec::new());
        screen.click((25 + 20, 25 + 5), 0, false, &measure);
        assert!(!screen.escape());
        assert!(screen.editor.is_none());
        assert!(screen.escape());
    }

    #[test]
    fn items_are_listed_once_without_schedules() {
        let stacks = vec![("a:b".to_owned(), 3), ("create:schedule".to_owned(), 1), ("a:b".to_owned(), 5)];
        assert_eq!(item_ids(&stacks), vec!["a:b"]);
    }
}
