//! The Sequenced Gearshift's screen (`SequencedGearshiftScreen`, `ConfigureSequencedGearshiftPacket`): where its rows and
//! their three inputs sit, how a wheel turn changes an instruction (`ScrollInput`, `SelectionScrollInput`,
//! `instructionUpdated`), and the text the two halves speak over `create:sequencer_open` and `create:sequencer_edit`.
//!
//! Known differences from Create, for the README:
//! - The inputs take the wheel only (Create's `ScrollInput` also shows a tooltip with the options and plays a click); the
//!   tooltip here lists the options for the type and the speed.
//! - The program is sent when the screen closes (`removed()`), and again nowhere else, as in Create.

use super::sequenced_gearshift::{Instruction, Modifier, Op, MAX_INSTRUCTIONS};
use super::gui_textures::Gui;
use super::gui_textures_screens as art;
use super::trains::station_screen::Rect;

/// The server tells the client to open the screen; the client sends the program back when it closes.
pub const OPEN_CHANNEL: &str = "create:sequencer_open";
pub const EDIT_CHANNEL: &str = "create:sequencer_edit";

pub const TITLE: &str = "Sequenced Gearshift";
/// `setWindowOffset(-20, 0)` and the size of `SEQUENCER`.
pub const OFFSET: (i32, i32) = (-20, 0);
pub const ROW_HEIGHT: i32 = 22;

/// The window's corner (`AbstractSimiScreen.guiLeft`, `guiTop`).
pub fn corner(screen: [i32; 2]) -> (i32, i32) {
    ((screen[0] - art::SEQUENCER.w) / 2 + OFFSET.0, (screen[1] - art::SEQUENCER.h) / 2 + OFFSET.1)
}

/// The three inputs of a row (`initInputsOfRow`), from the window's corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Type,
    Value,
    Speed,
}

pub fn input_rect(row: usize, input: Input) -> Rect {
    let y = 20 + ROW_HEIGHT * row as i32;
    match input {
        Input::Type => Rect::new(30, y, 50, 18),
        Input::Value => Rect::new(30 + 58, y, 28, 18),
        Input::Speed => Rect::new(30 + 88, y, 28, 18),
    }
}

/// The confirm button (`I_CONFIRM`).
pub fn confirm_button() -> Rect {
    Rect::new(art::SEQUENCER.w - 33, art::SEQUENCER.h - 24, 18, 18)
}

/// The row's background (`SEQUENCER_EMPTY` drawn first for every row, then the instruction's own).
pub fn row_background(op: Op) -> Gui {
    match op {
        Op::TurnAngle | Op::TurnDistance => art::SEQUENCER_INSTRUCTION,
        Op::Delay => art::SEQUENCER_DELAY,
        Op::Await => art::SEQUENCER_AWAIT,
        Op::End => art::SEQUENCER_END,
    }
}

/// The y of a row's background from the window's corner (`16 + 22 * row`).
pub fn row_y(row: usize) -> i32 {
    16 + ROW_HEIGHT * row as i32
}

/// `label(x, y, ..)`: text drawn at the window's corner plus `(x, 26 + y)`, where `y` is the row's offset less one.
pub fn label_y(row: usize) -> i32 {
    26 + ROW_HEIGHT * row as i32 - 1
}

/// The type's label (`gui.sequenced_gearshift.instruction.*`), x 36.
pub fn type_label(op: Op) -> &'static str {
    match op {
        Op::TurnAngle => "Turn",
        Op::TurnDistance => "Piston",
        Op::Delay => "Delay",
        Op::Await => "Await",
        Op::End => "End",
    }
}

/// The x of the value's text: `90 + (12 - width / 2)`.
pub fn value_x(text_width: f32) -> i32 {
    90 + (12.0 - (text_width / 2.0).floor()) as i32
}

pub const TYPE_LABEL_X: i32 = 36;
pub const SPEED_LABEL_X: i32 = 127;

/// What a program looks like on the screen: at most five rows, the first `End` the last.
pub fn screen_program(program: &[Instruction]) -> Vec<Instruction> {
    let mut out = Vec::new();
    for instruction in program.iter().take(MAX_INSTRUCTIONS) {
        out.push(*instruction);
        if instruction.op == Op::End {
            return out;
        }
    }
    if out.len() < MAX_INSTRUCTIONS {
        out.push(Instruction::new(Op::End));
    }
    out
}

