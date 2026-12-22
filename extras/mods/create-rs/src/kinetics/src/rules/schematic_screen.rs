//! `SchematicTableScreen` and `SchematicannonScreen` as rules: what the server tells the screens (a view of the table or the
//! cannon), what they say back (an action), the windows' layout on `schematics.png` / `schematics_2.png`, and the file picker
//! (`SelectionScrollInput`). Text on the wire, so it is tested here.
//!
//! Differences from Create, for the README:
//! - A mod screen cannot hold item slots, so the screens carry the table's and the cannon's controls only. The slots stay on the
//!   hopper-shaped menu (a plain right click); a sneaking right click opens the screen. The table's upload button takes the Empty
//!   Schematic from the table's first slot and puts the written one in the second, as `/schematic write` does.
//! - There is no upload progress to show (the file is read at once): the bar fills when the written Schematic is in the output.
//! - The placement settings are always shown (Create hides them behind a button), and the on/off indicators (the small lamps) are
//!   not drawn: an option that is on shows as a green button.

use super::schematic_cannon::REPLACE_MODES;

const FS: char = '\u{1c}';
const GS: char = '\u{1d}';

// --- the table --------------------------------------------------------------------------------------------------------------

/// `SchematicTableScreen`: the window is 214 x 85, shifted by `(-11, 8)` in the screen of 214 x 197.
pub const TABLE_SIZE: (i32, i32) = (214, 85);
pub const TABLE_WINDOW_HEIGHT: i32 = 85 + 4 + 108;

/// The table's window corner for a GUI of this size (`leftPos`, `topPos`).
pub fn table_corner(width: i32, height: i32) -> (i32, i32) {
    ((width - TABLE_SIZE.0) / 2 - 11, (height - TABLE_WINDOW_HEIGHT) / 2 + 8)
}

/// Positions in the table's window, from its corner (`y + 2` already added).
pub mod table_at {
    pub const SELECTION: (i32, i32, i32, i32) = (45, 23, 139, 18);
    pub const LABEL: (i32, i32) = (51, 28);
    pub const CONFIRM: (i32, i32) = (44, 58);
    pub const FOLDER: (i32, i32) = (20, 23);
    pub const REFRESH: (i32, i32) = (206, 23);
    pub const PROGRESS: (i32, i32) = (70, 59);
    pub const TITLE_Y: i32 = 4;
    pub const NO_SCHEMATICS: (i32, i32) = (54, 28);
}

/// What the table tells its screen.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct TableView {
    pub files: Vec<String>,
    /// `menu.canWrite()`: something to write on is in the first slot and the second is empty.
    pub can_write: bool,
    /// `menu.getSlot(1).hasItem()`: a written Schematic waits in the output.
    pub finished: bool,
}

/// What the cannon tells its screen (`SchematicannonBlockEntity`'s synced fields).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct CannonView {
    /// `RunState` name: `STOPPED`, `PAUSED`, `RUNNING`.
    pub state: String,
    /// `statusMsg`.
    pub status: String,
    pub placed: i32,
    pub total: i32,
    pub fuel: i32,
    pub shots_per_gunpowder: i32,
    pub creative: bool,
    pub replace_mode: i32,
    pub skip_missing: bool,
    pub replace_block_entities: bool,
    pub missing_item: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum View {
    Table(TableView),
    Cannon(CannonView),
}

/// What a screen says to the server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// The table's upload button, with the file picked.
    Upload(String),
    /// `ConfigureSchematicannonPacket.Option`: play, pause, stop, the four replace modes and the two switches.
    Play,
    Pause,
    Stop,
    Replace(i32),
    SkipMissing(bool),
    ReplaceBlockEntities(bool),
}

