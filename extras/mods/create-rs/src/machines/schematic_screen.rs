//! The Schematic Table's and the Schematicannon's screens (`SchematicTableScreen`, `SchematicannonScreen`,
//! `ConfigureSchematicannonPacket`, `ClientSchematicLoader`): a sneaking right click with an empty hand opens the screen on
//! `create:schematic_open`; the server keeps the open screen's view up to date (`create:schematic_view`), the screen says its
//! buttons on `create:schematic_edit` and the answer to an upload comes back on `create:schematic_msg`. The layout, the wire and
//! the picker are `rules::schematic_screen`. A plain right click still opens the hopper-shaped menu (the item slots): see the rules'
//! header for what the screens leave out.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use create_kinetics::rules::gui_textures as tex;
use create_kinetics::rules::gui_textures_logistics as gui;
use create_kinetics::rules::schematic_cannon::status_text;
use create_kinetics::rules::schematic_screen::{
    self as rules, cannon_at, run_buttons, table_at, Action, CannonView, Picker, TableView, View,
};
use crate::compat::{
    Flow, Hooks, Host, LevelTickPostEvent, NetFromClientEvent, NetFromServerEvent, PlayerTickEvent, RightClickBlockEvent, Text,
};

use super::schematic_cannon as cannon;
use super::schematic_table as table;
use super::screen_kit::{self as kit, Ctx, ModScreen};
use crate::util;

const OPEN: &str = "create:schematic_open";
const VIEW: &str = "create:schematic_view";
const MESSAGE: &str = "create:schematic_msg";
const EDIT: &str = "create:schematic_edit";
const TABLE: &str = "create:schematic_table";
const CANNON: &str = "create:schematicannon";
/// How often (in ticks) an open screen's view is looked at again.
const VIEW_EVERY: i64 = 5;
/// `canInteractWithBlock`-like reach for the buttons.
const REACH: f64 = 12.0;

struct Screens;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Screens)
}

struct Viewer {
    dimension: &'static str,
    pos: [i32; 3],
    sent: String,
}

static VIEWERS: Mutex<Option<HashMap<u128, Viewer>>> = Mutex::new(None);
static INBOX: Mutex<Option<HashMap<u128, Vec<([i32; 3], Action)>>>> = Mutex::new(None);

fn view_of(host: &mut dyn Host, pos: [i32; 3]) -> Option<View> {
    let block = host.block(pos);
    match &*block {
        TABLE => table::screen_view(&*host, pos).map(View::Table),
        CANNON => cannon::screen_view(host, pos).map(View::Cannon),
        _ => None,
    }
}

impl Hooks for Screens {
    /// The server: a sneaking click with an empty hand opens the screen.
    fn right_click_block(&self, host: &mut dyn Host, event: &mut RightClickBlockEvent) -> Flow {
        let block = host.block(event.pos);
        if block != TABLE && block != CANNON {
            return Flow::Continue;
        }
        let Some(player) = host.acting_player() else { return Flow::Continue };
        if !player.sneaking || player.game_mode == util::SPECTATOR || host.held_stack(player.uuid).is_some() {
            return Flow::Continue;
        }
        if !util::first_click(&*host, player.uuid, event.pos) {
            return Flow::Cancel;
        }
        let Some(view) = view_of(host, event.pos) else { return Flow::Continue };
        let text = rules::encode_view(event.pos, &view);
        if host.net_send_to_player(player.uuid, OPEN, text.as_bytes()).is_err() {
            return Flow::Continue;
        }
        VIEWERS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_or_insert_with(HashMap::new)
            .insert(player.uuid, Viewer { dimension: host.dimension(), pos: event.pos, sent: text });
        Flow::Cancel
    }

    fn net_from_client(&self, _: &mut dyn Host, event: &mut NetFromClientEvent<'_>) {
        if event.channel != EDIT {
            return;
        }
        let Some(message) = std::str::from_utf8(event.data).ok().and_then(rules::decode_action) else { return };
        let mut inbox = INBOX.lock().unwrap_or_else(PoisonError::into_inner);
        let queue = inbox.get_or_insert_with(HashMap::new).entry(event.player).or_default();
        if queue.len() < 16 {
            queue.push(message);
        }
    }