/// `instructionUpdated`: row `index` gets type `op` with its default value; an `End` cuts the rows below, any other type
/// makes the next row an `End` when it was the last one.
pub fn set_type(program: &mut Vec<Instruction>, index: usize, op: Op) {
    let Some(row) = program.get_mut(index) else { return };
    row.op = op;
    row.value = op.default_value();
    if op == Op::End {
        program.truncate(index + 1);
    } else if index + 1 < MAX_INSTRUCTIONS && index + 1 == program.len() {
        program.push(Instruction::new(Op::End));
    }
}

/// The type `ScrollInput` moves to from `op`: one step through the enum's order, clamped (`SelectionScrollInput`).
pub fn scroll_type(op: Op, forward: bool) -> Op {
    let index = Op::ALL.iter().position(|o| *o == op).unwrap_or(0);
    let next = if forward { (index + 1).min(Op::ALL.len() - 1) } else { index.saturating_sub(1) };
    Op::ALL[next]
}

pub fn scroll_speed(modifier: Modifier, forward: bool) -> Modifier {
    let index = Modifier::ALL.iter().position(|m| *m == modifier).unwrap_or(1);
    let next = if forward { (index + 1).min(Modifier::ALL.len() - 1) } else { index.saturating_sub(1) };
    Modifier::ALL[next]
}

/// `ScrollInput.mouseScrolled` with the range `1 ..= max` (`withRange(1, max + 1)`), the instruction's shift step, and for a
/// delay `withStepFunction`: under 20 ticks a step is 1 (20 with Shift), above it 20 (100 with Shift).
pub fn scroll_value(op: Op, current: i32, forward: bool, shift: bool) -> i32 {
    if !op.has_value() {
        return current;
    }
    let shift_step = op.shift_step();
    let step = if op == Op::Delay {
        let mut v = current;
        if !forward {
            v -= 1;
        }
        if v < 20 {
            if shift { 20 } else { 1 }
        } else if shift {
            100
        } else {
            20
        }
    } else if shift {
        shift_step
    } else {
        1
    };
    let mut state = current + if forward { step } else { -step };
    if shift {
        state -= state % shift_step;
    }
    state.clamp(1, op.max_value())
}

/// A value the screen shows when a row's type changes under it: a row of a type with a value is always in range.
pub fn fix_value(instruction: &mut Instruction) {
    if instruction.op.has_value() {
        instruction.value = instruction.value.clamp(1, instruction.op.max_value());
    }
}

/// Opening: the block's position and its program; closing: the same with the edited program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub pos: [i32; 3],
    pub program: Vec<Instruction>,
}

const SEP: char = '\u{1f}';

impl Message {
    pub fn encode(&self) -> String {
        let program: Vec<String> = self
            .program
            .iter()
            .map(|i| format!("{}:{}:{}", i.op.name(), i.modifier.name(), i.value))
            .collect();
        format!("{}{SEP}{}{SEP}{}{SEP}{}", self.pos[0], self.pos[1], self.pos[2], program.join(","))
    }