pub fn encode_view(pos: [i32; 3], view: &View) -> String {
    let at = format!("{} {} {}", pos[0], pos[1], pos[2]);
    match view {
        View::Table(t) => format!("table{FS}{at}{FS}{}{FS}{}{FS}{}", u8::from(t.can_write), u8::from(t.finished), t.files.join(&GS.to_string())),
        View::Cannon(c) => format!(
            "cannon{FS}{at}{FS}{}{FS}{}{FS}{}{FS}{}{FS}{}{FS}{}{FS}{}{FS}{}{FS}{}{FS}{}{FS}{}",
            c.state,
            c.status,
            c.placed,
            c.total,
            c.fuel,
            c.shots_per_gunpowder,
            u8::from(c.creative),
            c.replace_mode,
            u8::from(c.skip_missing),
            u8::from(c.replace_block_entities),
            c.missing_item.clone().unwrap_or_default(),
        ),
    }
}

fn parse_pos(text: &str) -> Option<[i32; 3]> {
    let mut n = text.split(' ').map(|n| n.parse::<i32>().ok());
    Some([n.next()??, n.next()??, n.next()??])
}

pub fn decode_view(text: &str) -> Option<([i32; 3], View)> {
    let parts: Vec<&str> = text.split(FS).collect();
    let pos = parse_pos(parts.get(1)?)?;
    match *parts.first()? {
        "table" => {
            let files = parts.get(4).copied().unwrap_or("");
            Some((
                pos,
                View::Table(TableView {
                    can_write: *parts.get(2)? == "1",
                    finished: *parts.get(3)? == "1",
                    files: files.split(GS).filter(|f| !f.is_empty()).map(str::to_owned).collect(),
                }),
            ))
        }
        "cannon" if parts.len() >= 12 => {
            let num = |i: usize| parts[i].parse::<i32>().ok();
            Some((
                pos,
                View::Cannon(CannonView {
                    state: parts[2].to_owned(),
                    status: parts[3].to_owned(),
                    placed: num(4)?,
                    total: num(5)?,
                    fuel: num(6)?,
                    shots_per_gunpowder: num(7)?,
                    creative: parts[8] == "1",
                    replace_mode: num(9)?.clamp(0, 3),
                    skip_missing: parts[10] == "1",
                    replace_block_entities: parts[11] == "1",
                    missing_item: parts.get(12).filter(|m| !m.is_empty()).map(|m| (*m).to_owned()),
                }),
            ))
        }
        _ => None,
    }
}

pub fn encode_action(pos: [i32; 3], action: &Action) -> String {
    let word = match action {
        Action::Upload(file) => format!("upload:{file}"),
        Action::Play => "play".to_owned(),
        Action::Pause => "pause".to_owned(),
        Action::Stop => "stop".to_owned(),
        Action::Replace(mode) => format!("replace:{mode}"),
        Action::SkipMissing(on) => format!("skip:{}", u8::from(*on)),
        Action::ReplaceBlockEntities(on) => format!("blockentities:{}", u8::from(*on)),
    };
    format!("{} {} {}{FS}{word}", pos[0], pos[1], pos[2])
}

pub fn decode_action(text: &str) -> Option<([i32; 3], Action)> {
    let (pos, word) = text.split_once(FS)?;
    let pos = parse_pos(pos)?;
    let flag = |v: &str| v == "1";
    let action = match word.split_once(':') {
        Some(("upload", file)) if !file.is_empty() && !file.chars().any(char::is_control) => Action::Upload(file.to_owned()),
        Some(("replace", n)) => Action::Replace(n.parse::<i32>().ok()?.clamp(0, 3)),
        Some(("skip", v)) => Action::SkipMissing(flag(v)),
        Some(("blockentities", v)) => Action::ReplaceBlockEntities(flag(v)),
        None if word == "play" => Action::Play,
        None if word == "pause" => Action::Pause,
        None if word == "stop" => Action::Stop,
        _ => return None,
    };
    Some((pos, action))
}

/// `SelectionScrollInput`: the file under the picker. A turn of the wheel or a click moves it, not past either end.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Picker {
    pub index: usize,
}