    fn player_tick(&self, host: &mut dyn Host, _: &mut PlayerTickEvent) {
        let Some(player) = host.acting_player() else { return };
        let messages = {
            let mut inbox = INBOX.lock().unwrap_or_else(PoisonError::into_inner);
            match inbox.as_mut() {
                Some(map) => map.remove(&player.uuid).unwrap_or_default(),
                None => return,
            }
        };
        for (pos, action) in messages {
            let watching = VIEWERS
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .as_ref()
                .and_then(|m| m.get(&player.uuid))
                .is_some_and(|v| v.pos == pos && v.dimension == host.dimension());
            let d: f64 = (0..3).map(|i| (player.position[i] - f64::from(pos[i]) - 0.5).powi(2)).sum::<f64>().sqrt();
            if !watching || d > REACH + 8.0 {
                continue;
            }
            match &action {
                Action::Upload(file) => {
                    let reply = table::screen_upload(host, player.uuid, pos, file);
                    if !reply.is_empty() {
                        let _ = host.net_send_to_player(player.uuid, MESSAGE, reply.as_bytes());
                        host.tell(player.uuid, Text::literal(reply));
                    }
                }
                other => cannon::screen_act(host, pos, other),
            }
        }
    }

    /// The server: an open screen is sent the view again when it changed.
    fn level_tick_post(&self, host: &mut dyn Host, _: &mut LevelTickPostEvent<'_>) {
        if host.window() || util::game_time(&*host) % VIEW_EVERY != 0 {
            return;
        }
        let dimension = host.dimension();
        let watching: Vec<(u128, [i32; 3])> = VIEWERS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .map(|m| m.iter().filter(|(_, v)| v.dimension == dimension).map(|(u, v)| (*u, v.pos)).collect())
            .unwrap_or_default();
        for (uuid, pos) in watching {
            let Some(view) = view_of(host, pos) else {
                VIEWERS.lock().unwrap_or_else(PoisonError::into_inner).as_mut().map(|m| m.remove(&uuid));
                continue;
            };
            let text = rules::encode_view(pos, &view);
            let changed = VIEWERS
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .as_ref()
                .and_then(|m| m.get(&uuid))
                .is_some_and(|v| v.sent != text);
            if !changed {
                continue;
            }
            if host.net_send_to_player(uuid, VIEW, text.as_bytes()).is_err() {
                VIEWERS.lock().unwrap_or_else(PoisonError::into_inner).as_mut().map(|m| m.remove(&uuid));
                continue;
            }
            if let Some(v) = VIEWERS.lock().unwrap_or_else(PoisonError::into_inner).as_mut().and_then(|m| m.get_mut(&uuid)) {
                v.sent = text;
            }
        }
    }

    /// The client: open the screen.
    fn net_from_server(&self, host: &mut dyn Host, event: &mut NetFromServerEvent<'_>) {
        if event.channel != OPEN || !host.window() {
            return;
        }
        let Some((pos, view)) = std::str::from_utf8(event.data).ok().and_then(rules::decode_view) else { return };
        kit::open(host, Box::new(SchematicScreen::new(pos, view)));
    }
}

// --- the client's screen ------------------------------------------------------------------------------------------------

struct SchematicScreen {
    pos: [i32; 3],
    view: View,
    picker: Picker,
    /// The last upload's answer, and the bar's chase (`chasingProgress`).
    message: Option<String>,
    progress: f32,
    close: bool,
}

impl SchematicScreen {
    fn new(pos: [i32; 3], view: View) -> SchematicScreen {
        SchematicScreen { pos, view, picker: Picker::default(), message: None, progress: 0.0, close: false }
    }

    fn act(&self, action: Action) {
        kit::send(EDIT, rules::encode_action(self.pos, &action));
    }

    fn files(&self) -> &[String] {
        match &self.view {
            View::Table(t) => &t.files,
            View::Cannon(_) => &[],
        }
    }