    pub fn decode(text: &str) -> Option<Message> {
        let mut parts = text.splitn(4, SEP);
        let pos = [parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?];
        let mut program = Vec::new();
        for entry in parts.next()?.split(',').filter(|e| !e.is_empty()) {
            let mut f = entry.split(':');
            let op = Op::from_name(f.next()?)?;
            let modifier = Modifier::from_name(f.next()?)?;
            let value = f.next()?.parse().ok()?;
            program.push(Instruction { op, modifier, value });
        }
        if program.len() > MAX_INSTRUCTIONS {
            return None;
        }
        Some(Message { pos, program })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_inputs_sit_in_each_row() {
        assert_eq!(input_rect(0, Input::Type), Rect::new(30, 20, 50, 18));
        assert_eq!(input_rect(2, Input::Value), Rect::new(88, 64, 28, 18));
        assert_eq!(input_rect(4, Input::Speed), Rect::new(118, 108, 28, 18));
        assert_eq!(confirm_button(), Rect::new(140, 137, 18, 18));
        assert_eq!(row_y(1), 38);
        assert_eq!(label_y(0), 25);
        assert_eq!(corner([640, 360]), ((640 - 173) / 2 - 20, (360 - 161) / 2));
    }

    #[test]
    fn a_program_shows_up_to_its_first_end() {
        let p = vec![Instruction::with(Op::TurnAngle, 90), Instruction::new(Op::End), Instruction::with(Op::Delay, 5)];
        assert_eq!(screen_program(&p).len(), 2);
        let open = vec![Instruction::with(Op::TurnAngle, 90)];
        let shown = screen_program(&open);
        assert_eq!(shown.len(), 2);
        assert_eq!(shown[1].op, Op::End);
        let full: Vec<Instruction> = (0..5).map(|_| Instruction::with(Op::Delay, 10)).collect();
        assert_eq!(screen_program(&full).len(), 5);
    }

    #[test]
    fn a_new_type_starts_from_its_default_and_keeps_an_end_below() {
        let mut p = vec![Instruction::with(Op::TurnAngle, 90), Instruction::new(Op::End)];
        set_type(&mut p, 0, Op::Delay);
        assert_eq!((p[0].op, p[0].value), (Op::Delay, 10));
        assert_eq!(p.len(), 2);
        // The last row changed from End grows an End after it.
        set_type(&mut p, 1, Op::TurnDistance);
        assert_eq!((p[1].value, p.len(), p[2].op), (5, 3, Op::End));
        // An End cuts everything below it.
        set_type(&mut p, 0, Op::End);
        assert_eq!(p.len(), 1);
        // No sixth row.
        let mut full: Vec<Instruction> = (0..5).map(|_| Instruction::with(Op::Delay, 10)).collect();
        set_type(&mut full, 4, Op::Await);
        assert_eq!(full.len(), 5);
    }

    #[test]
    fn the_wheel_steps_the_type_and_the_speed_without_wrapping() {
        assert_eq!(scroll_type(Op::TurnAngle, false), Op::TurnAngle);
        assert_eq!(scroll_type(Op::TurnAngle, true), Op::TurnDistance);
        assert_eq!(scroll_type(Op::End, true), Op::End);
        assert_eq!(scroll_speed(Modifier::Forward, true), Modifier::Back);
        assert_eq!(scroll_speed(Modifier::ForwardFast, false), Modifier::ForwardFast);
    }

    #[test]
    fn the_wheel_steps_a_value_as_scroll_input_does() {
        // Angle: 1 a step, 45 with Shift (rounded down to the step), 1 to 360.
        assert_eq!(scroll_value(Op::TurnAngle, 90, true, false), 91);
        assert_eq!(scroll_value(Op::TurnAngle, 90, true, true), 135);
        assert_eq!(scroll_value(Op::TurnAngle, 100, true, true), 135);
        assert_eq!(scroll_value(Op::TurnAngle, 360, true, false), 360);
        assert_eq!(scroll_value(Op::TurnAngle, 1, false, false), 1);
        // Delay: 1 under 20 ticks, 20 over, with Shift 20 and 100.
        assert_eq!(scroll_value(Op::Delay, 10, true, false), 11);
        assert_eq!(scroll_value(Op::Delay, 19, true, false), 20);
        assert_eq!(scroll_value(Op::Delay, 20, true, false), 40);
        assert_eq!(scroll_value(Op::Delay, 20, false, false), 19);
        assert_eq!(scroll_value(Op::Delay, 40, false, false), 20);
        assert_eq!(scroll_value(Op::Delay, 10, true, true), 20);
        assert_eq!(scroll_value(Op::Delay, 100, true, true), 200);
        assert_eq!(scroll_value(Op::Delay, 600, true, false), 600);
        assert_eq!(scroll_value(Op::TurnDistance, 5, true, true), 10);
        assert_eq!(scroll_value(Op::End, -1, true, false), -1);
    }

    #[test]
    fn the_value_text_is_centred_on_its_input() {
        assert_eq!(value_x(12.0), 96);
        assert_eq!(value_x(24.0), 90);
    }

    #[test]
    fn the_program_round_trips_and_a_bad_one_is_refused() {
        let message = Message {
            pos: [-3, 70, 12],
            program: vec![
                Instruction { op: Op::TurnAngle, modifier: Modifier::BackFast, value: 270 },
                Instruction::with(Op::Delay, 40),
                Instruction::new(Op::End),
            ],
        };
        assert_eq!(Message::decode(&message.encode()), Some(message));
        assert_eq!(Message::decode("1\u{1f}2\u{1f}3\u{1f}NOPE:FORWARD:1"), None);
        let six = vec!["DELAY:FORWARD:1"; 6].join(",");
        assert_eq!(Message::decode(&format!("1\u{1f}2\u{1f}3\u{1f}{six}")), None);
        assert_eq!(Message::decode("1\u{1f}2\u{1f}3\u{1f}").unwrap().program.len(), 0);
    }
}
