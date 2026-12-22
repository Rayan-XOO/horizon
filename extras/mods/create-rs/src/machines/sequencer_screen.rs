//! The Sequenced Gearshift's screen (`SequencedGearshiftScreen`, `ConfigureSequencedGearshiftPacket`): an empty-hand click on the
//! block opens a window of up to five instruction rows (type, value, speed), edited with the wheel over each input and sent back
//! when the screen closes. The rows, the wheel's steps and the messages are `create_kinetics::rules::sequencer_screen`; this is the
//! client's window and the server's open and apply. `sequenced_gearshift.rs` holds the block (`program_at`, `configure`).
//!
//! Known differences from Create, for the README: see the rules' header. Also: the block's item isn't drawn beside the window as
//! a 3D model but as its flat item picture at the same place and size; Create's computer screen (`ComputerScreen`) isn't ported.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use create_kinetics::rules::gui_textures::{self as tex};
use create_kinetics::rules::gui_textures_screens as art;
use create_kinetics::rules::sequenced_gearshift::{Instruction, Modifier, Op};
use create_kinetics::rules::sequencer_screen::{self as rules, Input, Message, EDIT_CHANNEL, OPEN_CHANNEL};
use crate::compat::{
    ClientTickPostEvent, Flow, Hooks, Host, LevelTickPostEvent, NetFromClientEvent, NetFromServerEvent, ScreenClosingEvent,
    ScreenMouseButtonPressedPreEvent, ScreenMouseScrolledPreEvent, ScreenRenderPostEvent, Text,
};

use super::gui_draw::{blit, blit_all};
use super::sequenced_gearshift as block;

/// The mod's own screens belong to mod `create`.
const MOD: &str = "create";

struct Screen;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Screen)
}

// --- the server ----------------------------------------------------------------------------------------------------