    fn render_table(&mut self, c: &mut Ctx<'_>, t: &TableView) {
        let (x, y) = rules::table_corner(c.size[0], c.size[1]);
        if !c.gui(&gui::SCHEMATIC_TABLE, x, y) {
            c.fill(x, y, rules::TABLE_SIZE.0, rules::TABLE_SIZE.1, 0xFF_D8CCB4);
        }
        let title = if t.finished { "Upload Finished!" } else { "Schematic Table" };
        let tw = c.text_width(title) as i32;
        c.text(title, x + (rules::TABLE_SIZE.0 - 8 - tw) / 2, y + table_at::TITLE_Y, 0x505050, false);
        let sel = table_at::SELECTION;
        if let Some(file) = self.picker.file(&t.files) {
            let shown = file.strip_suffix(".nbt").unwrap_or(file);
            c.text(shown, x + table_at::LABEL.0, y + table_at::LABEL.1, if t.finished { 0xCCDDFF } else { 0xFFFFFF }, true);
            if c.inside(x + sel.0, y + sel.1, sel.2, sel.3) {
                c.tooltip(vec!["Available Schematics".to_owned(), format!("{} / {}", self.picker.index + 1, t.files.len())]);
            }
        } else {
            c.text("No Schematics Available", x + table_at::NO_SCHEMATICS.0, y + table_at::NO_SCHEMATICS.1, 0xD3D3D3, true);
        }
        // The bar chases the finished state.
        self.progress += ((if t.finished { 1.0 } else { 0.0 }) - self.progress) * 0.5;
        let w = rules::bar_width(84, self.progress);
        if w > 0 {
            c.blit(&gui::SCHEMATIC_TABLE_PROGRESS.cropped(x + table_at::PROGRESS.0, y + table_at::PROGRESS.1, w, 16));
        }
        let can = t.can_write && !t.files.is_empty();
        c.icon_button(x + table_at::CONFIRM.0, y + table_at::CONFIRM.1, &gui::I_CONFIRM, can, false, "OK");
        let folder = c.icon_button(x + table_at::FOLDER.0, y + table_at::FOLDER.1, &gui::I_OPEN_FOLDER, false, false, "F");
        let refresh = c.icon_button(x + table_at::REFRESH.0, y + table_at::REFRESH.1, &gui::I_REFRESH, true, false, "R");
        let _ = folder;
        if refresh {
            c.tooltip(vec!["Refresh Schematics".to_owned()]);
        } else if c.inside(x + table_at::CONFIRM.0, y + table_at::CONFIRM.1, 18, 18) {
            let tip = if !t.can_write { "Put an Empty Schematic in the table first" } else { "Upload Schematic" };
            c.tooltip(vec![tip.to_owned()]);
        } else if c.inside(x + table_at::FOLDER.0, y + table_at::FOLDER.1, 18, 18) {
            c.tooltip(vec!["Open Schematics Folder (on the computer running the game)".to_owned()]);
        }
        if let Some(m) = &self.message {
            let mw = c.text_width(m) as i32;
            c.text(m, x + (rules::TABLE_SIZE.0 - mw) / 2, y + rules::TABLE_SIZE.1 + 6, 0xFFFFFF, true);
        }
    }