impl Picker {
    pub fn step(&mut self, by: i32, len: usize) {
        if len == 0 {
            self.index = 0;
            return;
        }
        self.index = (self.index as i32 + by).clamp(0, len as i32 - 1) as usize;
    }

    /// After a refresh the file picked stays picked when it is still there.
    pub fn keep(&mut self, was: Option<&str>, files: &[String]) {
        self.index = was.and_then(|w| files.iter().position(|f| f == w)).unwrap_or(0).min(files.len().saturating_sub(1));
    }

    pub fn file<'a>(&self, files: &'a [String]) -> Option<&'a str> {
        files.get(self.index).map(String::as_str)
    }
}

// --- the cannon -------------------------------------------------------------------------------------------------------------

pub const CANNON_TOP: (i32, i32) = (213, 42);
pub const CANNON_BOTTOM: (i32, i32) = (213, 99);
/// The window of 213 x (42 + 99 + 2 + 108) shifted by `(-11, 0)`.
pub fn cannon_corner(width: i32, height: i32) -> (i32, i32) {
    ((width - CANNON_TOP.0) / 2 - 11, (height - (CANNON_TOP.1 + CANNON_BOTTOM.1 + 2 + 108)) / 2)
}

/// Positions in the cannon's window, from its corner.
pub mod cannon_at {
    pub const PLAY: (i32, i32) = (75, 85);
    pub const PAUSE: (i32, i32) = (93, 85);
    pub const STOP: (i32, i32) = (111, 85);
    pub const CONFIRM: (i32, i32) = (180, 111);
    pub const REPLACE: (i32, i32) = (33, 111);
    /// The four replace buttons are 18 apart.
    pub const REPLACE_STEP: i32 = 18;
    pub const SKIP_MISSING: (i32, i32) = (111, 111);
    pub const SKIP_BLOCK_ENTITIES: (i32, i32) = (135, 111);
    pub const FUEL: (i32, i32) = (36, 19);
    pub const PROGRESS: (i32, i32) = (44, 64);
    pub const STATUS_CENTRE: (i32, i32) = (103, 53);
    pub const MISSING_ITEM: (i32, i32) = (128, 49);
    pub const TITLE_Y: i32 = 2;
}

/// The buttons' look for a run state: (play, pause, stop) active.
pub fn run_buttons(state: &str) -> (bool, bool, bool) {
    match state {
        "PAUSED" => (true, false, true),
        "RUNNING" => (false, true, true),
        _ => (true, false, false),
    }
}

/// Pixels of a bar `full` wide at `share` (0 to 1) as `(int) (width * share)`.
pub fn bar_width(full: i32, share: f32) -> i32 {
    (full as f32 * share.clamp(0.0, 1.0)) as i32
}

/// The fuel bar's share: the shots left over a gunpowder's worth.
pub fn fuel_share(fuel: i32, shots_per_gunpowder: i32) -> f32 {
    if shots_per_gunpowder <= 0 { 0.0 } else { fuel.max(0) as f32 / shots_per_gunpowder as f32 }
}

pub fn progress_share(placed: i32, total: i32) -> f32 {
    if total <= 0 { 0.0 } else { (placed as f32 / total as f32).min(1.0) }
}

/// `Schematicannon` replace button names (`gui.schematicannon.option.*`).
pub fn replace_tooltip(mode: usize) -> &'static str {
    match mode {
        0 => "Don't Replace Solid Blocks",
        1 => "Replace Solid with Solid",
        2 => "Replace Solid with Any",
        _ => "Replace Solid with Empty",
    }
}