/// Where each player's open screen is: the dimension and the block.
static VIEWERS: Mutex<BTreeMap<u128, (&'static str, [i32; 3])>> = Mutex::new(BTreeMap::new());
static INBOX: Mutex<BTreeMap<u128, Vec<Message>>> = Mutex::new(BTreeMap::new());

fn lock<T>(m: &'static Mutex<T>) -> std::sync::MutexGuard<'static, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Opens the screen of the Sequenced Gearshift at `pos` on the player's client.
pub(super) fn open(host: &mut dyn Host, uuid: u128, pos: [i32; 3]) -> bool {
    let Some(program) = block::program_at(&*host, pos) else {
        return false;
    };
    let message = Message { pos, program };
    if host.net_send_to_player(uuid, OPEN_CHANNEL, message.encode().as_bytes()).is_err() {
        return false;
    }
    lock(&VIEWERS).insert(uuid, (host.dimension(), pos));
    true
}

// --- the client ----------------------------------------------------------------------------------------------------

struct Open {
    pos: [i32; 3],
    program: Vec<Instruction>,
    size: [i32; 2],
    close: bool,
}

static CLIENT: Mutex<Option<Open>> = Mutex::new(None);
static OUTBOX: Mutex<Vec<Message>> = Mutex::new(Vec::new());

fn client() -> std::sync::MutexGuard<'static, Option<Open>> {
    CLIENT.lock().unwrap_or_else(PoisonError::into_inner)
}

fn shown(host: &dyn Host) -> bool {
    host.mod_screen() == Some(MOD)
}

impl Open {
    fn corner(&self) -> (i32, i32) {
        rules::corner(self.size)
    }
}

impl Hooks for Screen {
    fn net_from_server(&self, host: &mut dyn Host, event: &mut NetFromServerEvent<'_>) {
        if event.channel != OPEN_CHANNEL {
            return;
        }
        let Some(message) = std::str::from_utf8(event.data).ok().and_then(Message::decode) else { return };
        if host.mod_screen_open(MOD) {
            *client() = Some(Open { pos: message.pos, program: rules::screen_program(&message.program), size: [0, 0], close: false });
        }
    }

    /// What a screen says when it closes (`removed()`), kept for the tick (a message arrives with no player swapped in).
    fn net_from_client(&self, _: &mut dyn Host, event: &mut NetFromClientEvent<'_>) {
        if event.channel != EDIT_CHANNEL {
            return;
        }
        let Some(message) = std::str::from_utf8(event.data).ok().and_then(Message::decode) else { return };
        lock(&INBOX).insert(event.player, vec![message]);
    }

    fn level_tick_post(&self, host: &mut dyn Host, _: &mut LevelTickPostEvent<'_>) {
        if host.window() || lock(&INBOX).is_empty() {
            return;
        }
        let waiting = std::mem::take(&mut *lock(&INBOX));
        for (uuid, messages) in waiting {
            let Some((dimension, pos)) = lock(&VIEWERS).remove(&uuid) else { continue };
            if dimension != host.dimension() {
                // Another level's tick will not see it either: put it back for that one.
                lock(&VIEWERS).insert(uuid, (dimension, pos));
                lock(&INBOX).insert(uuid, messages);
                continue;
            }
            // Only the block the screen was opened on is edited.
            for message in messages.into_iter().filter(|m| m.pos == pos) {
                block::configure(host, pos, &message.program);
            }
        }
    }

    fn client_tick_post(&self, host: &mut dyn Host, _: &mut ClientTickPostEvent) {
        if !host.window() {
            return;
        }
        let messages = std::mem::take(&mut *lock(&OUTBOX));
        for message in messages {
            let _ = host.net_send_to_server(EDIT_CHANNEL, message.encode().as_bytes());
        }
        let mut c = client();
        let Some(open) = c.as_mut() else { return };
        if !shown(&*host) {
            // Another screen took its place: the edits still go.
            let open = c.take().expect("just seen");
            lock(&OUTBOX).push(Message { pos: open.pos, program: open.program });
            return;
        }
        if open.close {
            drop(c);
            host.mod_screen_close(MOD);
        }
    }

    /// `removed()` -> `sendPacket()`.
    fn screen_closing(&self, _: &dyn Host, event: &mut ScreenClosingEvent<'_>) {
        if event.screen.id != "mod" {
            return;
        }
        if let Some(open) = client().take() {
            lock(&OUTBOX).push(Message { pos: open.pos, program: open.program });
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
        if open.size[0] != 0 && event.button == 0 {
            let (left, top) = open.corner();
            if rules::confirm_button().contains(left, top, event.screen.mouse) {
                open.close = true;
            }
        }
        Flow::Cancel
    }

    /// `ScrollInput.mouseScrolled` over one of a row's inputs.
    fn screen_mouse_scrolled_pre(&self, host: &dyn Host, event: &mut ScreenMouseScrolledPreEvent<'_>) -> Flow {
        if event.screen.id != "mod" || !shown(host) {
            return Flow::Continue;
        }
        let mut c = client();
        let Some(open) = c.as_mut() else { return Flow::Continue };
        let (left, top) = open.corner();
        let forward = event.scroll[1] > 0.0;
        let shift = host.has_shift_down();
        for row in 0..open.program.len() {
            let instruction = open.program[row];
            let on = |input| rules::input_rect(row, input).contains(left, top, event.screen.mouse);
            if on(Input::Type) {
                let op = rules::scroll_type(instruction.op, forward);
                if op != instruction.op {
                    rules::set_type(&mut open.program, row, op);
                }
            } else if on(Input::Value) && instruction.op.has_value() {
                open.program[row].value = rules::scroll_value(instruction.op, instruction.value, forward, shift);
            } else if on(Input::Speed) && instruction.op.has_speed() {
                open.program[row].modifier = rules::scroll_speed(instruction.modifier, forward);
            } else {
                continue;
            }
            break;
        }
        Flow::Cancel
    }
}

// --- drawing -----------------------------------------------------------------------------------------------------

const DIM: u32 = 0x60_101010;
const PANEL: u32 = 0xFF_D8CCB4;
const FRAME: u32 = 0xFF_8C7A5E;
const ROW: u32 = 0xFF_5A4A38;
const ROW_END: u32 = 0xFF_3A2F26;
const INPUT: u32 = 0x60_000000;
const BUTTON: u32 = 0xFF_B3A488;
const BUTTON_HOVER: u32 = 0xFF_E6DABF;

fn rect(host: &dyn Host, event: &mut ScreenRenderPostEvent<'_>, x: i32, y: i32, w: i32, h: i32, argb: u32) {
    host.fill(event.batch, [x as f32, y as f32, w as f32, h as f32], argb);
}

/// `label(x, y, text)`: white-ish text with a shadow.
fn label(host: &dyn Host, event: &mut ScreenRenderPostEvent<'_>, corner: (i32, i32), x: i32, row: usize, text: &str) {
    host.text(event.batch, text, [(corner.0 + x) as f32, (corner.1 + rules::label_y(row)) as f32], 0xFF_FFEE, true);
}

fn draw(host: &dyn Host, event: &mut ScreenRenderPostEvent<'_>, open: &mut Open) {
    let [w, h] = open.size;
    rect(host, event, 0, 0, w, h, DIM);
    let (left, top) = open.corner();
    let corner = (left, top);
    let mouse = event.screen.mouse;
    let bg = art::SEQUENCER;
    let textured = blit(host, event.batch, &bg.render(left, top));
    if !textured {
        rect(host, event, left - 2, top - 2, bg.w + 4, bg.h + 4, FRAME);
        rect(host, event, left, top, bg.w, bg.h, PANEL);
    }
    // The empty rows, then each instruction over its row.
    for row in 0..create_kinetics::rules::sequenced_gearshift::MAX_INSTRUCTIONS {
        let y = top + rules::row_y(row);
        let instruction = open.program.get(row);
        if textured {
            blit(host, event.batch, &art::SEQUENCER_EMPTY.render(left, y));
            if let Some(instruction) = instruction {
                blit(host, event.batch, &rules::row_background(instruction.op).render(left, y));
            }
        } else {
            let colour = match instruction {
                Some(i) if i.op != Op::End => ROW,
                _ => ROW_END,
            };
            rect(host, event, left + 4, y, 162, 21, colour);
        }
    }
    let title = rules::TITLE;
    host.text(event.batch, title, [(left + (bg.w - 8) / 2) as f32 - host.text_width(title) / 2.0, (top + 4) as f32], 0x59_2424, false);

    let mut tip: Option<Vec<String>> = None;
    for (row, instruction) in open.program.iter().enumerate() {
        label(host, event, corner, rules::TYPE_LABEL_X, row, rules::type_label(instruction.op));
        if !textured {
            for input in [Input::Type, Input::Value, Input::Speed] {
                let usable = match input {
                    Input::Type => true,
                    Input::Value => instruction.op.has_value(),
                    Input::Speed => instruction.op.has_speed(),
                };
                if usable {
                    let r = rules::input_rect(row, input);
                    rect(host, event, left + r.x, top + r.y, r.w, r.h, INPUT);
                }
            }
        }
        if instruction.op.has_value() {
            let text = instruction.format_value();
            label(host, event, corner, rules::value_x(host.text_width(&text)), row, &text);
        }
        if instruction.op.has_speed() {
            label(host, event, corner, rules::SPEED_LABEL_X, row, instruction.modifier.arrows());
        }
        let on = |input| rules::input_rect(row, input).contains(left, top, mouse);
        if on(Input::Type) {
            let mut lines = vec!["Instruction Type".to_owned()];
            lines.extend(Op::ALL.iter().map(|op| format!("{}{}", if *op == instruction.op { "> " } else { "  " }, op.label())));
            tip = Some(lines);
        } else if on(Input::Value) && instruction.op.has_value() {
            let name = match instruction.op {
                Op::TurnAngle => "Angle",
                Op::TurnDistance => "Distance",
                _ => "Duration",
            };
            tip = Some(vec![name.to_owned(), "Scroll to modify".to_owned(), "Hold [Shift] to scroll faster".to_owned()]);
        } else if on(Input::Speed) && instruction.op.has_speed() {
            let mut lines = vec!["Speed".to_owned()];
            lines.extend(Modifier::ALL.iter().map(|m| format!("{}{}", if *m == instruction.modifier { "> " } else { "  " }, m.label())));
            tip = Some(lines);
        }
    }

    // The confirm button.
    let at = rules::confirm_button();
    let hovered = at.contains(left, top, mouse);
    if textured {
        let background = tex::button_background(true, hovered, false, false);
        blit_all(host, event.batch, &tex::icon_button(left + at.x, top + at.y, false, background, tex::I_CONFIRM));
    } else {
        rect(host, event, left + at.x - 1, top + at.y - 1, at.w + 2, at.h + 2, FRAME);
        rect(host, event, left + at.x, top + at.y, at.w, at.h, if hovered { BUTTON_HOVER } else { BUTTON });
        host.text(event.batch, "OK", [(left + at.x + 3) as f32, (top + at.y + 5) as f32], 0x30_2820, false);
    }
    // `renderAdditional`: the block beside the window.
    host.item(event.batch, block::ID, [(left + bg.w + 6) as f32, (top + bg.h - 56) as f32], 80.0);
    if let Some(lines) = tip {
        let lines: Vec<Text> = lines.into_iter().map(Text::literal).collect();
        host.gui_tooltip(event.batch, &lines, mouse);
    }
}