    fn render_cannon(&mut self, c: &mut Ctx<'_>, v: &CannonView) {
        let (x, y) = rules::cannon_corner(c.size[0], c.size[1]);
        let top = rules::CANNON_TOP.1;
        if !c.gui(&gui::SCHEMATICANNON_TOP, x, y) {
            c.fill(x, y, rules::CANNON_TOP.0, top + rules::CANNON_BOTTOM.1, 0xFF_D8CCB4);
        }
        c.gui(&gui::SCHEMATICANNON_BOTTOM, x, y + top);
        c.gui(&gui::SCHEMATIC_TITLE, x, y - 2);
        let title = "Schematicannon";
        let tw = c.text_width(title) as i32;
        c.text(title, x + (rules::CANNON_TOP.0 - 8 - tw) / 2, y + cannon_at::TITLE_Y, 0x505050, false);
        // Progress, fuel.
        let w = rules::bar_width(114, rules::progress_share(v.placed, v.total));
        if w > 0 {
            c.blit(&gui::SCHEMATICANNON_PROGRESS.cropped(x + cannon_at::PROGRESS.0, y + cannon_at::PROGRESS.1, w, 16));
        }
        let fuel = (x + cannon_at::FUEL.0, y + cannon_at::FUEL.1);
        if v.creative {
            c.gui(&gui::SCHEMATICANNON_FUEL_CREATIVE, fuel.0, fuel.1);
        } else {
            let w = rules::bar_width(47, rules::fuel_share(v.fuel, v.shots_per_gunpowder));
            if w > 0 {
                c.blit(&gui::SCHEMATICANNON_FUEL.cropped(fuel.0, fuel.1, w, 16));
            }
        }
        if c.inside(fuel.0, fuel.1, 47, 16) {
            let mut lines = vec!["Gunpowder Level".to_owned()];
            if v.creative {
                lines.push("Unlimited".to_owned());
            } else {
                lines.push(format!("{}% full", (rules::fuel_share(v.fuel, v.shots_per_gunpowder) * 100.0) as i32));
                lines.push(format!("{} shots remaining", v.fuel.max(0)));
            }
            c.tooltip(lines);
        }
        // The status line, with the item the cannon waits for.
        let status = status_text(&v.status);
        let mut width = c.text_width(status) as i32;
        if let Some(item) = &v.missing_item {
            width += 16;
            c.item(item, x + cannon_at::MISSING_ITEM.0, y + cannon_at::MISSING_ITEM.1);
        }
        c.text(status, x + cannon_at::STATUS_CENTRE.0 - width / 2, y + cannon_at::STATUS_CENTRE.1, 0xDDEEFF, true);

        let (play, pause, stop) = run_buttons(&v.state);
        let mut tip: Option<&str> = None;
        let mut button = |c: &mut Ctx<'_>, at: (i32, i32), icon: &tex::Gui, active: bool, green: bool, label: &str, name: &'static str| {
            if c.icon_button(x + at.0, y + at.1, icon, active, green, label) {
                tip = Some(name);
            }
        };
        button(c, cannon_at::PLAY, &gui::I_PLAY, play, v.state == "RUNNING", ">", "Play");
        button(c, cannon_at::PAUSE, &gui::I_PAUSE, pause, v.state == "PAUSED", "||", "Pause");
        button(c, cannon_at::STOP, &gui::I_STOP, stop, false, "#", "Stop");
        button(c, cannon_at::CONFIRM, &gui::I_CONFIRM, true, false, "OK", "Close");
        let icons = [gui::I_DONT_REPLACE, gui::I_REPLACE_SOLID, gui::I_REPLACE_ANY, gui::I_REPLACE_EMPTY];
        let mut replace_tip: Option<usize> = None;
        for (i, icon) in icons.iter().enumerate() {
            let at = (x + cannon_at::REPLACE.0 + i as i32 * cannon_at::REPLACE_STEP, y + cannon_at::REPLACE.1);
            if c.icon_button(at.0, at.1, icon, true, v.replace_mode == i as i32, &(i + 1).to_string()) {
                replace_tip = Some(i);
            }
        }
        if c.icon_button(x + cannon_at::SKIP_MISSING.0, y + cannon_at::SKIP_MISSING.1, &gui::I_SKIP_MISSING, true, v.skip_missing, "S") {
            tip = Some("Skip Missing Blocks");
        }
        if c.icon_button(
            x + cannon_at::SKIP_BLOCK_ENTITIES.0,
            y + cannon_at::SKIP_BLOCK_ENTITIES.1,
            &gui::I_SKIP_BLOCK_ENTITIES,
            true,
            !v.replace_block_entities,
            "B",
        ) {
            tip = Some("Protect Block Entities");
        }
        if let Some(name) = tip {
            c.tooltip(vec![name.to_owned()]);
        } else if let Some(i) = replace_tip {
            c.tooltip(vec![rules::replace_tooltip(i).to_owned()]);
        }
    }