/// The action of a replace button; the command's mode name.
pub fn replace_name(mode: i32) -> &'static str {
    REPLACE_MODES[mode.clamp(0, 3) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_view_round_trips() {
        let view = View::Table(TableView { files: vec!["castle.nbt".into(), "a house.nbt".into()], can_write: true, finished: false });
        let (pos, back) = decode_view(&encode_view([1, -2, 3], &view)).unwrap();
        assert_eq!(pos, [1, -2, 3]);
        assert_eq!(back, view);
        let empty = View::Table(TableView::default());
        assert_eq!(decode_view(&encode_view([0, 0, 0], &empty)).unwrap().1, empty);
    }

    #[test]
    fn a_cannon_view_round_trips() {
        let view = View::Cannon(CannonView {
            state: "RUNNING".into(),
            status: "running".into(),
            placed: 12,
            total: 90,
            fuel: 150,
            shots_per_gunpowder: 400,
            creative: false,
            replace_mode: 2,
            skip_missing: true,
            replace_block_entities: false,
            missing_item: Some("minecraft:stone".into()),
        });
        assert_eq!(decode_view(&encode_view([5, 6, 7], &view)).unwrap().1, view);
        let none = View::Cannon(CannonView { state: "STOPPED".into(), ..CannonView::default() });
        assert_eq!(decode_view(&encode_view([0, 0, 0], &none)).unwrap().1, none);
        assert!(decode_view("cannon").is_none());
        assert!(decode_view("nothing\u{1c}1 2 3").is_none());
    }

    #[test]
    fn actions_round_trip_and_bad_ones_are_refused() {
        for action in [
            Action::Upload("castle.nbt".into()),
            Action::Play,
            Action::Pause,
            Action::Stop,
            Action::Replace(3),
            Action::SkipMissing(true),
            Action::ReplaceBlockEntities(false),
        ] {
            let (pos, back) = decode_action(&encode_action([1, 2, 3], &action)).unwrap();
            assert_eq!((pos, back), ([1, 2, 3], action));
        }
        assert!(decode_action("1 2 3\u{1c}explode").is_none());
        assert!(decode_action("1 2\u{1c}play").is_none());
        assert!(decode_action("1 2 3\u{1c}upload:").is_none());
        assert_eq!(decode_action("1 2 3\u{1c}replace:9").unwrap().1, Action::Replace(3));
    }

    #[test]
    fn the_picker_stays_between_the_ends() {
        let files: Vec<String> = ["a.nbt", "b.nbt", "c.nbt"].map(str::to_owned).to_vec();
        let mut p = Picker::default();
        p.step(-1, 3);
        assert_eq!(p.index, 0);
        p.step(1, 3);
        p.step(1, 3);
        p.step(1, 3);
        assert_eq!(p.file(&files), Some("c.nbt"));
        p.keep(Some("b.nbt"), &files);
        assert_eq!(p.index, 1);
        p.keep(Some("gone.nbt"), &files);
        assert_eq!(p.index, 0);
        p.step(1, 0);
        assert_eq!(p.file(&[]), None);
    }

    #[test]
    fn the_buttons_follow_the_run_state() {
        assert_eq!(run_buttons("STOPPED"), (true, false, false));
        assert_eq!(run_buttons("RUNNING"), (false, true, true));
        assert_eq!(run_buttons("PAUSED"), (true, false, true));
    }

    #[test]
    fn bars_are_cut_to_whole_pixels() {
        assert_eq!(bar_width(114, 0.5), 57);
        assert_eq!(bar_width(114, 2.0), 114);
        assert_eq!(bar_width(47, fuel_share(100, 400)), 11);
        assert_eq!(fuel_share(5, 0), 0.0);
        assert_eq!(progress_share(3, 0), 0.0);
        assert_eq!(progress_share(5, 4), 1.0);
    }

    #[test]
    fn windows_are_centred_with_their_offsets() {
        assert_eq!(table_corner(640, 360), ((640 - 214) / 2 - 11, (360 - 197) / 2 + 8));
        assert_eq!(cannon_corner(640, 360), ((640 - 213) / 2 - 11, (360 - 251) / 2));
    }

    #[test]
    fn the_replace_buttons_name_the_commands_modes() {
        assert_eq!(replace_name(0), "dont_replace");
        assert_eq!(replace_name(3), "replace_empty");
        assert_eq!(replace_tooltip(2), "Replace Solid with Any");
    }
}