    fn click_table(&mut self, size: [i32; 2], mouse: [f32; 2], button: i32) {
        let View::Table(t) = &self.view else { return };
        let (x, y) = rules::table_corner(size[0], size[1]);
        let (mx, my) = (mouse[0] as i32, mouse[1] as i32);
        let on = |at: (i32, i32)| mx >= x + at.0 && mx < x + at.0 + 18 && my >= y + at.1 && my < y + at.1 + 18;
        let sel = table_at::SELECTION;
        let len = t.files.len();
        if on(table_at::CONFIRM) {
            if t.can_write && let Some(file) = self.picker.file(&t.files) {
                self.message = None;
                let file = file.to_owned();
                self.act(Action::Upload(file));
            }
        } else if on(table_at::REFRESH) {
            // The files come with every view: asking for the next one is all a refresh can do here.
            self.message = Some("Schematics refreshed".to_owned());
        } else if mx >= x + sel.0 && mx < x + sel.0 + sel.2 && my >= y + sel.1 && my < y + sel.1 + sel.3 {
            self.picker.step(if button == 1 { -1 } else { 1 }, len);
        }
    }

    fn click_cannon(&mut self, size: [i32; 2], mouse: [f32; 2]) {
        let View::Cannon(v) = &self.view else { return };
        let (x, y) = rules::cannon_corner(size[0], size[1]);
        let (mx, my) = (mouse[0] as i32, mouse[1] as i32);
        let on = |at: (i32, i32)| mx >= x + at.0 && mx < x + at.0 + 18 && my >= y + at.1 && my < y + at.1 + 18;
        let (play, pause, stop) = run_buttons(&v.state);
        let (mode, skip, keep) = (v.replace_mode, v.skip_missing, !v.replace_block_entities);
        if on(cannon_at::CONFIRM) {
            self.close = true;
        } else if play && on(cannon_at::PLAY) {
            self.act(Action::Play);
        } else if pause && on(cannon_at::PAUSE) {
            self.act(Action::Pause);
        } else if stop && on(cannon_at::STOP) {
            self.act(Action::Stop);
        } else if on(cannon_at::SKIP_MISSING) {
            self.act(Action::SkipMissing(!skip));
        } else if on(cannon_at::SKIP_BLOCK_ENTITIES) {
            // `skipBlockEntities` button: green while block entities are kept; pressing flips what `replaceBlockEntities` is.
            self.act(Action::ReplaceBlockEntities(keep));
        } else {
            for i in 0..4 {
                if on((cannon_at::REPLACE.0 + i * cannon_at::REPLACE_STEP, cannon_at::REPLACE.1)) && mode != i {
                    self.act(Action::Replace(i));
                }
            }
        }
    }
}

impl ModScreen for SchematicScreen {
    fn render(&mut self, c: &mut Ctx<'_>) {
        let [w, h] = c.size;
        c.fill(0, 0, w, h, 0x60_101010);
        match self.view.clone() {
            View::Table(t) => self.render_table(c, &t),
            View::Cannon(v) => self.render_cannon(c, &v),
        }
    }

    fn click(&mut self, _: &dyn Host, size: [i32; 2], mouse: [f32; 2], button: i32, _modifiers: u32) {
        match self.view {
            View::Table(_) => self.click_table(size, mouse, button),
            View::Cannon(_) => {
                if button == 0 {
                    self.click_cannon(size, mouse);
                }
            }
        }
    }

    fn scroll(&mut self, _: &dyn Host, _size: [i32; 2], _mouse: [f32; 2], dy: f64, _modifiers: u32) {
        let len = self.files().len();
        if matches!(self.view, View::Table(_)) {
            self.picker.step(if dy < 0.0 { 1 } else { -1 }, len);
        }
    }

    fn net(&mut self, channel: &str, text: &str) {
        match channel {
            VIEW => {
                if let Some((pos, view)) = rules::decode_view(text)
                    && pos == self.pos
                {
                    if let (View::Table(old), View::Table(new)) = (&self.view, &view) {
                        let was = self.picker.file(&old.files).map(str::to_owned);
                        let mut picker = self.picker.clone();
                        picker.keep(was.as_deref(), &new.files);
                        self.picker = picker;
                    }
                    self.view = view;
                }
            }
            MESSAGE => self.message = Some(text.to_owned()),
            _ => {}
        }
    }

    fn wants_close(&self) -> bool {
        self.close
    }
}
