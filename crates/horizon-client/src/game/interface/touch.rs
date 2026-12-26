//! Touch controls (Android; ANDROID.md), laid out like Bedrock Edition's.
//!
//! The default layout (`Preset::Dpad`) is Bedrock's classic one: a D-pad of
//! square arrow buttons bottom left (the forward diagonals show while forward
//! is held, sneak in its centre, a double tap on forward sprints), jump bottom
//! right, pause and chat at the top, and the hotbar's "..." button.
//! Aiming follows `Aim`: `Touch` (Bedrock's Touch mode) breaks and uses at the
//! touched point with a hold-progress ring around the finger; `Crosshair`
//! (Bedrock's split controls) acts at the centre crosshair. The joystick
//! layouts stay as presets. Every icon is drawn here from small pixel grids.
//!
//! In menus a finger is the mouse (down = left click, moving drags). In the
//! world the controls are drawn over the HUD (`draw_touch_controls`): a
//! joystick, jump, sneak, sprint (a toggle), attack and
//! use (held; the same finger turns the view), pause, chat, keyboard, inventory,
//! drop, F1/F2/F3/F5 and the layout editor (the gear). Hotbar slots select
//! on tap. Anywhere else turns the view; a short tap there attacks the
//! entity under the crosshair or else uses (right click), and a finger held
//! still breaks (left click), as on Bedrock. Buttons go through the
//! controller bindings (the virtual pad `horizon-ctl pad` uses).
//!
//! The editor moves (drag), resizes and fades each control, hides or shows
//! it, and saves to `touch_layout.json` in the game directory.
//!
//! A focused text field brings up the soft keyboard (`android_ime`).
use super::event_loop::EventLoopCtl;
use super::Game;
use horizon_client::{
    gamepad::Button,
    held::Source,
    hud::{HudAtlas, HudBatch, rgba},
    keybinds::{self, KeyBinds},
};
#[cfg(target_os = "android")]
use horizon_client::osk;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, time::Instant};
use winit::{
    dpi::PhysicalPosition,
    keyboard::KeyCode,
    event::{DeviceId, ElementState, MouseButton, MouseScrollDelta, Touch, TouchPhase, WindowEvent},
};

/// Held this long without moving, a look finger breaks blocks.
const HOLD_MS: u128 = 280;
/// On a list screen, a finger moved further than this (GUI pixels) drags or scrolls, not taps.
const SWIPE_PX: f64 = 6.0;
/// A finger drawn this far (GUI pixels) scrolls a list one wheel notch (a list row's half).
const SCROLL_PX: f64 = 12.0;
/// Moved further than this (GUI pixels), a look finger is no tap or hold.
const SLOP: f64 = 4.0;
/// 0.4.3 starts on the D-pad layout: a new file, the old one stays untouched.
const LAYOUT_FILE: &str = "touch_layout_v2.json";
/// A finger that turns the view and came to rest: moves within this many GUI pixels of
/// where it rests are the touchscreen's jitter, not a turn.
const STEADY_PX: f64 = 1.25;
/// Still this long (within `STEADY_PX`), a turning finger counts as resting again.
const REST_MS: u128 = 200;
/// Around the D-pad and the joystick, a finger going down this far out (in D-pad cells, or
/// joystick radii) still takes them, never the view: a thumb that slips off and lands just
/// beside them must not stop the player and attack.
const DPAD_MARGIN_CELLS: f32 = 0.7;
const STICK_MARGIN: f32 = 1.9;

/// A turning finger's motion with a resting finger's jitter taken out: nothing turns until the
/// finger leaves the spot it rests on by more than the dead zone, then every move counts in full
/// (the dead zone's own distance too, so a slow deliberate turn loses nothing) until it rests
/// again.
#[derive(Clone, Copy, Debug)]
struct Steady {
    last: [f64; 2],
    anchor: [f64; 2],
    moving: bool,
    quiet: Instant,
}

impl Steady {
    fn new(pos: [f64; 2]) -> Self {
        Self { last: pos, anchor: pos, moving: false, quiet: Instant::now() }
    }

    /// The finger now at `pos`: how far the view turns (window pixels), if at all. `dead` is
    /// the dead zone in window pixels.
    fn step(&mut self, pos: [f64; 2], dead: f64) -> Option<[f64; 2]> {
        let away = (pos[0] - self.anchor[0]).hypot(pos[1] - self.anchor[1]) > dead;
        let turn = if self.moving {
            let d = [pos[0] - self.last[0], pos[1] - self.last[1]];
            if away {
                self.anchor = pos;
                self.quiet = Instant::now();
            } else if self.quiet.elapsed().as_millis() >= REST_MS {
                self.moving = false;
                self.anchor = pos;
            }
            Some(d)
        } else if away {
            self.moving = true;
            self.quiet = Instant::now();
            let d = [pos[0] - self.anchor[0], pos[1] - self.anchor[1]];
            self.anchor = pos;
            Some(d)
        } else {
            None
        };
        self.last = pos;
        turn.filter(|d| *d != [0.0, 0.0])
    }
}

/// What a finger is doing, from where it went down.
#[derive(Clone, Copy, Debug)]
enum Finger {
    /// Acting as the mouse in a menu.
    Pointer,
    /// The joystick; the knob's position (GUI pixels).
    Stick,
    /// On the D-pad (`Id::Dpad`).
    Dpad,
    /// Turning the view; tap = attack an entity or use, hold = attack.
    Look {
        steady: Steady,
        start: [f64; 2],
        since: Instant,
        moved: bool,
        attacking: bool,
        /// Held still with something used over time in hand (food, a potion, a bow, a
        /// shield, a spyglass...): the hold keeps use (right click) down instead of attacking.
        uses: bool,
    },
    /// Holding a controller button; with pass-through on (the bool), moving it turns the view.
    Press(Button, Steady, bool),
    /// Holding a trigger (0 = use, 1 = attack) from its button; moving the
    /// same finger turns the view like `Look`, and the trigger stays held
    /// until it lifts, wherever it slides.
    Trigger { i: usize, steady: Steady, since: Instant, look: bool },
    /// Dragging a control in the editor, from this offset to its centre.
    Drag(Id, [f32; 2]),
    /// Dragging the player's own button `usize` in the editor.
    DragCustom(usize, [f32; 2]),
    /// Holding the player's own button `usize`.
    Custom(usize),
    /// Took over a hotbar slot or the keyboard; nothing until it lifts.
    Done,
    /// Holding the inventory Shift button: Shift stays down until this finger lifts.
    ShiftHold,
    /// On a list screen, down where it started and not yet a tap, a drag or a scroll.
    Pending([f64; 2]),
    /// Scrolling a list: the finger's last height, and the part of a notch not sent yet.
    Scroll(f64, f64),
}

/// Every control there is.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Id {
    Stick,
    Dpad,
    AimToggle,
    Mount,
    F8,
    Jump,
    Sneak,
    Sprint,
    Attack,
    Use,
    Pause,
    Chat,
    Keyboard,
    Inventory,
    Drop,
    F1,
    F2,
    F3,
    F5,
    Edit,
    More,
}

const IDS: [Id; 21] = [
    Id::Stick,
    Id::Dpad,
    Id::AimToggle,
    Id::Mount,
    Id::F8,
    Id::Jump,
    Id::Sneak,
    Id::Sprint,
    Id::Attack,
    Id::Use,
    Id::Pause,
    Id::Chat,
    Id::Keyboard,
    Id::Inventory,
    Id::Drop,
    Id::F1,
    Id::F2,
    Id::F3,
    Id::F5,
    Id::Edit,
    Id::More,
];

/// One control's place: centre as a fraction of the GUI, radius in GUI px.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Spec {
    x: f32,
    y: f32,
    size: f32,
    opacity: f32,
    visible: bool,
    /// This button's own choice of whether its finger turns the view (`None`: the
    /// layout's `pass_through`).
    #[serde(default)]
    look: Option<bool>,
    /// Hidden until the player opens the «More» button.
    #[serde(default)]
    in_more: bool,
}

/// Which set of controls: the classic one with attack and use buttons, Bedrock
/// Edition's (tap and hold on the screen, auto-sprint on the stick), or the
/// player's own from the editor.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Preset {
    #[default]
    Standard,
    Bedrock,
    Custom,
    /// Bedrock's D-pad (the default).
    Dpad,
}

/// Where taps and holds act (Bedrock's Touch and split controls).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Aim {
    /// At the touched point (old layout files only; read as `Crosshair`).
    Touch,
    /// At the centre crosshair: the only aim.
    #[default]
    Crosshair,
}

fn yes() -> bool {
    true
}

/// How the joystick finds the finger.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum StickMode {
    /// The base stays where the layout puts it.
    #[default]
    Fixed,
    /// The base appears under the finger that lands in the stick's zone.
    Floating,
    /// Like `Floating`, and the base is dragged along when the finger leaves it.
    Follow,
}

/// The stick's zone as a multiple of the stick's radius.
fn zone_default() -> f32 {
    3.0
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct TouchLayout {
    /// Multiplies every control's opacity.
    opacity: f32,
    controls: HashMap<Id, Spec>,
    #[serde(default)]
    preset: Preset,
    /// A finger that went down on a button also turns the view when it moves.
    /// Off: buttons keep their finger to themselves.
    #[serde(default = "yes")]
    pass_through: bool,
    #[serde(default)]
    aim: Aim,
    /// Empty-space look only on the right half of the screen (the left is for movement).
    #[serde(default)]
    look_right: bool,
    /// Pushing the joystick all the way forward sprints (Bedrock-style).
    #[serde(default)]
    stick_sprint: bool,
    /// Fixed, floating or following joystick.
    #[serde(default)]
    stick_mode: StickMode,
    /// A floating stick starts within this many radii of its place.
    #[serde(default = "zone_default")]
    stick_zone: f32,
}

impl Default for TouchLayout {
    fn default() -> Self {
        Self::dpad()
    }
}

impl TouchLayout {
    /// Bedrock's D-pad layout on a 560 x 270 GUI: the pad bottom left (`size` is half a
    /// cell), jump bottom right, pause and chat top centre, "..." by the hotbar.
    fn dpad() -> Self {
        let (w, h) = (560.0f32, 270.0f32);
        let at = |x: f32, y: f32, size: f32| Spec { x: x / w, y: y / h, size, opacity: 1.0, visible: true, look: None, in_more: false };
        let off = |x: f32, y: f32, size: f32| Spec { visible: false, ..at(x, y, size) };
        let bar = (w / 2.0 - 91.0).floor() + 182.0;
        let controls = HashMap::from([
            (Id::Dpad, at(64.0, h - 64.0, 13.0)),
            (Id::Stick, off(56.0, h - 60.0, 34.0)),
            (Id::Jump, at(w - 44.0, h - 52.0, 16.0)),
            (Id::Sneak, off(w - 86.0, h - 24.0, 12.0)),
            (Id::Sprint, at(w - 44.0, h - 92.0, 11.0)),
            (Id::Attack, at(w - 82.0, h - 70.0, 13.0)),
            (Id::Use, at(w - 120.0, h - 52.0, 13.0)),
            (Id::Mount, at(w - 78.0, h - 104.0, 10.0)),
            (Id::AimToggle, off(w - 14.0, 40.0, 9.0)),
            (Id::Chat, at(w / 2.0 - 48.0, 12.0, 9.0)),
            (Id::Drop, at(w / 2.0 - 24.0, 12.0, 9.0)),
            (Id::Pause, at(w / 2.0, 12.0, 9.0)),
            (Id::F1, at(w / 2.0 + 24.0, 12.0, 9.0)),
            (Id::F8, at(w / 2.0 + 48.0, 12.0, 9.0)),
            (Id::Keyboard, off(w / 2.0 + 72.0, 12.0, 9.0)),
            (Id::Inventory, at(bar + 12.0, h - 11.0, 10.0)),
            (Id::F2, off(31.0, 12.0, 8.0)),
            (Id::F3, off(50.0, 12.0, 8.0)),
            (Id::F5, at(w - 14.0, 12.0, 9.0)),
            (Id::Edit, at(w - 36.0, 12.0, 8.0)),
        ]);
        Self { opacity: 0.85, controls, preset: Preset::Dpad, pass_through: true, aim: Aim::Crosshair, look_right: false, stick_sprint: false, stick_mode: StickMode::Fixed, stick_zone: zone_default() }
    }

    /// Bedrock Edition's touch layout: no attack or use buttons (tap to use or hit,
    /// hold to break), jump and sneak bottom right, pause and chat top centre,
    /// the camera switch top right; pushing the stick all the way forward sprints.
    fn bedrock() -> Self {
        let (w, h) = (560.0f32, 270.0f32);
        let at = |x: f32, y: f32, size: f32| Spec { x: x / w, y: y / h, size, opacity: 1.0, visible: true, look: None, in_more: false };
        let off = |x: f32, y: f32, size: f32| Spec { visible: false, ..at(x, y, size) };
        let bar = (w / 2.0 - 91.0).floor() + 182.0;
        let mut layout = Self::dpad();
        let controls = &mut layout.controls;
        controls.insert(Id::Dpad, off(64.0, h - 64.0, 13.0));
        controls.insert(Id::Stick, at(60.0, h - 62.0, 34.0));
        controls.insert(Id::Sneak, at(w - 86.0, h - 24.0, 12.0));
        let _ = bar;
        let controls = layout.controls;
        Self { opacity: 0.85, controls, preset: Preset::Bedrock, pass_through: true, aim: Aim::Crosshair, look_right: false, stick_sprint: false, stick_mode: StickMode::Fixed, stick_zone: zone_default() }
    }

    /// Laid out on a 560 x 270 GUI (a 20:9 phone at GUI scale 4).
    fn standard() -> Self {
        let (w, h) = (560.0f32, 270.0f32);
        let at = |x: f32, y: f32, size: f32| Spec { x: x / w, y: y / h, size, opacity: 1.0, visible: true, look: None, in_more: false };
        let bar = (w / 2.0 - 91.0).floor() + 182.0;
        let controls = HashMap::from([
            (Id::Stick, at(44.0, h - 48.0, 32.0)),
            (Id::Dpad, Spec { visible: false, ..at(62.0, h - 62.0, 13.0) }),
            (Id::AimToggle, Spec { visible: false, ..at(w - 14.0, 40.0, 9.0) }),
            (Id::Mount, Spec { visible: false, ..at(w - 78.0, h - 104.0, 10.0) }),
            (Id::F8, Spec { visible: false, ..at(109.0, 12.0, 8.0) }),
            (Id::Jump, at(w - 30.0, h - 42.0, 18.0)),
            (Id::Sneak, at(w - 72.0, h - 22.0, 13.0)),
            // Up and right of the joystick, clear of it and the hotbar.
            (Id::Sprint, at(96.0, h - 86.0, 11.0)),
            (Id::Attack, at(w - 34.0, h - 96.0, 15.0)),
            (Id::Use, at(w - 72.0, h - 66.0, 14.0)),
            (Id::Pause, at(w - 12.0, 12.0, 9.0)),
            (Id::Chat, at(w - 34.0, 12.0, 9.0)),
            (Id::Keyboard, at(w - 56.0, 12.0, 9.0)),
            (Id::Inventory, at(bar + 13.0, h - 11.0, 10.0)),
            (Id::Drop, at(bar + 13.0, h - 34.0, 10.0)),
            (Id::F1, at(12.0, 12.0, 8.0)),
            (Id::F2, at(31.0, 12.0, 8.0)),
            (Id::F3, at(50.0, 12.0, 8.0)),
            (Id::F5, at(69.0, 12.0, 8.0)),
            (Id::Edit, at(90.0, 12.0, 8.0)),
        ]);
        Self { opacity: 0.85, controls, preset: Preset::Standard, pass_through: true, aim: Aim::Crosshair, look_right: false, stick_sprint: false, stick_mode: StickMode::Fixed, stick_zone: zone_default() }
    }

    fn of(preset: Preset) -> Self {
        match preset {
            Preset::Bedrock => Self::bedrock(),
            Preset::Standard => Self::standard(),
            _ => Self::dpad(),
        }
    }

    fn load() -> Self {
        let mut layout = Self::default();
        if let Ok(text) = std::fs::read_to_string(LAYOUT_FILE)
            && let Ok(saved) = serde_json::from_str::<TouchLayout>(&text)
        {
            // A file from before presets has only controls: it is the player's own.
            let preset = if text.contains("\"preset\"") { saved.preset } else { Preset::Custom };
            // Prefer the file's places. The launcher writes `preset: custom` with its
            // own coords; `of(preset)` is the old built-in rows and would wreck them.
            if !saved.controls.is_empty() {
                layout.controls = saved.controls;
            } else if preset != Preset::Custom {
                layout = Self::of(preset);
            }
            layout.preset = preset;
            layout.opacity = saved.opacity.clamp(0.1, 1.0);
            layout.pass_through = saved.pass_through;
            layout.look_right = saved.look_right;
            layout.stick_sprint = saved.stick_sprint;
            layout.stick_mode = saved.stick_mode;
            layout.stick_zone = saved.stick_zone.clamp(1.0, 6.0);
        }
        if layout.ensure_chat() | layout.ensure_drop() {
            layout.save();
        }
        log::info!(
            "Horizon touch: layout {} ({}), d-pad {}, separate sneak {}",
            std::env::current_dir().map(|d| d.join(LAYOUT_FILE).display().to_string()).unwrap_or_else(|_| LAYOUT_FILE.into()),
            if std::path::Path::new(LAYOUT_FILE).is_file() { "read" } else { "missing, built-in" },
            layout.spec(Id::Dpad).visible,
            layout.spec(Id::Sneak).visible && !layout.spec(Id::Dpad).visible,
        );
        layout
    }

    /// Chat, More and Pause sit in one tight top-right row; unhide Chat on old files
    /// and slide the previous 72/83/94 default row to 86/91/96.
    fn ensure_chat(&mut self) -> bool {
        const Y: f32 = 0.09;
        const CHAT: f32 = 0.86;
        const MORE: f32 = 0.91;
        const PAUSE: f32 = 0.96;
        const OLD_CHAT: f32 = 0.72;
        const OLD_MORE: f32 = 0.83;
        const OLD_PAUSE: f32 = 0.94;
        let near = |a: f32, b: f32| (a - b).abs() <= 0.015;
        let at = |s: Option<Spec>, x: f32, y: f32| {
            matches!(s, Some(s) if s.visible && !s.in_more && near(s.x, x) && near(s.y, y))
        };
        let place = |spec: &mut Spec, x: f32, y: f32| {
            let mut c = false;
            if (spec.x - x).abs() > 0.001 {
                spec.x = x;
                c = true;
            }
            if (spec.y - y).abs() > 0.001 {
                spec.y = y;
                c = true;
            }
            if spec.in_more {
                spec.in_more = false;
                c = true;
            }
            if !spec.visible {
                spec.visible = true;
                c = true;
            }
            if spec.size < 6.0 {
                spec.size = 15.6;
                c = true;
            }
            c
        };

        let chat = self.controls.get(&Id::Chat).copied();
        let more = self.controls.get(&Id::More).copied();
        let pause = self.controls.get(&Id::Pause).copied();
        let buried = !matches!(chat, Some(s) if s.visible && !s.in_more);
        let move_more = at(more, OLD_MORE, Y);
        let move_pause = at(pause, OLD_PAUSE, Y);
        let old_row = (at(chat, OLD_CHAT, Y) || buried)
            && (more.is_none() || move_more)
            && (pause.is_none() || move_pause);

        let mut changed = false;
        if buried {
            let mut placed = chat.unwrap_or(Spec {
                x: CHAT,
                y: Y,
                size: 15.6,
                opacity: 1.0,
                visible: true,
                look: None,
                in_more: false,
            });
            placed.visible = true;
            placed.in_more = false;
            if placed.size < 6.0 {
                placed.size = 15.6;
            }
            self.controls.insert(Id::Chat, placed);
            changed = true;
        }

        if old_row {
            if let Some(mut s) = self.controls.get(&Id::Chat).copied() {
                if place(&mut s, CHAT, Y) {
                    self.controls.insert(Id::Chat, s);
                    changed = true;
                }
            }
            if move_more {
                if let Some(mut s) = more {
                    if place(&mut s, MORE, Y) {
                        self.controls.insert(Id::More, s);
                        changed = true;
                    }
                }
            }
            if move_pause {
                if let Some(mut s) = pause {
                    if place(&mut s, PAUSE, Y) {
                        self.controls.insert(Id::Pause, s);
                        changed = true;
                    }
                }
            }
        } else if buried {
            if let Some(m) = more.filter(|s| s.visible && !s.in_more) {
                if let Some(mut s) = self.controls.get(&Id::Chat).copied() {
                    if place(&mut s, (m.x - 0.05).max(0.0), m.y) {
                        self.controls.insert(Id::Chat, s);
                        changed = true;
                    }
                }
            } else if let Some(mut s) = self.controls.get(&Id::Chat).copied() {
                if place(&mut s, CHAT, Y) {
                    self.controls.insert(Id::Chat, s);
                    changed = true;
                }
            }
        }
        changed
    }

    /// Drop sits just left of the hotbar on the default compact layout. Old
    /// files that still bury the stock button in More (94%, 36%) are moved;
    /// a player who hid or placed Drop themselves is left alone.
    fn ensure_drop(&mut self) -> bool {
        const X: f32 = 0.34;
        const Y: f32 = 0.91;
        const OLD_X: f32 = 0.94;
        const OLD_Y: f32 = 0.36;
        let near = |a: f32, b: f32| (a - b).abs() <= 0.015;
        let drop = self.controls.get(&Id::Drop).copied();
        let place = match drop {
            None => true,
            Some(s) if !s.visible && near(s.x, 0.5) && near(s.y, 0.5) => true,
            Some(s) if s.in_more && s.visible && near(s.x, OLD_X) && near(s.y, OLD_Y) => true,
            Some(_) => false,
        };
        if !place {
            return false;
        }
        let mut placed = drop.unwrap_or(Spec {
            x: X,
            y: Y,
            size: 15.6,
            opacity: 1.0,
            visible: true,
            look: None,
            in_more: false,
        });
        placed.x = X;
        placed.y = Y;
        placed.in_more = false;
        placed.visible = true;
        if placed.size < 6.0 {
            placed.size = 15.6;
        }
        self.controls.insert(Id::Drop, placed);
        true
    }
    fn save(&self) {
        match serde_json::to_string_pretty(self) {
            Ok(text) => {
                if let Err(e) = std::fs::write(LAYOUT_FILE, text) {
                    log::warn!("Horizon: saving {LAYOUT_FILE}: {e}");
                }
            }
            Err(e) => log::warn!("Horizon: {LAYOUT_FILE}: {e}"),
        }
    }
    /// The launcher's 2–4 finger defaults (`freshTouch` in the launcher): same
    /// percentages and size formula as `TouchLayoutFile.spec`.
    fn compact(template: &str) -> Self {
        let dpad = template == "classic";
        let pvp = template == "pvp";
        let item = |x: f32, y: f32, size_pct: f32, scale: f32, base: f32, in_more: bool| Spec {
            x: (x / 100.0).clamp(0.0, 1.0),
            y: (y / 100.0).clamp(0.0, 1.0),
            size: (13.0 * (size_pct * scale / 100.0) * base).clamp(6.0, 44.0),
            opacity: 1.0,
            visible: true,
            look: None,
            in_more,
        };
        let hidden = || Spec {
            x: 0.5,
            y: 0.5,
            size: 10.0,
            opacity: 1.0,
            visible: false,
            look: None,
            in_more: false,
        };
        let mut controls: HashMap<Id, Spec> = IDS.into_iter().map(|id| (id, hidden())).collect();
        let (mx, my, mscale) = if dpad { (18.0, 73.0, 1.7) } else { (17.0, 75.0, 1.85) };
        let sneak_y = if dpad { 54.0 } else { 55.0 };
        if dpad {
            let mut pad = item(mx, my, 120.0, mscale, 1.0, false);
            pad.size = dpad_half((pad.size * 1.6).min(120.0));
            controls.insert(Id::Dpad, pad);
            controls.insert(Id::Sprint, item(7.0, 50.0, 120.0, 1.0, 1.0, false));
        } else {
            controls.insert(Id::Stick, item(mx, my, 120.0, mscale, 1.6, false));
        }
        let atk = if pvp { 155.0 } else { 125.0 };
        let jmp = if pvp { 160.0f32.max(155.0) } else { 160.0 };
        controls.insert(Id::Sneak, item(31.0, sneak_y, 120.0, 1.0, 1.0, false));
        controls.insert(Id::Inventory, item(66.0, 91.0, 120.0, 1.0, 1.0, false));
        controls.insert(Id::Attack, item(72.0, 55.0, atk, 1.0, 1.0, false));
        controls.insert(Id::Use, item(72.0, 78.0, 125.0, 1.0, 1.0, false));
        controls.insert(Id::Jump, item(88.0, 70.0, jmp, 1.0, 1.0, false));
        controls.insert(Id::Pause, item(96.0, 9.0, 120.0, 1.0, 1.0, false));
        controls.insert(Id::More, item(91.0, 9.0, 120.0, 1.0, 1.0, false));
        controls.insert(Id::F1, item(62.0, 22.0, 120.0, 1.0, 1.0, true));
        controls.insert(Id::F2, item(73.0, 22.0, 120.0, 1.0, 1.0, true));
        controls.insert(Id::F3, item(83.0, 22.0, 120.0, 1.0, 1.0, true));
        controls.insert(Id::F5, item(94.0, 22.0, 120.0, 1.0, 1.0, true));
        controls.insert(Id::Chat, item(86.0, 9.0, 120.0, 1.0, 1.0, false));
        controls.insert(Id::Edit, item(83.0, 36.0, 120.0, 1.0, 1.0, true));
        controls.insert(Id::Drop, item(34.0, 91.0, 120.0, 1.0, 1.0, false));
        Self {
            opacity: 1.0,
            controls,
            preset: Preset::Custom,
            pass_through: false,
            aim: Aim::Crosshair,
            look_right: true,
            stick_sprint: !dpad,
            stick_mode: StickMode::Fixed,
            stick_zone: zone_default(),
        }
    }

    /// Whether a finger on `id` also turns the view.
    fn looks(&self, id: Option<Id>) -> bool {
        id.and_then(|id| self.controls.get(&id)?.look).unwrap_or(self.pass_through)
    }
    fn spec(&self, id: Id) -> Spec {
        self.controls.get(&id).copied().unwrap_or(Spec { x: 0.5, y: 0.5, size: 10.0, opacity: 1.0, visible: true, look: None, in_more: false })
    }
}

/// The player's own buttons, kept apart from the layout presets.
const BUTTONS_FILE: &str = "touch_buttons.json";

/// When the layout and the buttons were last written.
fn layout_stamp() -> (Option<std::time::SystemTime>, Option<std::time::SystemTime>) {
    let at = |f: &str| std::fs::metadata(f).and_then(|m| m.modified()).ok();
    (at(LAYOUT_FILE), at(BUTTONS_FILE))
}

/// A button the player added: a key (`R`, `key.keyboard.r`) or a chat command
/// (`/orbital give`), with its label and place.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct CustomButton {
    x: f32,
    y: f32,
    size: f32,
    label: String,
    bind: String,
    /// The launcher's texture for it (`playerlist`, `custom`...), drawn instead of the label.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    sprite: String,
    #[serde(default)]
    in_more: bool,
}

impl CustomButton {
    /// The key it presses (a bare `R` is `key.keyboard.r`); `None` for a command.
    fn key(&self) -> Option<KeyCode> {
        if self.bind.starts_with('/') {
            return None;
        }
        let name = self.bind.to_lowercase();
        let name = if name.starts_with("key.") { name } else { format!("key.keyboard.{name}") };
        keybinds::key_code(&name)
    }
    /// A gameplay mapping (`key.playerlist`) rather than a physical key.
    fn mapping(&self) -> Option<String> {
        if self.bind.starts_with('/') {
            return None;
        }
        let name = self.bind.trim().to_lowercase();
        if !name.starts_with("key.") || name.starts_with("key.keyboard.") || name.starts_with("key.mouse.") {
            return None;
        }
        (KeyBinds::default_of(&name) != "key.keyboard.unknown").then_some(name)
    }
    fn mouse(&self) -> Option<MouseButton> {
        if self.bind.starts_with('/') {
            return None;
        }
        let name = self.bind.to_lowercase();
        keybinds::mouse_button(&name)
    }
    fn valid(&self) -> bool {
        self.bind.starts_with('/') || self.key().is_some() || self.mapping().is_some() || self.mouse().is_some()
    }
}

fn load_buttons() -> Vec<CustomButton> {
    let buttons: Vec<CustomButton> = std::fs::read_to_string(BUTTONS_FILE)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    without_dead_buttons(buttons)
}

/// The launcher's old hotbar arrows pressed PageUp / PageDown, which nothing in the game
/// is bound to: they only sat next to the hotbar. Files written before 0.4.9.1 still
/// carry them.
fn without_dead_buttons(buttons: Vec<CustomButton>) -> Vec<CustomButton> {
    buttons
        .into_iter()
        .filter(|b| !matches!(b.bind.as_str(), "key.keyboard.page.up" | "key.keyboard.page.down"))
        .collect()
}

/// TAB / player list, in the More menu — same place as `freshTouch`.
fn compact_buttons() -> Vec<CustomButton> {
    vec![CustomButton {
        x: 0.73,
        y: 0.36,
        size: 13.2,
        label: String::new(),
        bind: "key.playerlist".into(),
        sprite: "playerlist".into(),
        in_more: true,
    }]
}

fn compact_kind(layout: &TouchLayout) -> &'static str {
    if layout.spec(Id::Dpad).visible && !layout.spec(Id::Stick).visible {
        "classic"
    } else if layout.spec(Id::Stick).visible && layout.spec(Id::Attack).size >= 19.0 {
        "pvp"
    } else if layout.spec(Id::Stick).visible {
        "modern"
    } else {
        ""
    }
}

fn save_buttons(buttons: &[CustomButton]) {
    match serde_json::to_string_pretty(buttons) {
        Ok(text) => {
            if let Err(e) = std::fs::write(BUTTONS_FILE, text) {
                log::warn!("Horizon: saving {BUTTONS_FILE}: {e}");
            }
        }
        Err(e) => log::warn!("Horizon: {BUTTONS_FILE}: {e}"),
    }
}

/// Old in-game drag editor (no longer opened; edit/reset live in the launcher).
#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq, Debug)]
enum EditAction {
    SizeDown,
    SizeUp,
    FadeDown,
    FadeUp,
    AllFadeDown,
    AllFadeUp,
    Toggle,
    Reset,
    Save,
    Standard,
    Bedrock,
    Custom,
    PassThrough,
    Dpad,
    AddButton,
    AddCommand,
    RemoveButton,
}

#[allow(dead_code)]
const PRESET_ACTIONS: [(EditAction, &str); 5] = [
    (EditAction::Dpad, "D-pad"),
    (EditAction::Bedrock, "Joystick"),
    (EditAction::Standard, "Buttons"),
    (EditAction::Custom, "Custom"),
    (EditAction::PassThrough, "Look: on"),
];

#[allow(dead_code)]
const BUTTON_ACTIONS: [(EditAction, &str); 3] =
    [(EditAction::AddButton, "+ Button"), (EditAction::AddCommand, "+ Command"), (EditAction::RemoveButton, "- Button")];

#[allow(dead_code)]
const EDIT_ACTIONS: [(EditAction, &str); 9] = [
    (EditAction::SizeDown, "Size-"),
    (EditAction::SizeUp, "Size+"),
    (EditAction::FadeDown, "Alpha-"),
    (EditAction::FadeUp, "Alpha+"),
    (EditAction::AllFadeDown, "All-"),
    (EditAction::AllFadeUp, "All+"),
    (EditAction::Toggle, "Hide"),
    (EditAction::Reset, "Reset"),
    (EditAction::Save, "Save"),
];

/// In-game gear menu: pick a default layout, change opacity, or open the layout editor.
#[derive(Clone, Copy, PartialEq, Debug)]
enum QuickAction {
    Editor,
    Joystick,
    Dpad,
    Pvp,
    FadeDown,
    FadeUp,
    Close,
}

pub(super) struct Touches {
    /// The player's own buttons (`touch_buttons.json`).
    buttons: Vec<CustomButton>,
    /// The one of them picked in the editor.
    selected_button: Option<usize>,
    more_open: bool,
    /// "+ Button" was pressed: the next key pressed becomes a new button.
    capture_key: bool,
    fingers: HashMap<u64, Finger>,
    /// The joystick knob's offset from the centre, -1..1.
    knob: [f32; 2],
    /// Where a floating joystick's base is while a finger holds it (GUI pixels).
    stick_base: Option<[f32; 2]>,
    /// The D-pad's held direction (x right, y forward), if any.
    dpad: Option<[i8; 2]>,
    /// When forward was last let go on the D-pad (a second tap soon after sprints).
    forward_up: Option<Instant>,
    /// Touch aiming: the point acted at, -1..1 across the screen (y up).
    aim_at: Option<[f32; 2]>,
    /// Frames the aim point stays after a tap (so the tick acts there).
    aim_frames: u8,
    /// Frames until the Mount button's dismount sneak lets go.
    unsneak_frames: u8,
    /// Frames until tapped triggers are released (use, attack).
    trigger_release: [u8; 2],
    /// Sneak toggled on (Bedrock's sneak button toggles).
    sneaking: bool,
    /// The finger (pointer id) holding the inventory Shift button, while it is down:
    /// taps of another finger quick-move stacks. None while Shift is not held.
    shift_hold: Option<u64>,
    /// Sprint toggled on; off again when the joystick is let go.
    sprinting: bool,
    layout: TouchLayout,
    /// The control the last finger went down on (for its own pass-through choice).
    pressing: Option<Id>,
    /// The layout editor is open; the selected control. No longer entered in-game.
    editing: bool,
    /// The gear's quick menu (layout pick + opacity) is open.
    quick_menu: bool,
    /// When the layout files were last looked at, and their times then: what the layout
    /// editor (the launcher's, opened from the game) saves is taken at once.
    files_checked: Instant,
    files_stamp: (Option<std::time::SystemTime>, Option<std::time::SystemTime>),
    selected: Option<Id>,
    /// The editor changed a control since it opened (saving makes it Custom).
    dirty: bool,
    /// Where the finger now going down on a button is (for pass-through).
    press_at: [f64; 2],
    /// The soft keyboard was asked for.
    ime_shown: bool,
    /// A menu tap since the last frame: ask for the keyboard again if a field wants it.
    ime_retap: bool,
    /// The player tapped while a text field had the focus (outside the chat): the keyboard may
    /// show for that field until it loses the focus or Done is pressed. A field that takes the
    /// focus by itself as its screen opens doesn't bring the keyboard up.
    ime_armed: bool,
    /// The last menu tap went down inside a text field's box.
    ime_tap_field: bool,
    /// Whether the creative inventory showed its search tab last frame, `None` while closed.
    creative_search: Option<bool>,
    /// Window pixels the title's screen is drawn higher by, for the soft keyboard: a finger's
    /// place is moved back by as much, so what is under it is what gets pressed.
    pub(super) title_lift: f32,
    /// A controller, keyboard or mouse plays: the controls are hidden until a touch.
    pub(super) hardware: bool,
    /// A mouse has been used: the pointer is captured while playing.
    pub(super) mouse: bool,
    /// The pointer capture last asked for.
    pub(super) pointer_captured: Option<bool>,
}

impl Default for Touches {
    fn default() -> Self {
        Self {
            fingers: HashMap::new(),
            knob: [0.0; 2],
            stick_base: None,
            dpad: None,
            forward_up: None,
            aim_at: None,
            aim_frames: 0,
            unsneak_frames: 0,
            trigger_release: [0; 2],
            sneaking: false,
            shift_hold: None,
            sprinting: false,
            layout: if cfg!(target_os = "android") { TouchLayout::load() } else { TouchLayout::default() },
            pressing: None,
            editing: false,
            quick_menu: false,
            files_checked: Instant::now(),
            files_stamp: layout_stamp(),
            selected: None,
            dirty: false,
            press_at: [0.0; 2],
            ime_shown: false,
            ime_retap: false,
            ime_armed: false,
            ime_tap_field: false,
            creative_search: None,
            title_lift: 0.0,
            hardware: false,
            mouse: false,
            pointer_captured: None,
            buttons: if cfg!(target_os = "android") { load_buttons() } else { Vec::new() },
            selected_button: None,
            more_open: false,
            capture_key: false,
        }
    }
}

/// The GUI's size, for placing controls.
#[derive(Clone, Copy)]
struct Gui {
    w: f32,
    h: f32,
}

impl Gui {
    fn place(&self, layout: &TouchLayout, id: Id) -> ([f32; 2], f32) {
        let s = layout.spec(id);
        let mut c = [s.x * self.w, s.y * self.h];
        if matches!(id, Id::Drop | Id::Inventory) {
            c[0] = self.clear_of_hotbar(c, s.size);
        }
        if !matches!(id, Id::Dpad | Id::Stick) && s.visible {
            c[1] = self.clear_of_dpad(layout, c, s.size);
        }
        // Nothing hangs off the screen: a pad (3 x 3 cells) or a button stays whole.
        if id != Id::Stick {
            let reach = if id == Id::Dpad { dpad_cell(s.size) + s.size } else { s.size };
            if self.w > reach * 2.0 && self.h > reach * 2.0 {
                c[0] = c[0].clamp(reach, self.w - reach);
                c[1] = c[1].clamp(reach, self.h - reach);
            }
        }
        (c, s.size)
    }
    /// The D-pad is in GUI pixels and the other controls in screen fractions, so on some
    /// screens a button lands where the forward diagonals show while forward is held (the
    /// launcher's Classic layout put sprint and sneak there) and they cover it. Lift such a
    /// button above the pad's whole 3 x 3 footprint.
    fn clear_of_dpad(&self, layout: &TouchLayout, c: [f32; 2], r: f32) -> f32 {
        const GAP: f32 = 3.0;
        let pad = layout.spec(Id::Dpad);
        if !pad.visible {
            return c[1];
        }
        let centre = [pad.x * self.w, pad.y * self.h];
        let reach = dpad_cell(pad.size) + pad.size;
        let apart_x = (c[0] - centre[0]).abs() >= reach + r + GAP;
        let apart_y = (c[1] - centre[1]).abs() >= reach + r + GAP;
        if apart_x || apart_y {
            return c[1];
        }
        (centre[1] - reach - r - GAP).max(r)
    }
    /// The hotbar is a fixed 182 GUI pixels wide while the layout is in screen
    /// fractions, so on some screens Drop and Inventory land over slot 1 / 9 and
    /// a tap meant for the slot throws the item. Push such a button out to the
    /// nearer side of the bar, clear of its touch reach (`r + 4`).
    fn clear_of_hotbar(&self, c: [f32; 2], r: f32) -> f32 {
        const GAP: f32 = 6.0;
        let left = self.hotbar_x();
        let right = left + 182.0;
        if c[1] + r < self.h - 23.0 {
            return c[0];
        }
        if c[0] + r + GAP <= left || c[0] - r - GAP >= right {
            return c[0];
        }
        if c[0] < (left + right) / 2.0 {
            left - r - GAP
        } else {
            right + r + GAP
        }
    }
    fn custom(&self, b: &CustomButton) -> ([f32; 2], f32) {
        ([b.x * self.w, b.y * self.h], b.size)
    }
    /// The player's own button under `p`.
    fn custom_hit(&self, buttons: &[CustomButton], p: [f32; 2], more_open: bool, editing: bool) -> Option<usize> {
        buttons.iter().position(|b| {
            if b.in_more && !more_open && !editing { return false; }
            let (c, r) = self.custom(b);
            (p[0] - c[0]).abs().max((p[1] - c[1]).abs()) <= r + 3.0
        })
    }
    fn hotbar_x(&self) -> f32 {
        (self.w / 2.0 - 91.0).floor()
    }
    fn hotbar_slot(&self, p: [f32; 2]) -> Option<usize> {
        let x = p[0] - self.hotbar_x();
        (p[1] >= self.h - 23.0 && (0.0..182.0).contains(&x)).then(|| ((x / 20.0) as usize).min(8))
    }
    /// The close (back) button over menus and containers, top right: the creative screen's X,
    /// the same size.
    fn close(&self) -> ([f32; 2], f32) {
        let r = horizon_client::creative::CLOSE_SIZE / 2.0;
        ([self.w - 34.0, 24.0], r)
    }
    /// The Shift button's square (x, y, side) in GUI pixels: in the empty margin
    /// left of the open panel (left_edge is the panel's left edge, or the open
    /// recipe book's, whichever is further left), near the panel's bottom.
    fn shift_button_at(&self, left_edge: f32, panel_bottom: f32) -> [f32; 4] {
        const GAP: f32 = 6.0;
        const MARGIN: f32 = 4.0;
        let side = SHIFT_SPRITE as f32;
        let sx = (left_edge - side - GAP).max(MARGIN);
        let sy = (panel_bottom - side - GAP).clamp(MARGIN, (self.h - MARGIN - side).max(MARGIN));
        [sx.round(), sy.round(), side, side]
    }
    /// A finger-sized target around the drawn button.
    fn shift_button_hit_at(&self, b: [f32; 4], p: [f32; 2]) -> bool {
        let [x, y, w, h] = b;
        p[0] >= x - 6.0 && p[0] <= x + w + 6.0 && p[1] >= y - 6.0 && p[1] <= y + h + 6.0
    }
    fn close_hit(&self, p: [f32; 2]) -> bool {
        let (c, r) = self.close();
        // A finger-sized target around the drawn tile.
        (p[0] - c[0]).hypot(p[1] - c[1]) <= r + 10.0
    }
    /// The control under `p`; hidden ones only in the editor.
    fn hit(&self, layout: &TouchLayout, p: [f32; 2], editing: bool, more_open: bool) -> Option<Id> {
        IDS.into_iter()
            .filter(|&id| {
                let s = layout.spec(id);
                if id == Id::Stick && !editing && layout.stick_mode != StickMode::Fixed {
                    return false;
                }
                // With the D-pad the centre cell is sneak, so the separate sneak button is off.
                if id == Id::Sneak && !editing && layout.spec(Id::Dpad).visible {
                    return false;
                }
                (editing || s.visible) && (editing || more_open || !s.in_more)
            })
            .filter_map(|id| {
                let (c, r) = self.place(layout, id);
                if id == Id::Dpad {
                    // Three cells across, each two half-cells and a gap.
                    let reach = dpad_cell(r) * 1.5;
                    let d = (p[0] - c[0]).abs().max((p[1] - c[1]).abs());
                    return (d <= reach).then_some((id, d - reach));
                }
                let d = (p[0] - c[0]).hypot(p[1] - c[1]);
                let reach = if id == Id::Stick && !editing { r * 1.6 } else { r + 4.0 };
                (d <= reach).then_some((id, d - r))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id)
    }
    /// The editor's panel: a row of buttons a third of the way down.
    #[allow(dead_code)]
    fn panel(&self) -> impl Iterator<Item = (EditAction, &'static str, [f32; 4])> {
        let bw = 44.0f32;
        let gap = 3.0;
        let total = EDIT_ACTIONS.len() as f32 * (bw + gap) - gap;
        let x0 = ((self.w - total) / 2.0).floor();
        let y = (self.h * 0.32).floor();
        let pw = 56.0f32;
        let ptotal = PRESET_ACTIONS.len() as f32 * (pw + gap) - gap;
        let px0 = ((self.w - ptotal) / 2.0).floor();
        EDIT_ACTIONS
            .into_iter()
            .enumerate()
            .map(move |(i, (a, l))| (a, l, [x0 + i as f32 * (bw + gap), y, bw, 16.0]))
            .chain(
                PRESET_ACTIONS
                    .into_iter()
                    .enumerate()
                    .map(move |(i, (a, l))| (a, l, [px0 + i as f32 * (pw + gap), y + 19.0, pw, 16.0])),
            )
            .chain({
                let btotal = BUTTON_ACTIONS.len() as f32 * (pw + gap) - gap;
                let bx0 = ((self.w - btotal) / 2.0).floor();
                BUTTON_ACTIONS
                    .into_iter()
                    .enumerate()
                    .map(move |(i, (a, l))| (a, l, [bx0 + i as f32 * (pw + gap), y + 38.0, pw, 16.0]))
            })
    }
    /// The D-pad cell under `p` (x right, y forward), `None` off the pad.
    fn dpad_at(&self, layout: &TouchLayout, p: [f32; 2]) -> Option<[i8; 2]> {
        let (c, r) = self.place(layout, Id::Dpad);
        let cell = dpad_cell(r);
        let (fx, fy) = ((p[0] - c[0]) / cell, (c[1] - p[1]) / cell);
        if fx.abs() > 1.6 || fy.abs() > 1.6 {
            return None;
        }
        Some([fx.round().clamp(-1.0, 1.0) as i8, fy.round().clamp(-1.0, 1.0) as i8])
    }
    /// The cell a finger held on the D-pad points to, wherever it is: off the pad, the
    /// cell on the pad's edge in its direction.
    fn dpad_steer(&self, layout: &TouchLayout, p: [f32; 2]) -> [i8; 2] {
        let (c, r) = self.place(layout, Id::Dpad);
        let cell = dpad_cell(r);
        let (mut fx, mut fy) = ((p[0] - c[0]) / cell, (c[1] - p[1]) / cell);
        let far = fx.abs().max(fy.abs());
        if far > 1.5 {
            (fx, fy) = (fx / far * 1.5, fy / far * 1.5);
        }
        [fx.round().clamp(-1.0, 1.0) as i8, fy.round().clamp(-1.0, 1.0) as i8]
    }
    /// A touch inside a floating joystick's zone.
    fn stick_zone_hit(&self, layout: &TouchLayout, p: [f32; 2]) -> bool {
        if layout.stick_mode == StickMode::Fixed || !layout.spec(Id::Stick).visible {
            return false;
        }
        let (c, r) = self.place(layout, Id::Stick);
        (p[0] - c[0]).hypot(p[1] - c[1]) <= r * layout.stick_zone
    }
    /// The D-pad or joystick (whichever shows) when `p` is just outside it.
    fn move_margin_hit(&self, layout: &TouchLayout, p: [f32; 2]) -> Option<Id> {
        if layout.spec(Id::Dpad).visible {
            let (c, r) = self.place(layout, Id::Dpad);
            let reach = dpad_cell(r) * (1.5 + DPAD_MARGIN_CELLS);
            if (p[0] - c[0]).abs().max((p[1] - c[1]).abs()) <= reach {
                return Some(Id::Dpad);
            }
        }
        if layout.spec(Id::Stick).visible && layout.stick_mode == StickMode::Fixed {
            let (c, r) = self.place(layout, Id::Stick);
            if (p[0] - c[0]).hypot(p[1] - c[1]) <= r * STICK_MARGIN {
                return Some(Id::Stick);
            }
        }
        None
    }
    #[allow(dead_code)]
    fn panel_hit(&self, p: [f32; 2]) -> Option<EditAction> {
        self.panel()
            .find(|(_, _, r)| p[0] >= r[0] && p[0] < r[0] + r[2] && p[1] >= r[1] && p[1] < r[1] + r[3])
            .map(|(a, _, _)| a)
    }
    /// Layout + opacity, high on the screen, clear of the thumb zones.
    fn quick_panel(&self) -> impl Iterator<Item = (QuickAction, &'static str, [f32; 4])> {
        let items = [
            (QuickAction::Joystick, "Joystick"),
            (QuickAction::Dpad, "D-pad"),
            (QuickAction::Pvp, "PvP"),
            (QuickAction::FadeDown, "Opacity-"),
            (QuickAction::FadeUp, "Opacity+"),
            (QuickAction::Editor, "Editor"),
            (QuickAction::Close, "Close"),
        ];
        let bw = 72.0f32;
        let bh = 16.0f32;
        let gap = 4.0;
        let cols = 3.0;
        let total = cols * (bw + gap) - gap;
        let x0 = ((self.w - total) / 2.0).floor();
        let y0 = (self.h * 0.18).floor();
        items.into_iter().enumerate().map(move |(i, (a, l))| {
            let col = (i % 3) as f32;
            let row = (i / 3) as f32;
            (a, l, [x0 + col * (bw + gap), y0 + row * (bh + gap), bw, bh])
        })
    }
    fn quick_panel_hit(&self, p: [f32; 2]) -> Option<QuickAction> {
        self.quick_panel()
            .find(|(_, _, r)| p[0] >= r[0] && p[0] < r[0] + r[2] && p[1] >= r[1] && p[1] < r[1] + r[3])
            .map(|(a, _, _)| a)
    }
}

/// The top of the screen, above which empty space always turns the camera.
const TOP_LOOK_BAND: f32 = 0.42;

/// Whether an empty-space touch at `p` turns the camera. A layout that keeps the
/// left half for the thumb (`look_right`) still looks in its top band, so the
/// top-left corner is not dead.
fn world_look(gui: &Gui, layout: &TouchLayout, p: [f32; 2]) -> bool {
    !layout.look_right || p[0] >= gui.w * 0.5 || p[1] < gui.h * TOP_LOOK_BAND
}

/// A filled square of half-size `r` at `c` (round shapes are gone from the touch HUD).
fn disc(batch: &mut HudBatch, atlas: &HudAtlas, c: [f32; 2], r: f32, color: u32) {
    batch.fill(atlas, c[0] - r, c[1] - r, r * 2.0, r * 2.0, color);
}

/// A square outline `t` wide round `c`, `r` out (no circles anywhere on the touch HUD).
fn outline(batch: &mut HudBatch, atlas: &HudAtlas, c: [f32; 2], r: f32, t: f32, color: u32) {
    let (x, y, w) = (c[0] - r, c[1] - r, r * 2.0);
    batch.fill(atlas, x, y, w, t, color);
    batch.fill(atlas, x, y + w - t, w, t, color);
    batch.fill(atlas, x, y + t, t, w - 2.0 * t, color);
    batch.fill(atlas, x + w - t, y + t, t, w - 2.0 * t, color);
}

/// `color` with its alpha scaled by `a`.
fn fade(color: u32, a: f32) -> u32 {
    let alpha = ((color >> 24) as f32 * a.clamp(0.0, 1.0)) as u32;
    (alpha << 24) | (color & 0x00FF_FFFF)
}

/// A D-pad cell's pitch for a half-cell of `r`: the square and a gap.
fn dpad_cell(r: f32) -> f32 {
    r * 2.0 + 2.0
}

/// The D-pad's half-cell for a pad whose whole 3 x 3 footprint is as wide as a button of radius
/// `r` (how the launcher's editor draws it): the footprint is 2 * (3 * half + 2) across.
fn dpad_half(r: f32) -> f32 {
    ((r - 2.0) / 3.0).max(3.0)
}

/// The reverse of `dpad_half`: the radius of a button as wide as the pad.
fn dpad_radius(half: f32) -> f32 {
    half * 3.0 + 2.0
}

/// The touch buttons' pixel icons, 16 x 16 (`assets/touch/icons.txt`, drawn for
/// Horizon; not taken from any game's textures).
const ICONS_SRC: &str = include_str!("../../../assets/touch/icons.txt");
const ICON_N: usize = 16;

fn icon_rows(name: &str) -> Option<&'static [u16; ICON_N]> {
    static ICONS: std::sync::OnceLock<std::collections::HashMap<&'static str, [u16; ICON_N]>> = std::sync::OnceLock::new();
    ICONS
        .get_or_init(|| {
            let mut map = std::collections::HashMap::new();
            let mut lines = ICONS_SRC.lines().filter(|l| !l.starts_with("# "));
            while let Some(head) = lines.next() {
                let Some(name) = head.strip_prefix("= ") else { continue };
                let mut rows = [0u16; ICON_N];
                for row in rows.iter_mut() {
                    let line = lines.next().unwrap_or("");
                    for (x, b) in line.bytes().take(ICON_N).enumerate() {
                        if b == b'#' {
                            *row |= 1 << x;
                        }
                    }
                }
                map.insert(name.trim(), rows);
            }
            map
        })
        .get(name)
}

/// Icon `name` turned a quarter `turns` times clockwise, drawn about `size` wide at
/// `c` on whole screen pixels, so it scales nearest-neighbour and stays sharp.
fn pixels(batch: &mut HudBatch, atlas: &HudAtlas, name: &str, turns: u8, c: [f32; 2], size: f32, color: u32) {
    let Some(rows) = icon_rows(name) else { return };
    // Whole screen pixels per icon pixel.
    let k = batch.scale.max(1.0);
    let px = (size * k / ICON_N as f32).round().max(1.0) / k;
    let x0 = ((c[0] - px * ICON_N as f32 / 2.0) * k).round() / k;
    let y0 = ((c[1] - px * ICON_N as f32 / 2.0) * k).round() / k;
    for (y, row) in rows.iter().enumerate() {
        for x in 0..ICON_N {
            if row & (1 << x) == 0 {
                continue;
            }
            let (mut gx, mut gy) = (x, y);
            for _ in 0..turns % 4 {
                (gx, gy) = (ICON_N - 1 - gy, gx);
            }
            batch.fill(atlas, x0 + gx as f32 * px, y0 + gy as f32 * px, px, px, color);
        }
    }
}

/// A Bedrock-style square tile on whole pixels: a dark outline with cut corners,
/// translucent grey inside, a light top-left bevel and a darker bottom-right one.
#[allow(clippy::too_many_arguments)]
fn tile(batch: &mut HudBatch, atlas: &HudAtlas, x: f32, y: f32, w: f32, h: f32, fill: u32, hi: u32, lo: u32, edge: u32) {
    let (x, y, w, h) = (x.round(), y.round(), w.round(), h.round());
    batch.fill(atlas, x + 1.0, y, w - 2.0, 1.0, edge);
    batch.fill(atlas, x + 1.0, y + h - 1.0, w - 2.0, 1.0, edge);
    batch.fill(atlas, x, y + 1.0, 1.0, h - 2.0, edge);
    batch.fill(atlas, x + w - 1.0, y + 1.0, 1.0, h - 2.0, edge);
    batch.fill(atlas, x + 1.0, y + 1.0, w - 2.0, h - 2.0, fill);
    batch.fill(atlas, x + 1.0, y + 1.0, w - 2.0, 1.0, hi);
    batch.fill(atlas, x + 1.0, y + 2.0, 1.0, h - 3.0, hi);
    batch.fill(atlas, x + 2.0, y + h - 2.0, w - 3.0, 1.0, lo);
    batch.fill(atlas, x + w - 2.0, y + 2.0, 1.0, h - 4.0, lo);
}

/// A Bedrock-style square button of half-size `r` at `c`.
fn square(batch: &mut HudBatch, atlas: &HudAtlas, c: [f32; 2], r: f32, down: bool, a: f32) {
    let r = r.round();
    let fill = if down { rgba(214, 214, 214, 200) } else { rgba(160, 160, 160, 130) };
    let hi = rgba(255, 255, 255, if down { 120 } else { 95 });
    let lo = rgba(40, 40, 40, if down { 60 } else { 90 });
    // Pressed: the bevel flips, as a key pushed in.
    let (hi, lo) = if down { (lo, hi) } else { (hi, lo) };
    let edge = fade(rgba(20, 20, 20, 215), a);
    tile(batch, atlas, c[0] - r, c[1] - r, r * 2.0, r * 2.0, fade(fill, a), fade(hi, a), fade(lo, a), edge);
}

/// Side of the inventory Shift button sprite, in GUI pixels (1 sprite pixel = 1 GUI pixel).
const SHIFT_SPRITE: usize = 20;

/// The inventory Shift button: a clean Minecraft-style square with a chunky up arrow.
/// '.' face, '#' black border, '+', '=' light bevel, '-', '_' dark bevel,
/// 'W' white arrow, 'o' arrow outline, 'Y' warm arrow while held, ' ' transparent corner.
const SHIFT_UP: [&str; SHIFT_SPRITE] = [
    " ################## ",
    "##++++++++++++++++##",
    "#++==============-_#",
    "#+=.....oooo.....-_#",
    "#+=....ooWWoo....-_#",
    "#+=...ooWWWWoo...-_#",
    "#+=..ooWWWWWWoo..-_#",
    "#+=.ooWWWWWWWWoo.-_#",
    "#+=ooWWWWWWWWWWoo-_#",
    "#+=oWWWWWWWWWWWWo-_#",
    "#+=ooooWWWWWWoooo-_#",
    "#+=...oWWWWWWo...-_#",
    "#+=...oWWWWWWo...-_#",
    "#+=...oWWWWWWo...-_#",
    "#+=...oooooooo...-_#",
    "#+=..............-_#",
    "#+=..............-_#",
    "#+---------------__#",
    "##________________##",
    " ################## ",
];

/// The same button held down: the bevel inverted, a darker face, the arrow pushed in
/// and tinted warm.
const SHIFT_HELD: [&str; SHIFT_SPRITE] = [
    " ################## ",
    "##________________##",
    "#__--------------+=#",
    "#_-,,,,,,,,,,,,,,+=#",
    "#_-,,,,,,oooo,,,,+=#",
    "#_-,,,,,ooYYoo,,,+=#",
    "#_-,,,,ooYYYYoo,,+=#",
    "#_-,,,ooYYYYYYoo,+=#",
    "#_-,,ooYYYYYYYYoo+=#",
    "#_-,ooYYYYYYYYYYoo=#",
    "#_-,oYYYYYYYYYYYYo=#",
    "#_-,ooooYYYYYYoooo=#",
    "#_-,,,,oYYYYYYo,,+=#",
    "#_-,,,,oYYYYYYo,,+=#",
    "#_-,,,,oYYYYYYo,,+=#",
    "#_-,,,,oooooooo,,+=#",
    "#_-,,,,,,,,,,,,,,+=#",
    "#_-+++++++++++++++,#",
    "##================##",
    " ################## ",
];

/// Draws the inventory Shift button with its top left at (x, y).
fn draw_shift_button(batch: &mut HudBatch, atlas: &HudAtlas, x: f32, y: f32, held: bool) {
    let rows = if held { &SHIFT_HELD } else { &SHIFT_UP };
    let (x, y) = (x.round(), y.round());
    for (ry, row) in rows.iter().enumerate() {
        let bytes = row.as_bytes();
        let mut rx = 0;
        while rx < SHIFT_SPRITE {
            let ch = bytes[rx];
            // Runs of one colour become one fill.
            let mut end = rx + 1;
            while end < SHIFT_SPRITE && bytes[end] == ch {
                end += 1;
            }
            let color = match ch {
                b'#' => Some(rgba(0, 0, 0, 255)),
                b'.' => Some(rgba(0x8B, 0x8B, 0x8B, 255)),
                b',' => Some(rgba(0x6F, 0x6F, 0x6F, 255)),
                b'+' => Some(rgba(0xE0, 0xE0, 0xE0, 255)),
                b'=' => Some(rgba(0xC6, 0xC6, 0xC6, 255)),
                b'-' => Some(rgba(0x55, 0x55, 0x55, 255)),
                b'_' => Some(rgba(0x4A, 0x4A, 0x4A, 255)),
                b'W' => Some(rgba(255, 255, 255, 255)),
                b'o' => Some(rgba(0x2B, 0x2B, 0x2B, 255)),
                b'Y' => Some(rgba(255, 255, 0xA0, 255)),
                _ => None,
            };
            if let Some(color) = color {
                batch.fill(atlas, x + rx as f32, y + ry as f32, (end - rx) as f32, 1.0, color);
            }
            rx = end;
        }
    }
}

/// The launcher's texture of a control, if the atlas has it (`horizon/touch/<name>`).
fn tex(atlas: &HudAtlas, name: &str) -> Option<String> {
    for n in [name, "blank", "custom"] {
        if n.is_empty() { continue; }
        let key = format!("horizon/touch/{n}");
        if atlas.sprites.contains_key(&key) {
            return Some(key);
        }
    }
    None
}

/// A control texture filling the square of radius `r` at `c`; held buttons are drawn darker.
fn textured(batch: &mut HudBatch, atlas: &HudAtlas, key: &str, c: [f32; 2], r: f32, down: bool, a: f32) {
    let r = r.round();
    let color = if down { 0xFFB4_B4B4 } else { 0xFFFF_FFFF };
    batch.sprite_scaled(atlas, key, (c[0] - r).round(), (c[1] - r).round(), r * 2.0, r * 2.0, fade(color, a));
}

/// What a Drop press does. The button follows `key.drop` (D-pad down by default).
/// East is not drop, so holding it threw nothing.
enum DropPress {
    Pad(Button),
    /// Drop is unbound: throw the held item directly.
    Direct,
}

fn drop_touch_button(binding: Option<Button>) -> DropPress {
    match binding {
        Some(button) => DropPress::Pad(button),
        None => DropPress::Direct,
    }
}

/// The launcher's own texture name (touch_skin/<name>.png), if it wrote one. Unlike
/// tex it does not fall back to the blank tile.
fn skin_tex(atlas: &HudAtlas, name: &str) -> Option<String> {
    let key = format!("horizon/touch/{name}");
    atlas.sprites.contains_key(&key).then_some(key)
}

/// The launcher texture name of a control.
fn control_tex(id: Id) -> Option<&'static str> {
    Some(match id {
        Id::Jump => "jump",
        Id::Sneak => "sneak",
        Id::Sprint => "sprint",
        Id::Attack => "attack",
        Id::Use => "use",
        Id::Pause => "pause",
        Id::Chat | Id::Keyboard => "chat",
        Id::Inventory => "inventory",
        Id::F1 => "F1",
        Id::F2 => "F2",
        Id::F3 => "F3",
        Id::F5 => "F5",
        Id::Edit => "gear",
        Id::More => "menu",
        Id::Drop => "drop",
        _ => return None,
    })
}

/// The dark pixel colour of icons on the grey tiles.
const INK: u32 = 0xF0_1E_1E_1E;

/// The pixel icon of a control on a square button, if it has one.
fn square_icon(id: Id) -> Option<&'static str> {
    Some(match id {
        Id::Jump => "jump",
        Id::Sneak => "sneak",
        Id::Pause => "pause",
        Id::Chat | Id::Keyboard => "chat",
        Id::Inventory => "dots",
        Id::Attack => "sword",
        Id::Sprint => "sprint",
        Id::AimToggle => "crosshair",
        Id::Mount => "mount",
        Id::Drop => "drop",
        _ => return None,
    })
}

/// A line `t` wide from `a` to `b`.
fn line(batch: &mut HudBatch, atlas: &HudAtlas, a: [f32; 2], b: [f32; 2], t: f32, color: u32) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = dx.hypot(dy).max(0.001);
    let (nx, ny) = (-dy / len * t / 2.0, dx / len * t / 2.0);
    batch.fill_quad(
        atlas,
        [[a[0] + nx, a[1] + ny], [b[0] + nx, b[1] + ny], [b[0] - nx, b[1] - ny], [a[0] - nx, a[1] - ny]],
        color,
    );
}

/// The icon of a control, drawn in a circle of radius `r` at `c`.
fn icon(batch: &mut HudBatch, atlas: &HudAtlas, id: Id, c: [f32; 2], r: f32, color: u32) {
    let s = r * 0.5;
    let (x, y) = (c[0], c[1]);
    let text = |batch: &mut HudBatch, label: &str| {
        let tw = HudBatch::text_width(atlas, label);
        batch.text(atlas, label, (x - tw / 2.0).round(), (y - 3.5).round(), color, true);
    };
    match id {
        Id::Stick | Id::Dpad => {}
        Id::AimToggle => {
            line(batch, atlas, [x, y - s], [x, y + s], 1.0, color);
            line(batch, atlas, [x - s, y], [x + s, y], 1.0, color);
        }
        Id::Mount => batch.fill(atlas, x - s * 0.8, y - s * 0.2, s * 1.6, s * 0.6, color),
        Id::F8 => text(batch, "F8"),
        Id::Jump => batch.fill_quad(atlas, [[x, y - s], [x + s, y + s * 0.6], [x - s, y + s * 0.6], [x, y - s]], color),
        Id::Sneak => {
            batch.fill_quad(atlas, [[x - s, y - s * 0.7], [x + s, y - s * 0.7], [x, y + s * 0.5], [x, y + s * 0.5]], color);
            batch.fill(atlas, x - s, y + s * 0.65, s * 2.0, (s * 0.25).max(1.0), color);
        }
        Id::Sprint => {
            // Two chevrons pointing forward (up): speed.
            let t = (s * 0.3).max(1.2);
            for dy in [-0.45, 0.35] {
                let yy = y + s * dy;
                line(batch, atlas, [x - s * 0.7, yy + s * 0.45], [x, yy - s * 0.25], t, color);
                line(batch, atlas, [x, yy - s * 0.25], [x + s * 0.7, yy + s * 0.45], t, color);
            }
        }
        Id::Attack => {
            // A sword, point up and to the right.
            line(batch, atlas, [x - s * 0.6, y + s * 0.6], [x + s, y - s], (s * 0.35).max(1.5), color);
            line(batch, atlas, [x - s * 0.9, y + s * 0.1], [x - s * 0.1, y + s * 0.9], (s * 0.3).max(1.2), color);
            line(batch, atlas, [x - s * 0.6, y + s * 0.6], [x - s, y + s], (s * 0.3).max(1.2), color);
        }
        Id::Use => {
            // A hand: palm and fingers.
            batch.fill(atlas, x - s * 0.6, y - s * 0.1, s * 1.2, s * 0.9, color);
            for i in 0..4 {
                let fx = x - s * 0.6 + i as f32 * s * 0.32;
                batch.fill(atlas, fx, y - s * 0.85, s * 0.24, s * 0.8, color);
            }
        }
        Id::Pause => {
            batch.fill(atlas, x - s * 0.55, y - s * 0.6, s * 0.4, s * 1.2, color);
            batch.fill(atlas, x + s * 0.15, y - s * 0.6, s * 0.4, s * 1.2, color);
        }
        Id::Chat => {
            batch.fill(atlas, x - s * 0.8, y - s * 0.6, s * 1.6, s * 1.0, color);
            batch.fill_quad(atlas, [[x - s * 0.5, y + s * 0.4], [x, y + s * 0.4], [x - s * 0.6, y + s * 0.9], [x - s * 0.6, y + s * 0.9]], color);
        }
        Id::Keyboard => {
            for row in 0..3 {
                for col in 0..(if row == 2 { 1 } else { 4 }) {
                    let (kw, kx) = if row == 2 { (s * 1.4, x - s * 0.7) } else { (s * 0.3, x - s * 0.85 + col as f32 * s * 0.45) };
                    batch.fill(atlas, kx, y - s * 0.7 + row as f32 * s * 0.5, kw, s * 0.3, color);
                }
            }
        }
        Id::Inventory => {
            for i in -1..=1 {
                disc(batch, atlas, [x + i as f32 * s * 0.6, y], (s * 0.2).max(0.8), color);
            }
        }
        Id::Drop => {
            batch.fill(atlas, x - s * 0.15, y - s * 0.8, s * 0.3, s * 0.8, color);
            batch.fill_quad(atlas, [[x - s * 0.55, y], [x + s * 0.55, y], [x, y + s * 0.7], [x, y + s * 0.7]], color);
        }
        Id::F1 => text(batch, "F1"),
        Id::F2 => text(batch, "F2"),
        Id::F3 => text(batch, "F3"),
        Id::F5 => text(batch, "F5"),
        Id::Edit => {
            outline(batch, atlas, c, s * 0.75, (s * 0.35).max(1.0), color);
            for i in 0..6 {
                let a = i as f32 / 6.0 * std::f32::consts::TAU;
                let (co, si) = (a.cos(), a.sin());
                line(batch, atlas, [x + co * s * 0.6, y + si * s * 0.6], [x + co * s * 1.05, y + si * s * 1.05], (s * 0.35).max(1.0), color);
            }
        }
          Id::More => {
            for i in -1..=1 {
                batch.fill(atlas, x + i as f32 * s * 0.55 - s * 0.15, y - s * 0.15, s * 0.3, s * 0.3, color);
            }
        }
    }
}


impl Game<'_> {
    fn touch_gui(&self) -> Option<(Gui, f32)> {
        let m = self.pointer_metrics()?;
        Some((Gui { w: m.width, h: m.height }, m.scale))
    }

    /// Screens that are lists (options, video settings, world options, chat, stats, friends,
    /// the title screen's): a finger drawn up or down scrolls them. Inventories keep dragging
    /// items.
    fn touch_swipe_scrolls(&self) -> bool {
        use super::Screen;
        self.player.is_none()
            || matches!(
                self.screen,
                Screen::Options
                    | Screen::Paused
                    | Screen::Chat
                    | Screen::Stats
                    | Screen::WorldOptions
                    | Screen::Friends
                    | Screen::Social
                    | Screen::ServerLinks
                    | Screen::DebugOptions
            )
    }

    /// A scrolling finger now at height `y`: whole wheel notches for what it moved, the content
    /// following the finger (down the screen scrolls up).
    fn touch_scroll(&mut self, id: u64, device_id: DeviceId, y: f64, scale: f32, send: &dyn Fn(&mut Self, WindowEvent)) {
        let Some(Finger::Scroll(last, rest)) = self.touch.fingers.get(&id).copied() else {
            return;
        };
        let lines = rest + (y - last) / (SCROLL_PX * f64::from(scale));
        let whole = lines.trunc();
        if whole != 0.0 {
            send(self, WindowEvent::MouseWheel { device_id, delta: MouseScrollDelta::LineDelta(0.0, whole as f32), phase: TouchPhase::Moved });
        }
        self.touch.fingers.insert(id, Finger::Scroll(y, lines - whole));
    }

    fn touch_controls_shown(&self) -> bool {
        cfg!(target_os = "android") && self.player.is_some() && !self.pad_in_menu() && !self.touch.hardware
    }

    /// The inventory, a container or the creative inventory is open on a touch screen:
    /// show the hold-to-Shift button.
    fn touch_shift_shown(&self) -> bool {
        cfg!(target_os = "android")
            && self.player.is_some()
            && self.title.is_none()
            && matches!(self.screen, super::Screen::Inventory | super::Screen::Creative)
    }

    /// The left edge and bottom of what the open screen draws, in GUI pixels:
    /// the creative panel with its bottom tab row, or the inventory/container
    /// window, or the open recipe book beside it when that reaches further left.
    fn touch_shift_anchor(&self, gui: &Gui) -> (f32, f32) {
        if self.screen == super::Screen::Creative {
            let android = cfg!(target_os = "android");
            let (overlay_right, overlay_bottom) = if android {
                let bottom = crate::perf_overlay::box_bottom(self.settings.horizon.overlay);
                let right = if bottom > 0.0 {
                    crate::perf_overlay::BOX_MARGIN + 140.0
                } else {
                    0.0
                };
                (right, bottom)
            } else {
                (0.0, 0.0)
            };
            let l = horizon_client::creative::layout_on_screen(
                gui.w,
                gui.h,
                overlay_right,
                overlay_bottom,
                self.creative_screen.pages() > 1,
                android,
            );
            let bottom = l.oy
                + (horizon_client::creative::Creative::HEIGHT + horizon_client::creative::TAB_OVERHANG)
                    * l.scale;
            return (l.ox, bottom);
        }
        if let Some(batch) = self.batch_for_size()
            && (batch.width - gui.w).abs() < 0.01
            && (batch.height - gui.h).abs() < 0.01
        {
            let image = self.container_image_parts(&batch);
            let mut left = image[0];
            if let Some(book) = self.recipe_book_rect(&batch) {
                // The book's category tabs stick out 30 px left of its panel.
                left = left.min(book[0] - 32.0);
            }
            return (left, image[1] + image[3]);
        }
        // No renderer size at hand: the same arithmetic without the mods' room.
        let width = self.native_screen_width().unwrap_or(176.0);
        let height = self.screen_height();
        let left =
            ((gui.w - width) / 2.0).trunc() + self.recipe_book_shift(gui.w) + self.left_pos_shift();
        let top = ((gui.h - height) / 2.0).trunc();
        (left, top + height)
    }

    /// The Shift button's square on the open screen.
    fn touch_shift_button(&self, gui: &Gui) -> [f32; 4] {
        let (left, bottom) = self.touch_shift_anchor(gui);
        gui.shift_button_at(left, bottom)
    }

    /// Whether a finger going down at p takes hold of the Shift button.
    fn touch_shift_hit(&self, gui: &Gui, p: [f32; 2]) -> bool {
        gui.shift_button_hit_at(self.touch_shift_button(gui), p)
    }

    /// Keeps the held touch Shift in the live modifier state while the inventory, a
    /// container or the creative inventory is open, and drops it once that screen closes.
    fn touch_shift_sync(&mut self) {
        if !cfg!(target_os = "android") {
            return;
        }
        if self.touch_shift_shown() {
            if self.touch.shift_hold.is_some() {
                self.modifiers |= winit::keyboard::ModifiersState::SHIFT;
            }
        } else if self.touch.shift_hold.is_some() {
            self.touch.shift_hold = None;
            self.modifiers.remove(winit::keyboard::ModifiersState::SHIFT);
        }
    }

    /// The finger holding the Shift button lifted (or was cancelled): Shift goes up.
    fn touch_shift_release(&mut self, id: u64) {
        if self.touch.shift_hold == Some(id) {
            self.touch.shift_hold = None;
            self.modifiers.remove(winit::keyboard::ModifiersState::SHIFT);
        }
    }

    /// Over a screen in the world (inventory, containers, pause, chat...):
    /// a close button, as Escape.
    fn touch_close_shown(&self) -> bool {
        cfg!(target_os = "android")
            && self.player.is_some()
            && self.title.is_none()
            && self.pad_in_menu()
            && self.screen != super::Screen::Creative
            && !self.touch_text_focused()
    }

    /// Whether the pointer (where a tap just went down) is inside a text field's box.
    fn touch_tap_on_field(&self) -> bool {
        let targets = self.pad_visible_targets();
        let cursor = self.cursor.pixel();
        if super::pad_menu::field_at(&targets, cursor) {
            return true;
        }
        self.sign_edit.is_some()
            && !targets.iter().any(|t| {
                let [x, y, w, h] = t.rect;
                t.kind == horizon_client::widgets::Kind::Button
                    && (x..x + w).contains(&cursor.0)
                    && (y..y + h).contains(&cursor.1)
            })
    }

    /// A text box has focus (the soft keyboard is wanted).

    fn touch_text_focused(&self) -> bool {
        use super::Screen;
        matches!(self.screen, Screen::Chat | Screen::CommandBlock)
            || self.sign_edit.is_some()
            || self.book.is_some()
            || (self.screen == Screen::Creative && self.creative_screen.tab().search && !self.creative_screen.osk_closed)
            || self.recipe_search_focused()
            || self.station_typing()
            || self.pad_typing()
    }

    /// Escape: closes a screen, or pauses (the controller's Start, tapped).
    pub(super) fn touch_back(&mut self) {
        if self.touch.capture_key {
            self.touch_capture_cancel();
            return;
        }
        if self.touch.quick_menu {
            self.touch.quick_menu = false;
            return;
        }
        if self.touch.editing {
            self.touch.editing = false;
            self.touch.selected = None;
            return;
        }
        self.pad.injected.set(Button::Start, true);
        self.pad.taps.push(Button::Start);
    }

    /// Every finger lifted at once (the app went to the background): nothing stays held.
    pub(super) fn touch_release_all(&mut self) {
        let held: Vec<usize> = self.touch.fingers.values().filter_map(|f| if let Finger::Custom(i) = f { Some(*i) } else { None }).collect();
        for i in held {
            self.touch_custom(i, false);
        }
        self.touch.fingers.clear();
        if self.touch.shift_hold.take().is_some() {
            self.modifiers.remove(winit::keyboard::ModifiersState::SHIFT);
        }
        self.touch.knob = [0.0, 0.0];
        self.touch.stick_base = None;
        self.touch.dpad = None;
        self.touch.aim_at = None;
        self.touch.trigger_release = [0; 2];
        self.touch.sprinting = false;
        let sneaking = self.touch.sneaking;
        self.pad.injected = Default::default();
        self.pad.injected.set(Button::RightStick, sneaking);
    }

    /// The controls over the HUD, while playing.
    pub(super) fn draw_touch_controls(&self, batch: &mut HudBatch) {
        let gui = Gui { w: batch.width, h: batch.height };
        let atlas = &self.gui.atlas;
        if self.touch_shift_shown() {
            let [x, y, _, _] = self.touch_shift_button(&gui);
            draw_shift_button(batch, atlas, x, y, self.touch.shift_hold.is_some());
        }
        if self.touch_close_shown() {
            let (c, r) = gui.close();
            // The same red X as on the creative screen, on every screen.
            let (x, y, s) = ((c[0] - r).round(), (c[1] - r).round(), (r * 2.0).round());
            batch.sprite_scaled(atlas, "horizon/creative/search_clear", x, y, s, s, u32::MAX);
        }
        if !self.touch_controls_shown() {
            return;
        }
        let t = &self.touch;
        for (i, b) in t.buttons.iter().enumerate() {
            if b.in_more && !t.more_open && !t.editing {
                continue;
            }
            let (c, r) = gui.custom(b);
            let down = t.fingers.values().any(|f| matches!(f, Finger::Custom(j) if *j == i));
            let key = if b.sprite.is_empty() { None } else { tex(atlas, &b.sprite) };
            match &key {
                Some(key) => textured(batch, atlas, key, c, r, down, t.layout.opacity),
                None => square(batch, atlas, c, r, down, t.layout.opacity),
            }
            if t.editing && t.selected_button == Some(i) {
                outline(batch, atlas, c, r + 1.0, 1.0, 0xFFFF_FF55);
            }
            // A texture of its own says what it is; a blank (custom) one carries its label.
            if key.is_none() || b.sprite == "custom" || b.sprite == "blank" {
                let tw = HudBatch::text_width(atlas, &b.label);
                batch.text(atlas, &b.label, (c[0] - tw / 2.0).round(), (c[1] - 3.5).round(), fade(0xFFFF_FFFF, t.layout.opacity), true);
            }
        }
        let layout = &t.layout;
        let editing = false; // in-game drag editor is gone; hidden controls stay hidden
        if t.quick_menu {
            batch.fill(atlas, 0.0, 0.0, gui.w, gui.h, rgba(0, 0, 0, 90));
        }
        for id in IDS {
            let spec = layout.spec(id);
            if !spec.visible && !editing {
                continue;
            }
            // With the D-pad the centre cell is sneak, so the separate sneak button is not drawn.
            if id == Id::Sneak && layout.spec(Id::Dpad).visible {
                continue;
            }
            if spec.in_more && !t.more_open && !editing {
                continue;
            }
            let mut a = layout.opacity * spec.opacity;
            if !spec.visible {
                a *= 0.35;
            }
            let (c, r) = gui.place(layout, id);
            let c = if id == Id::Stick { t.stick_base.unwrap_or(c) } else { c };
            let squared = layout.preset != Preset::Standard;
            if id == Id::Dpad {
                let cell = dpad_cell(r);
                let held = t.dpad;
                let forward = held.is_some_and(|d| d[1] == 1);
                for (cx, cy) in [(0i8, 1i8), (0, -1), (-1, 0), (1, 0), (0, 0), (-1, 1), (1, 1)] {
                    // The forward diagonals only while forward is held, as on Bedrock.
                    if cy == 1 && cx != 0 && !forward {
                        continue;
                    }
                    let at = [c[0] + f32::from(cx) * cell, c[1] - f32::from(cy) * cell];
                    let down = if (cx, cy) == (0, 0) { t.sneaking } else { held == Some([cx, cy]) };
                    let cell_tex = match (cx, cy) {
                        (0, 0) => tex(atlas, "sneak"),
                        (0, 1) => tex(atlas, "up"),
                        (1, 0) => tex(atlas, "right"),
                        (0, -1) => tex(atlas, "down"),
                        (-1, 0) => tex(atlas, "left"),
                        // The launcher's diagonal in the layout's style, if it wrote one.
                        (-1, 1) => skin_tex(atlas, "up_left"),
                        _ => skin_tex(atlas, "up_right"),
                    };
                    if let Some(key) = cell_tex {
                        textured(batch, atlas, &key, at, r, down, a);
                        continue;
                    }
                    square(batch, atlas, at, r, down, a);
                    let ink = fade(INK, a);
                    match (cx, cy) {
                        (0, 0) => pixels(batch, atlas, "sneak", 0, at, r * 1.2, ink),
                        (0, 1) => pixels(batch, atlas, "arrow_up", 0, at, r * 1.2, ink),
                        (1, 0) => pixels(batch, atlas, "arrow_up", 1, at, r * 1.2, ink),
                        (0, -1) => pixels(batch, atlas, "arrow_up", 2, at, r * 1.2, ink),
                        (-1, 0) => pixels(batch, atlas, "arrow_up", 3, at, r * 1.2, ink),
                        (-1, 1) => pixels(batch, atlas, "arrow_up_left", 0, at, r * 1.2, ink),
                        _ => pixels(batch, atlas, "arrow_up_left", 1, at, r * 1.2, ink),
                    }
                }
            } else if id == Id::Stick && squared && tex(atlas, "joystick").is_some() && tex(atlas, "knob").is_some() {
                // The launcher's joystick: its base and a knob riding on it.
                textured(batch, atlas, "horizon/touch/joystick", c, r, false, a);
                let k = t.knob;
                let knob = [(c[0] + k[0] * r * 0.45).round(), (c[1] - k[1] * r * 0.45).round()];
                let held = t.fingers.values().any(|f| matches!(f, Finger::Stick));
                textured(batch, atlas, "horizon/touch/knob", knob, (r * 0.5).round(), held, a);
            } else if id == Id::Stick && squared {
                // A square base with a square knob.
                square(batch, atlas, c, r, false, a * 0.8);
                // A sunken well the knob travels in.
                let w = (r * 0.78).round();
                let well = [rgba(60, 60, 60, 70), rgba(0, 0, 0, 70), rgba(255, 255, 255, 60), rgba(20, 20, 20, 120)].map(|v| fade(v, a));
                tile(batch, atlas, c[0] - w, c[1] - w, w * 2.0, w * 2.0, well[0], well[1], well[2], well[3]);
                let k = t.knob;
                let knob = [(c[0] + k[0] * r * 0.4).round(), (c[1] - k[1] * r * 0.4).round()];
                let held = t.fingers.values().any(|f| matches!(f, Finger::Stick));
                let kr = (r * 0.38).round();
                square(batch, atlas, knob, kr, held, a);
                // Grip: three short ridges.
                let g = (kr * 0.25).round().max(1.0);
                for i in -1..=1 {
                    let y = (knob[1] + i as f32 * g * 2.0 - g / 2.0).round();
                    batch.fill(atlas, (knob[0] - kr * 0.5).round(), y, kr, g, fade(rgba(30, 30, 30, 120), a));
                }
            } else if squared {
                let down = match id {
                    Id::Sneak => t.sneaking,
                    Id::Sprint => t.sprinting,
                    Id::Jump => self.pad.injected.held(Button::South),
                    Id::Attack => self.pad.injected.triggers[1] > 0.5,
                    Id::AimToggle => layout.aim == Aim::Crosshair,
                    _ => false,
                };
                if let Some(key) = control_tex(id).and_then(|n| tex(atlas, n)) {
                    textured(batch, atlas, &key, c, r, down, a);
                    if editing && t.selected == Some(id) {
                        outline(batch, atlas, c, r + 2.0, 1.5, rgba(255, 220, 60, 255));
                    }
                    continue;
                }
                square(batch, atlas, c, r, down, a);
                let ink = fade(INK, a);
                match square_icon(id) {
                    Some(rows) => pixels(batch, atlas, rows, 0, c, r * 1.2, ink),
                    None => icon(batch, atlas, id, c, r, ink),
                }
            } else if id == Id::Stick {
                disc(batch, atlas, c, r, fade(rgba(0, 0, 0, 80), a));
                outline(batch, atlas, c, r, 1.5, fade(rgba(255, 255, 255, 130), a));
                let k = t.knob;
                let knob = [c[0] + k[0] * r * 0.6, c[1] - k[1] * r * 0.6];
                let held = t.fingers.values().any(|f| matches!(f, Finger::Stick));
                disc(batch, atlas, knob, r * 0.4, fade(rgba(255, 255, 255, if held { 190 } else { 130 }), a));
            } else {
                let down = match id {
                    Id::Sneak => t.sneaking,
                    Id::Sprint => t.sprinting,
                    Id::Jump => self.pad.injected.held(Button::South),
                    Id::Attack => self.pad.injected.triggers[1] > 0.5,
                    Id::Use => self.pad.injected.triggers[0] > 0.5,
                    _ => false,
                };
                disc(batch, atlas, c, r, fade(rgba(0, 0, 0, if down { 160 } else { 95 }), a));
                outline(batch, atlas, c, r, 1.0, fade(rgba(255, 255, 255, 150), a));
                icon(batch, atlas, id, c, r, fade(0xF0FF_FFFF, a));
            }
            if editing && t.selected == Some(id) {
                outline(batch, atlas, c, r + 2.0, 1.5, rgba(255, 220, 60, 255));
            }
        }
        if t.quick_menu {
            let title = format!(
                "Layout  |  opacity {:.0}%  |  Editor: move and add buttons",
                layout.opacity * 100.0
            );
            let y = (gui.h * 0.18).floor() - 12.0;
            let tw = HudBatch::text_width(atlas, &title);
            batch.text(atlas, &title, ((gui.w - tw) / 2.0).floor(), y, 0xFFFF_FFFF, true);
            let kind = compact_kind(layout);
            for (action, label, r) in gui.quick_panel() {
                let current = matches!(
                    (action, kind),
                    (QuickAction::Joystick, "modern")
                        | (QuickAction::Dpad, "classic")
                        | (QuickAction::Pvp, "pvp")
                );
                let fill = if current { rgba(40, 110, 48, 230) } else { rgba(30, 30, 30, 220) };
                batch.fill(atlas, r[0], r[1], r[2], r[3], fill);
                batch.fill(atlas, r[0], r[1] + r[3] - 1.0, r[2], 1.0, rgba(255, 255, 255, 120));
                let tw = HudBatch::text_width(atlas, label);
                batch.text(atlas, label, (r[0] + (r[2] - tw) / 2.0).floor(), r[1] + 4.0, 0xFFFF_FFFF, true);
            }
        }
    }

    /// Once per loop iteration, before the pads are read: tapped triggers
    /// let go, a finger held still starts breaking, the soft keyboard follows
    /// text focus and its text goes to the focused field.
    pub(super) fn touch_frame(&mut self) {
        if cfg!(target_os = "android")
            && self.touch.fingers.is_empty()
            && self.touch.files_checked.elapsed().as_millis() >= 1000
        {
            self.touch.files_checked = Instant::now();
            let stamp = layout_stamp();
            if stamp != self.touch.files_stamp {
                self.touch.files_stamp = stamp;
                self.touch.layout = TouchLayout::load();
                self.touch.buttons = load_buttons();
                self.touch.selected = None;
                self.touch.selected_button = None;
            }
        }
        for i in 0..2 {
            if self.touch.trigger_release[i] > 0 {
                self.touch.trigger_release[i] -= 1;
                if self.touch.trigger_release[i] == 0 {
                    self.pad.injected.triggers[i] = 0.0;
                }
            }
        }
        if self.touch.unsneak_frames > 0 {
            self.touch.unsneak_frames -= 1;
            if self.touch.unsneak_frames == 0 {
                self.pad.injected.set(Button::RightStick, self.touch.sneaking);
            }
        }
        let touch_aim = false;
        let mut attack = false;
        let mut held = [false; 2];
        let mut aim_start = None;
        let hold_uses = self.touch_hold_uses();
        for finger in self.touch.fingers.values_mut() {
            if let Finger::Look { since, moved, attacking, start, uses, .. } = finger
                && !*moved
                && !*attacking
                && since.elapsed().as_millis() >= HOLD_MS
            {
                *attacking = true;
                *uses = hold_uses;
                aim_start = Some(*start);
            }
            match finger {
                Finger::Look { attacking: true, uses: true, .. } => held[0] = true,
                Finger::Look { attacking: true, .. } => attack = true,
                Finger::Trigger { i, .. } => held[*i] = true,
                _ => {}
            }
        }
        held[1] |= attack;
        if touch_aim && let Some(start) = aim_start {
            self.touch.aim_at = self.touch_ndc(start);
        }
        if !attack && self.touch.aim_at.is_some() {
            if self.touch.aim_frames > 0 {
                self.touch.aim_frames -= 1;
            } else {
                self.touch.aim_at = None;
            }
        }
        if !touch_aim {
            self.touch.aim_at = None;
        }
        // Like vanilla, sprint ends when the player stops moving: here when
        // the joystick is let go.
        if self.touch.sprinting && !self.touch.fingers.values().any(|f| matches!(f, Finger::Stick | Finger::Dpad)) {
            self.touch.sprinting = false;
            self.pad.injected.set(Button::LeftStick, false);
        }
        for i in 0..2 {
            if self.touch.trigger_release[i] == 0 {
                self.pad.injected.triggers[i] = if held[i] { 1.0 } else { 0.0 };
            }
        }
        #[cfg(target_os = "android")]
        self.touch_ime();
    }

    #[cfg(target_os = "android")]
    fn touch_ime(&mut self) {
        use super::android_ime::{self, ImeInput};
        let focused = self.touch_text_focused()
            || (self.screen == super::Screen::Options && self.ui.options.wants_text())
            || (self.screen == super::Screen::WorldOptions
                && self.world_options.as_ref().and_then(|o| o.rules.as_ref()).is_some_and(|r| r.typing()))
            || (self.screen != super::Screen::Options
                && self.title.as_mut().is_some_and(|t| t.focused_field().is_some()));
        // The chat opens with the keyboard, as it always has; every other text field waits for
        // a tap with the field focused (the tap that focuses it, or one on it).
        // Only a tap inside a text field's box brings the keyboard up; a tap anywhere else puts
        // it away.
        let chat = self.screen == super::Screen::Chat;
        let tap = self.touch.ime_retap.then_some(self.touch.ime_tap_field);
        if !focused || tap == Some(false) {
            self.touch.ime_armed = false;
        } else if tap == Some(true) {
            self.touch.ime_armed = true;
        }
        // Switching to the creative search tab is opening the search: typing goes there at once.
        let search = (self.screen == super::Screen::Creative)
            .then(|| self.creative_screen.tab().search);
        if std::mem::replace(&mut self.touch.creative_search, search) == Some(false)
            && search == Some(true)
            && focused
        {
            self.touch.ime_armed = true;
        }
        let capture = self.touch.capture_key;
        let want = (focused && (chat || self.touch.ime_armed)) || capture;
        if want != self.touch.ime_shown || (want && tap == Some(true)) {
            self.touch.ime_shown = want;
            android_ime::show(want);
        }
        self.touch.ime_retap = false;
        for input in android_ime::take() {
            self.last_input = Instant::now();
            if self.touch.capture_key {
                // "+ Button": the first key typed is the new button's.
                let name = match &input {
                    ImeInput::Text(text) => text.chars().next().and_then(soft_key_name),
                    ImeInput::Backspace => Some("key.keyboard.backspace".to_owned()),
                    ImeInput::Enter => Some("key.keyboard.enter".to_owned()),
                };
                if let Some(name) = name {
                    self.touch_capture_bind(&name);
                }
                continue;
            }
            if matches!(input, ImeInput::Enter) && !chat && self.sign_edit.is_none() && self.book.is_none() {
                // Done on the keyboard: it goes away, the field keeps its text.
                self.touch.ime_armed = false;
            }
            self.pad_osk_output(match input {
                ImeInput::Text(text) => osk::Output::Text(text),
                ImeInput::Backspace => osk::Output::Backspace,
                ImeInput::Enter => osk::Output::Enter,
            });
        }
    }

    fn touch_quick(&mut self, action: QuickAction) {
        match action {
            QuickAction::Joystick => self.touch_apply_compact("modern"),
            QuickAction::Dpad => self.touch_apply_compact("classic"),
            QuickAction::Pvp => self.touch_apply_compact("pvp"),
            QuickAction::FadeDown => {
                self.touch.layout.opacity = (self.touch.layout.opacity - 0.1).max(0.1);
                self.touch.layout.save();
            }
            QuickAction::FadeUp => {
                self.touch.layout.opacity = (self.touch.layout.opacity + 0.1).min(1.0);
                self.touch.layout.save();
            }
            QuickAction::Close => self.touch.quick_menu = false,
            // The launcher's editor over the game; its Done comes back here, and the layout
            // it saved is taken on the next check (touch_frame).
            QuickAction::Editor => {
                self.touch.quick_menu = false;
                #[cfg(target_os = "android")]
                super::android_ime::open_layout_editor();
            }
        }
    }

    fn touch_apply_compact(&mut self, template: &str) {
        // Joystick / D-pad in the game only swaps the movement control of the layout the
        // launcher gave, in the same place: every other button stays where the editor put it.
        // (It used to load an old built-in layout, so the game never matched the editor.)
        if matches!(template, "modern" | "classic") {
            let dpad = template == "classic";
            let (from, to) = if dpad { (Id::Stick, Id::Dpad) } else { (Id::Dpad, Id::Stick) };
            let layout = &mut self.touch.layout;
            let src = layout.spec(from);
            if src.visible || layout.spec(to).visible {
                if src.visible {
                    // The same scale the launcher uses: a stick is 1.6 times a D-pad's half cell.
                    let size = if dpad { dpad_half(src.size.min(120.0)) } else { dpad_radius(src.size).min(120.0) };
                    layout.controls.insert(to, Spec { size: size.clamp(6.0, 120.0), visible: true, in_more: false, ..src });
                    layout.controls.insert(from, Spec { visible: false, ..src });
                }
                self.touch.more_open = false;
                layout.save();
                log::info!("Horizon touch: switched to the {} in game, layout kept", if dpad { "D-pad" } else { "joystick" });
                return;
            }
        }
        let opacity = self.touch.layout.opacity;
        self.touch.layout = TouchLayout::compact(template);
        self.touch.layout.opacity = opacity;
        self.touch.buttons = compact_buttons();
        self.touch.more_open = false;
        self.touch.layout.save();
        save_buttons(&self.touch.buttons);
    }

    #[allow(dead_code)]
    fn touch_edit(&mut self, action: EditAction) {
        match action {
            EditAction::AddButton => {
                // The player pressed it: the keyboard comes up for the key to bind.
                self.touch.capture_key = true;
                self.touch.selected = None;
                self.touch.selected_button = None;
                #[cfg(target_os = "android")]
                {
                    self.touch.ime_shown = true;
                    super::android_ime::show(true);
                }
                return;
            }
            EditAction::AddCommand => {
                self.touch_capture_cancel();
                self.touch.editing = false;
                self.open_chat_method("/button add ");
                #[cfg(target_os = "android")]
                super::android_ime::show(true);
                return;
            }
            EditAction::RemoveButton => {
                if let Some(i) = self.touch.selected_button.take()
                    && i < self.touch.buttons.len()
                {
                    self.touch.buttons.remove(i);
                    save_buttons(&self.touch.buttons);
                }
                return;
            }
            _ => {}
        }
        let t = &mut self.touch;
        if let Some(id) = t.selected
            && let Some(spec) = t.layout.controls.get_mut(&id)
        {
            if matches!(
                action,
                EditAction::SizeDown | EditAction::SizeUp | EditAction::FadeDown | EditAction::FadeUp | EditAction::Toggle
            ) {
                t.dirty = true;
            }
            match action {
                EditAction::SizeDown => spec.size = (spec.size - 1.0).max(5.0),
                EditAction::SizeUp => spec.size = (spec.size + 1.0).min(60.0),
                EditAction::FadeDown => spec.opacity = (spec.opacity - 0.1).max(0.1),
                EditAction::FadeUp => spec.opacity = (spec.opacity + 0.1).min(1.0),
                EditAction::Toggle if id != Id::Edit => spec.visible = !spec.visible,
                _ => {}
            }
        }
        match action {
            EditAction::AllFadeDown => t.layout.opacity = (t.layout.opacity - 0.1).max(0.1),
            EditAction::AllFadeUp => t.layout.opacity = (t.layout.opacity + 0.1).min(1.0),
            EditAction::Reset => {
                let keep = (t.layout.opacity, t.layout.pass_through);
                t.layout = TouchLayout::of(t.layout.preset);
                (t.layout.opacity, t.layout.pass_through) = keep;
                t.selected = None;
                t.dirty = false;
            }
            EditAction::Standard | EditAction::Bedrock | EditAction::Dpad => {
                let keep = (t.layout.opacity, t.layout.pass_through, t.layout.aim);
                t.layout = TouchLayout::of(match action {
                    EditAction::Bedrock => Preset::Bedrock,
                    EditAction::Standard => Preset::Standard,
                    _ => Preset::Dpad,
                });
                (t.layout.opacity, t.layout.pass_through, t.layout.aim) = keep;
                t.selected = None;
                t.dirty = false;
            }
            EditAction::Custom => {
                // The player's own: start from the saved one, if there is one.
                let saved = TouchLayout::load();
                if saved.preset == Preset::Custom {
                    t.layout = saved;
                } else {
                    t.layout.preset = Preset::Custom;
                }
                t.selected = None;
            }
            // With a control selected, only that one; else every button.
            EditAction::PassThrough => match t.selected {
                Some(id) => {
                    let now = t.layout.looks(Some(id));
                    if let Some(spec) = t.layout.controls.get_mut(&id) {
                        spec.look = Some(!now);
                    }
                    t.dirty = true;
                }
                None => t.layout.pass_through = !t.layout.pass_through,
            },
            EditAction::Save => {
                if t.dirty {
                    t.layout.preset = Preset::Custom;
                }
                t.dirty = false;
                t.layout.save();
                t.editing = false;
                t.selected = None;
            }
            _ => {}
        }
    }

    /// A control tapped (or held) during play.
    fn touch_press(&mut self, id: Id) -> Finger {
        let pad = |game: &mut Self, button: Button| {
            game.pad.injected.set(button, true);
            Finger::Press(button, Steady::new(game.touch.press_at), game.touch.layout.looks(game.touch.pressing))
        };
        match id {
            Id::Stick => Finger::Stick,
            Id::Dpad => Finger::Dpad,
            // Place and break act at the crosshair only.
            Id::AimToggle => Finger::Done,
            Id::More => {
                self.touch.more_open = !self.touch.more_open;
                Finger::Done
            }
            Id::Mount => {
                // Riding: get off (sneak); else use what is under the aim (a horse, a boat).
                if self.riding.is_some() {
                    self.pad.injected.set(Button::RightStick, true);
                    self.touch.unsneak_frames = 3;
                } else {
                    self.pad.injected.triggers[0] = 1.0;
                    self.touch.trigger_release[0] = 3;
                }
                Finger::Done
            }
            Id::F8 => {
                self.smooth_camera = !self.smooth_camera;
                Finger::Done
            }
            Id::Jump => pad(self, Button::South),
            Id::Sneak => {
                self.touch.sneaking = !self.touch.sneaking;
                if self.settings.controller.toggle_sneak || self.settings.toggle_crouch {
                    // Toggle mode flips on each press: one tap per change.
                    self.pad.injected.set(Button::RightStick, true);
                    self.pad.taps.push(Button::RightStick);
                } else {
                    self.pad.injected.set(Button::RightStick, self.touch.sneaking);
                }
                Finger::Done
            }
            Id::Sprint => {
                self.touch.sprinting = !self.touch.sprinting;
                self.pad.injected.set(Button::LeftStick, self.touch.sprinting);
                Finger::Done
            }
            Id::Attack | Id::Use => unreachable!("touch_event starts trigger fingers"),
            Id::Pause => pad(self, Button::Start),
            // Straight to the chat screen: the pad's chat binding (DPadUp by
            // default, DPadRight in some layouts) is not a fixed button.
            Id::Chat | Id::Keyboard => {
                self.open_chat_method("");
                #[cfg(target_os = "android")]
                super::android_ime::show(true);
                Finger::Done
            }
            Id::Inventory => pad(self, Button::North),
            // key.drop is D-pad down by default, not East. East is back in menus, so a
            // hardcoded East drew the button and threw nothing.
            Id::Drop => match drop_touch_button(self.settings.controller.binding("key.drop")) {
                DropPress::Pad(button) => pad(self, button),
                DropPress::Direct => {
                    self.drop_held(false);
                    Finger::Done
                }
            },
            Id::F1 => {
                self.toggle_hide_gui();
                Finger::Done
            }
            Id::F2 => {
                self.take_screenshot();
                Finger::Done
            }
            Id::F3 => {
                use horizon_client::debug_keys::KeyAction;
                use winit::keyboard::KeyCode;
                self.physical_keys.insert(KeyCode::F3);
                self.debug_key(KeyCode::F3, KeyAction::Press);
                self.physical_keys.remove(&KeyCode::F3);
                self.debug_key(KeyCode::F3, KeyAction::Release);
                Finger::Done
            }
            Id::F5 => {
                self.cycle_camera();
                Finger::Done
            }
            Id::Edit => {
                self.touch.quick_menu = !self.touch.quick_menu;
                self.touch.editing = false;
                self.touch.more_open = false;
                self.touch.selected = None;
                Finger::Done
            }
        }
    }

    pub(super) fn touch_event(&mut self, event_loop: &dyn EventLoopCtl, touch: Touch) {
        let Some(window) = self.window.clone() else {
            return;
        };
        let Some((gui, scale)) = self.touch_gui() else {
            return;
        };
        // Joystick, camera drag, buttons, and menu taps all count as activity
        // so the AFK frame-rate cap does not kick in while the player is touching.
        self.last_input = Instant::now();
        let pos = [touch.location.x, touch.location.y + f64::from(self.touch.title_lift)];
        let p = [(pos[0] / f64::from(scale)) as f32, (pos[1] / f64::from(scale)) as f32];
        let id = touch.id;
        let device_id = touch.device_id;
        let window_id = window.id();
        let send = |game: &mut Self, event: WindowEvent| {
            game.handle_window_event(event_loop, window_id, event, super::input_trace::InputOrigin::User);
        };
        // A finger on the screen: the touch controls come back.
        if touch.phase == TouchPhase::Started {
            self.touch.hardware = false;
        }
        if self.touch.editing && !self.touch_controls_shown() {
            self.touch.editing = false;
            self.touch_capture_cancel();
        }
        // A pointer id going down while still held here lost its up (Android reuses ids):
        // the old finger lets go first, so nothing it held stays down.
        if touch.phase == TouchPhase::Started && self.touch.fingers.contains_key(&id) {
            self.touch_event(event_loop, Touch { phase: TouchPhase::Cancelled, ..touch });
        }
        let dead = STEADY_PX * f64::from(scale);
        self.touch_shift_sync();
        match touch.phase {
            TouchPhase::Started => {
                let finger = if self.touch_shift_shown() && self.touch_shift_hit(&gui, p) {
                    if self.touch.shift_hold.is_some() {
                        // Another finger already holds it: this one does nothing.
                        Finger::Done
                    } else {
                        // Hold to Shift: down while this finger is, wherever it drifts.
                        self.touch.shift_hold = Some(id);
                        self.modifiers |= winit::keyboard::ModifiersState::SHIFT;
                        Finger::ShiftHold
                    }
                } else if self.touch_close_shown() && gui.close_hit(p) {
                    self.touch_back();
                    Finger::Done
                } else if !self.touch_controls_shown()
                    && self.touch.fingers.values().any(|f| matches!(f, Finger::Pointer | Finger::Pending(_) | Finger::Scroll(..)))
                {
                    // One finger is the mouse; a second one would click twice.
                    Finger::Done
                } else if !self.touch_controls_shown() && self.touch_swipe_scrolls() {
                    // A list screen: pressed only once it is clear what the finger does. A tap
                    // clicks where it lifts, a drag sideways holds the mouse (sliders), a drag up
                    // or down scrolls the list, the same on every screen with a list.
                    send(self, cursor(device_id, pos));
                    Finger::Pending(pos)
                } else if !self.touch_controls_shown() {
                    send(self, cursor(device_id, pos));
                    // Whether the tap lands inside a text field's box, among what the last
                    // frame drew, before the click changes the screen. A sign has no box:
                    // anywhere on it but its buttons is the field.
                    self.touch.ime_tap_field = self.touch_tap_on_field();
                    send(self, click(device_id, ElementState::Pressed));
                    // Asked on the next frame: a tap on a text field brings the keyboard up
                    // (again, after the system's back gesture hid it), any other tap hides it.
                    self.touch.ime_retap = true;
                    Finger::Pointer
                } else if self.touch.quick_menu {
                    if let Some(action) = gui.quick_panel_hit(p) {
                        self.touch_quick(action);
                    } else {
                        self.touch.quick_menu = false;
                    }
                    Finger::Done
                } else if self.touch.editing {
                    // Drag editor removed; close any leftover state.
                    self.touch.editing = false;
                    Finger::Done
                } else if let Some(i) = gui.custom_hit(&self.touch.buttons, p, self.touch.more_open, self.touch.editing) {
                    self.touch_custom(i, true);
                    Finger::Custom(i)
                } else if let Some(control) = gui.hit(&self.touch.layout, p, false, self.touch.more_open)
                    && matches!(control, Id::Attack | Id::Use)
                {
                    let i = if control == Id::Attack { 1 } else { 0 };
                    let look = self.touch.layout.looks(Some(control));
                    Finger::Trigger { i, steady: Steady::new(pos), since: Instant::now(), look }
                } else if let Some(control) = gui.hit(&self.touch.layout, p, false, self.touch.more_open) {
                    self.touch.press_at = pos;
                    self.touch.pressing = Some(control);
                    if control == Id::Dpad && gui.dpad_at(&self.touch.layout, p) == Some([0, 0]) {
                        // The centre: sneak, toggled (Bedrock).
                        self.touch_press(Id::Sneak)
                    } else {
                        let finger = self.touch_press(control);
                        match finger {
                            Finger::Stick => self.touch_stick(&gui, p),
                            Finger::Dpad => self.touch_dpad(&gui, p, true),
                            _ => {}
                        }
                        finger
                    }
                } else if let Some(slot) = gui.hotbar_slot(p) {
                    self.selected = slot;
                    Finger::Done
                } else if gui.stick_zone_hit(&self.touch.layout, p) {
                    // A floating joystick: its base appears under the finger.
                    self.touch.press_at = pos;
                    self.touch.pressing = Some(Id::Stick);
                    self.touch.stick_base = Some(p);
                    self.touch_stick(&gui, p);
                    Finger::Stick
                } else if let Some(control) = gui.move_margin_hit(&self.touch.layout, p) {
                    // Just beside the D-pad or the joystick: a thumb that slipped off them.
                    self.touch.press_at = pos;
                    self.touch.pressing = Some(control);
                    if control == Id::Dpad {
                        self.touch_dpad(&gui, p, true);
                        Finger::Dpad
                    } else {
                        self.touch_stick(&gui, p);
                        Finger::Stick
                    }
                } else if world_look(&gui, &self.touch.layout, p) {
                    Finger::Look { steady: Steady::new(pos), start: pos, since: Instant::now(), moved: false, attacking: false, uses: false }
                } else {
                    self.touch.more_open = false;
                    Finger::Done
                };
                self.touch.fingers.insert(id, finger);
            }
            TouchPhase::Moved => match self.touch.fingers.get(&id).copied() {
                Some(Finger::Pointer) => send(self, cursor(device_id, pos)),
                Some(Finger::Pending(start)) => {
                    let (dx, dy) = (pos[0] - start[0], pos[1] - start[1]);
                    if dx.hypot(dy) > SWIPE_PX * f64::from(scale) {
                        if dy.abs() > dx.abs() {
                            self.touch.fingers.insert(id, Finger::Scroll(start[1], 0.0));
                            self.touch_scroll(id, device_id, pos[1], scale, &send);
                        } else {
                            // Sideways (a slider): the mouse goes down where the finger did.
                            self.touch.ime_tap_field = self.touch_tap_on_field();
                            send(self, click(device_id, ElementState::Pressed));
                            self.touch.ime_retap = true;
                            send(self, cursor(device_id, pos));
                            self.touch.fingers.insert(id, Finger::Pointer);
                        }
                    }
                }
                Some(Finger::Scroll(..)) => self.touch_scroll(id, device_id, pos[1], scale, &send),
                Some(Finger::Stick) => self.touch_stick(&gui, p),
                Some(Finger::Dpad) => self.touch_dpad(&gui, p, false),
                Some(Finger::DragCustom(i, off)) => {
                    if let Some(b) = self.touch.buttons.get_mut(i) {
                        b.x = ((p[0] + off[0]) / gui.w).clamp(0.0, 1.0);
                        b.y = ((p[1] + off[1]) / gui.h).clamp(0.0, 1.0);
                    }
                }
                Some(Finger::Drag(control, off)) => {
                    self.touch.dirty = true;
                    if let Some(spec) = self.touch.layout.controls.get_mut(&control) {
                        spec.x = ((p[0] + off[0]) / gui.w).clamp(0.0, 1.0);
                        spec.y = ((p[1] + off[1]) / gui.h).clamp(0.0, 1.0);
                    }
                }
                Some(Finger::Look { mut steady, start, since, moved, attacking, uses }) => {
                    let far = ((pos[0] - start[0]).hypot(pos[1] - start[1])) / f64::from(scale) > SLOP;
                    let turn = steady.step(pos, dead);
                    self.touch
                        .fingers
                        .insert(id, Finger::Look { steady, start, since, moved: moved || far, attacking, uses });
                    if let Some([dx, dy]) = turn {
                        self.mouse.add_motion(dx, dy);
                        self.last_input = Instant::now();
                    }
                }
                Some(Finger::Trigger { i, mut steady, since, look }) => {
                    // The attack (or use) button's finger turns the view too, unless
                    // another finger is already turning it: two fingers' moves added
                    // together made the view jump.
                    let turn = steady.step(pos, dead);
                    self.touch.fingers.insert(id, Finger::Trigger { i, steady, since, look });
                    if let Some([dx, dy]) = turn
                        && look
                        && !self.touch_looking(id)
                    {
                        self.mouse.add_motion(dx, dy);
                        self.last_input = Instant::now();
                    }
                }
                Some(Finger::Press(button, mut steady, true)) => {
                    let turn = steady.step(pos, dead);
                    self.touch.fingers.insert(id, Finger::Press(button, steady, true));
                    if let Some([dx, dy]) = turn
                        && !self.touch_looking(id)
                    {
                        self.mouse.add_motion(dx, dy);
                        self.last_input = Instant::now();
                    }
                }
                _ => {}
            },
            TouchPhase::Ended | TouchPhase::Cancelled => {
            self.touch_shift_release(id);
            match self.touch.fingers.remove(&id) {
                Some(Finger::Pending(_)) if touch.phase == TouchPhase::Ended => {
                    // A tap: pressed and let go where it lifted.
                    send(self, cursor(device_id, pos));
                    self.touch.ime_tap_field = self.touch_tap_on_field();
                    send(self, click(device_id, ElementState::Pressed));
                    self.touch.ime_retap = true;
                    send(self, click(device_id, ElementState::Released));
                }
                Some(Finger::Pending(_) | Finger::Scroll(..)) => {}
                Some(Finger::Pointer) => {
                    // A cancelled touch (a system gesture took it) lets go off screen: no click.
                    let at = if touch.phase == TouchPhase::Cancelled { [-1.0, -1.0] } else { pos };
                    send(self, cursor(device_id, at));
                    send(self, click(device_id, ElementState::Released));
                }
                Some(Finger::Stick) => {
                    self.touch.knob = [0.0, 0.0];
                    self.touch.stick_base = None;
                    self.pad.injected.left = [0.0, 0.0];
                }
                Some(Finger::Dpad) => {
                    if self.touch.dpad.is_some_and(|d| d == [0, 1]) {
                        self.touch.forward_up = Some(Instant::now());
                    }
                    self.touch.dpad = None;
                    self.pad.injected.left = [0.0, 0.0];
                }
                Some(Finger::Look { attacking: true, .. }) => {
                    // The aim point stays until the attack trigger is let go.
                    self.touch.aim_frames = 2;
                }
                Some(Finger::Press(button, _, _)) => self.pad.injected.set(button, false),
                Some(Finger::Custom(i)) => self.touch_custom(i, false),
                Some(Finger::DragCustom(..)) => save_buttons(&self.touch.buttons),
                Some(Finger::Trigger { i, since, .. })
                    if touch.phase == TouchPhase::Ended && since.elapsed().as_millis() < HOLD_MS =>
                {
                    // A short tap: keep it down a few frames so a tick sees
                    // one hit (or one use).
                    self.pad.injected.triggers[i] = 1.0;
                    self.touch.trigger_release[i] = 3;
                }
                Some(Finger::Look { moved: false, attacking: false, .. }) if touch.phase == TouchPhase::Ended => {
                    // A tap: attack the entity under the crosshair (Bedrock),
                    // else use; held for a few frames so a tick sees it.
                    if false {
                        self.touch.aim_at = self.touch_ndc(pos);
                        self.touch.aim_frames = 4;
                    }
                    let i = if self.pick_entity_hit().is_some() { 1 } else { 0 };
                    self.pad.injected.triggers[i] = 1.0;
                    self.touch.trigger_release[i] = 3;
                }
                _ => {}
            }
            }
        }
    }

    /// The player's own button `i` pressed or let go: its key goes down
    /// (held while the finger is) as the keyboard's, its command is sent on press.
    fn touch_custom(&mut self, i: usize, pressed: bool) {
        let Some(b) = self.touch.buttons.get(i).cloned() else {
            return;
        };
        let mapping = b.mapping();
        if let Some(mapping) = mapping.as_deref() {
            let key = keybinds::key_code(self.settings.keys.get(mapping))
                .or_else(|| keybinds::key_code(KeyBinds::default_of(mapping)));
            if let Some(key) = key {
                if pressed {
                    self.physical_keys.insert(key);
                } else {
                    self.physical_keys.remove(&key);
                }
                let _ = self.mapped_key(key, pressed, false, key, Source::Keyboard);
                self.native_panel_key_event(key, pressed, false);
            }
        } else if let Some(button) = b.mouse() {
            let _ = self.mouse_mapping(button, pressed, Source::Keyboard);
            self.prebuilt_key(&keybinds::mouse_name(button), pressed);
        } else if let Some(key) = b.key() {
            if pressed {
                self.physical_keys.insert(key);
            } else {
                self.physical_keys.remove(&key);
            }
            let _ = self.mapped_key_event(key, pressed, false);
            self.native_panel_key_event(key, pressed, false);
        } else if pressed && b.bind.starts_with('/') {
            self.handle_chat_input(&b.bind);
        }
    }

    /// `/button add <label> = <key or /command>`, `/button remove <label>`,
    /// `/button list`: the player's own touch buttons. Whether it was one.
    pub(super) fn touch_button_command(&mut self, message: &str) -> bool {
        let Some(rest) = message.strip_prefix("/button") else {
            return false;
        };
        if !rest.is_empty() && !rest.starts_with(' ') {
            return false;
        }
        let rest = rest.trim();
        let reply = if let Some(spec) = rest.strip_prefix("add ") {
            match spec.split_once('=') {
                Some((label, bind)) if !bind.trim().is_empty() => {
                    let (label, bind) = (label.trim(), bind.trim());
                    let label = if label.is_empty() { bind.trim_start_matches('/') } else { label };
                    let b = CustomButton { x: 0.5, y: 0.45, size: 11.0, label: label.chars().take(8).collect(), bind: bind.to_owned(), sprite: String::new(), in_more: false };
                    if !b.valid() {
                        format!("Unknown key: {bind}")
                    } else {
                        self.touch.buttons.push(b);
                        save_buttons(&self.touch.buttons);
                        format!("Button \"{label}\" added. Move it in the launcher layout editor.")
                    }
                }
                _ => "Usage: /button add <label> = <key | /command>   (e.g. /button add Wheel = R)".to_owned(),
            }
        } else if let Some(label) = rest.strip_prefix("remove ") {
            let before = self.touch.buttons.len();
            self.touch.buttons.retain(|b| b.label != label.trim());
            save_buttons(&self.touch.buttons);
            format!("{} button(s) removed", before - self.touch.buttons.len())
        } else if rest == "list" {
            let list: Vec<String> = self.touch.buttons.iter().map(|b| format!("{} = {}", b.label, b.bind)).collect();
            if list.is_empty() { "No buttons".to_owned() } else { list.join(", ") }
        } else {
            "/button add <label> = <key | /command>, /button remove <label>, /button list".to_owned()
        };
        self.touch_button_reply(reply);
        true
    }

    fn touch_button_reply(&mut self, reply: String) {
        self.system_message(horizon_client::text::Text::literal(reply));
    }

    /// "+ Button" waits for a key.
    pub(super) fn touch_capture_hardware_key_pending(&self) -> bool {
        self.touch.capture_key
    }

    /// Waiting for a key for a new button: whether this hardware key went to it.
    pub(super) fn touch_capture_hardware_key(&mut self, key: KeyCode) -> bool {
        if !self.touch.capture_key {
            return false;
        }
        if key == KeyCode::Escape {
            self.touch_capture_cancel();
        } else if let Some(name) = horizon_client::keybinds::key_name(key) {
            self.touch_capture_bind(name);
        }
        true
    }

    /// "+ Button" got its key `name` (`key.keyboard.r`): the new button, labelled with it,
    /// in the middle of the screen and picked in the editor to be dragged into place.
    fn touch_capture_bind(&mut self, name: &str) {
        if horizon_client::keybinds::key_code(name).is_none() {
            return;
        }
        self.touch_capture_cancel();
        let label = key_label(name);
        self.touch.buttons.push(CustomButton { x: 0.5, y: 0.45, size: 11.0, label: label.clone(), bind: name.to_owned(), sprite: String::new(), in_more: false });
        save_buttons(&self.touch.buttons);
        self.touch_button_reply(format!("Button \"{label}\" added. Move it in the launcher layout editor."));
    }

    /// No key for a new button after all: the keyboard goes away.
    fn touch_capture_cancel(&mut self) {
        if !self.touch.capture_key {
            return;
        }
        self.touch.capture_key = false;
        #[cfg(target_os = "android")]
        {
            self.touch.ime_shown = false;
            super::android_ime::show(false);
        }
    }

    /// Whether a finger other than `id` is turning the view on open screen.
    fn touch_looking(&self, id: u64) -> bool {
        self.touch.fingers.iter().any(|(f, finger)| *f != id && matches!(finger, Finger::Look { .. }))
    }

    /// A window position as -1..1 across the screen, y up.
    fn touch_ndc(&self, pos: [f64; 2]) -> Option<[f32; 2]> {
        let r = self.renderer.as_ref()?;
        let (w, h) = (r.config.width.max(1) as f64, r.config.height.max(1) as f64);
        Some([(pos[0] / w * 2.0 - 1.0) as f32, (1.0 - pos[1] / h * 2.0) as f32])
    }

    /// Touch aiming: the unit ray through the touched point (`Game::aim`).
    pub(super) fn touch_aim_dir(&self) -> Option<[f64; 3]> {
        let [nx, ny] = self.touch.aim_at?;
        let r = self.renderer.as_ref()?;
        let aspect = r.config.width.max(1) as f64 / r.config.height.max(1) as f64;
        let half = (f64::from(self.settings.fov as f32) / 2.0).to_radians().tan();
        let (y, p) = (f64::from(self.yaw).to_radians(), f64::from(self.pitch).to_radians());
        let f = [-y.sin() * p.cos(), -p.sin(), y.cos() * p.cos()];
        let right = [-y.cos(), 0.0, -y.sin()];
        let up = [-y.sin() * p.sin(), p.cos(), y.cos() * p.sin()];
        let (sx, sy) = (f64::from(nx) * half * aspect, f64::from(ny) * half);
        let d: [f64; 3] = std::array::from_fn(|i| f[i] + right[i] * sx + up[i] * sy);
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-9);
        Some(d.map(|v| v / len))
    }

    /// Touch aiming hides the crosshair, as Bedrock's Touch mode.
    /// A finger held still in the world uses instead of breaking (Bedrock): the main hand,
    /// or else the off hand, holds something used over time (food, a potion, a bow, a
    /// crossbow, a trident, a shield, a spyglass, a goat horn, a brush...).
    fn touch_hold_uses(&self) -> bool {
        let lasting = |stack: Option<&super::ItemStack>| {
            stack.is_some_and(|s| self.use_duration(s) > 0)
        };
        let main = self.inventory.get(self.selected).and_then(|s| s.as_ref());
        lasting(main) || (main.is_none_or(|m| !self.items().get(&m.item).is_some_and(|i| i.block.is_some())) && lasting(self.offhand.as_ref()))
    }

    pub(super) fn touch_hides_crosshair(&self) -> bool {
        // The crosshair always shows: place and break act at it.
        false
    }

    /// The D-pad under the finger: the direction it moves; the forward diagonals
    /// only from forward, as they only show then; a second forward soon after the
    /// last one sprints.
    fn touch_dpad(&mut self, gui: &Gui, p: [f32; 2], first: bool) {
        // A finger held on the pad steers from wherever it slides: off the pad it keeps
        // the direction it points in, and only lifting it stops the player.
        let cell = Some(gui.dpad_steer(&self.touch.layout, p));
        let now = self.touch.dpad;
        let next = match cell {
            None => None,
            Some([0, 0]) => now,
            // The forward diagonals only show while forward is held; from any other
            // direction their cells keep that direction rather than stopping.
            Some([x, 1]) if x != 0 => match now {
                Some([_, 1]) => Some([x, 1]),
                other => other,
            },
            Some([x, -1]) if x != 0 => Some([0, -1]),
            Some(d) => Some(d),
        };
        if first
            && next == Some([0, 1])
            && self.touch.forward_up.is_some_and(|t| t.elapsed().as_millis() < 300)
            && !self.touch.sprinting
        {
            self.touch.sprinting = true;
            self.pad.injected.set(Button::LeftStick, true);
        }
        if now == Some([0, 1]) && next != Some([0, 1]) && next.is_none_or(|d| d[1] != 1) {
            self.touch.forward_up = Some(Instant::now());
        }
        self.touch.dpad = next;
        self.pad.injected.left = match next {
            Some([x, y]) => {
                let v = [f32::from(x), f32::from(y)];
                let len = v[0].hypot(v[1]).max(1.0);
                [v[0] / len, v[1] / len]
            }
            None => [0.0, 0.0],
        };
    }

    fn touch_stick(&mut self, gui: &Gui, p: [f32; 2]) {
        let (home, r) = gui.place(&self.touch.layout, Id::Stick);
        let mut c = self.touch.stick_base.unwrap_or(home);
        if self.touch.layout.stick_mode == StickMode::Follow && self.touch.stick_base.is_some() {
            // The base trails the finger: it never lets it get further than the rim.
            let reach = r * 0.6;
            let d = (p[0] - c[0]).hypot(p[1] - c[1]);
            if d > reach {
                let k = (d - reach) / d;
                c = [c[0] + (p[0] - c[0]) * k, c[1] + (p[1] - c[1]) * k];
                c = [c[0].clamp(r, (gui.w - r).max(r)), c[1].clamp(r, (gui.h - r).max(r))];
                self.touch.stick_base = Some(c);
            }
        }
        let mut v = [(p[0] - c[0]) / (r * 0.6), (c[1] - p[1]) / (r * 0.6)];
        let len = v[0].hypot(v[1]);
        if len > 1.0 {
            v = [v[0] / len, v[1] / len];
        }
        self.touch.knob = v;
        self.pad.injected.left = v;
        // Bedrock: the stick pushed all the way forward sprints.
        if (self.touch.layout.preset == Preset::Bedrock || self.touch.layout.stick_sprint)
            && v[1] > 0.93 && v[0].abs() < 0.4 && !self.touch.sprinting
        {
            self.touch.sprinting = true;
            self.pad.injected.set(Button::LeftStick, true);
        }
    }
}

/// The key a character typed on the soft keyboard sits on (`key.keyboard.r`); a Russian
/// layout's letters by their place on the keyboard (Й is Q).
fn soft_key_name(c: char) -> Option<String> {
    const RU: &str = "йцукенгшщзхъфывапролджэячсмитьбюё";
    const EN: &str = "qwertyuiop[]asdfghjkl;'zxcvbnm,.`";
    let c = c.to_lowercase().next()?;
    let c = RU.chars().position(|r| r == c).and_then(|i| EN.chars().nth(i)).unwrap_or(c);
    let name = match c {
        'a'..='z' | '0'..='9' => c.to_string(),
        ' ' => "space".into(),
        '\t' => "tab".into(),
        '\n' => "enter".into(),
        ',' => "comma".into(),
        '.' => "period".into(),
        '/' => "slash".into(),
        ';' => "semicolon".into(),
        '\'' => "apostrophe".into(),
        '`' => "grave.accent".into(),
        '-' => "minus".into(),
        '=' => "equal".into(),
        '[' => "left.bracket".into(),
        ']' => "right.bracket".into(),
        '\\' => "backslash".into(),
        _ => return None,
    };
    Some(format!("key.keyboard.{name}"))
}

/// A short label for the key `name` (`key.keyboard.left.shift` is "LShift").
fn key_label(name: &str) -> String {
    let rest = name.strip_prefix("key.keyboard.").unwrap_or(name);
    let symbol = match rest {
        "comma" => Some(","),
        "period" => Some("."),
        "slash" => Some("/"),
        "semicolon" => Some(";"),
        "apostrophe" => Some("'"),
        "grave.accent" => Some("`"),
        "minus" => Some("-"),
        "equal" => Some("="),
        "left.bracket" => Some("["),
        "right.bracket" => Some("]"),
        "backslash" => Some("\\"),
        "page.up" => Some("PgUp"),
        "page.down" => Some("PgDn"),
        "backspace" => Some("Bksp"),
        _ => None,
    };
    if let Some(symbol) = symbol {
        return symbol.to_owned();
    }
    let cap = |w: &str| {
        let mut c = w.chars();
        c.next().map(|f| f.to_uppercase().chain(c).collect::<String>()).unwrap_or_default()
    };
    let label = if let Some(k) = rest.strip_prefix("keypad.") {
        format!("Num{}", cap(k))
    } else if let Some(k) = rest.strip_prefix("left.") {
        format!("L{}", cap(k))
    } else if let Some(k) = rest.strip_prefix("right.") {
        format!("R{}", cap(k))
    } else {
        rest.split('.').map(cap).collect()
    };
    label.chars().take(8).collect()
}

fn cursor(device_id: DeviceId, p: [f64; 2]) -> WindowEvent {
    WindowEvent::CursorMoved {
        device_id,
        position: PhysicalPosition::new(p[0], p[1]),
    }
}

fn click(device_id: DeviceId, state: ElementState) -> WindowEvent {
    WindowEvent::MouseInput {
        device_id,
        state,
        button: MouseButton::Left,
    }
}

#[cfg(test)]
mod tests {
    use super::{DropPress, Id, TouchLayout, control_tex, drop_touch_button};
    use horizon_client::gamepad::{Button, PadSettings};

    #[test]
    fn top_left_corner_looks_on_a_look_right_layout() {
        let gui = super::Gui { w: 560.0, h: 270.0 };
        let layout = super::TouchLayout::compact("classic");
        assert!(layout.look_right);
        assert!(super::world_look(&gui, &layout, [10.0, 10.0]));
        assert!(!super::world_look(&gui, &layout, [10.0, 200.0]));
        assert!(super::world_look(&gui, &layout, [400.0, 200.0]));
    }

    /// A tap on hotbar slot 1 or 9 picks the slot on any screen width; Drop and
    /// Inventory sit beside the bar, never over it.
    #[test]
    fn drop_and_inventory_never_cover_the_hotbar() {
        for w in [480.0, 560.0, 585.0, 640.0, 720.0] {
            let gui = super::Gui { w, h: 270.0 };
            let layout = super::TouchLayout::compact("modern");
            let left = gui.hotbar_x();
            let (d, dr) = gui.place(&layout, super::Id::Drop);
            assert!(d[0] + dr + 4.0 <= left, "Drop over slot 1 at width {w}");
            let (i, ir) = gui.place(&layout, super::Id::Inventory);
            assert!(i[0] - ir - 4.0 >= left + 182.0, "Inventory over slot 9 at width {w}");
            let slot1 = [left + 3.0, gui.h - 11.0];
            let slot9 = [left + 179.0, gui.h - 11.0];
            assert_eq!(gui.hit(&layout, slot1, false, false), None, "width {w}");
            assert_eq!(gui.hit(&layout, slot9, false, false), None, "width {w}");
            assert_eq!(gui.hotbar_slot(slot1), Some(0));
            assert_eq!(gui.hotbar_slot(slot9), Some(8));
        }
    }

    #[test]
    fn floating_stick_zone_replaces_the_fixed_stick() {
        let gui = super::Gui { w: 560.0, h: 270.0 };
        let mut layout = super::TouchLayout::compact("modern");
        let (c, r) = gui.place(&layout, super::Id::Stick);
        let far = [c[0] + r * 2.0, c[1]];
        assert!(!gui.stick_zone_hit(&layout, far));
        layout.stick_mode = super::StickMode::Floating;
        assert!(gui.stick_zone_hit(&layout, far));
        assert!(gui.hit(&layout, c, false, false) != Some(super::Id::Stick));
        layout.stick_zone = 1.0;
        assert!(!gui.stick_zone_hit(&layout, far));
    }

    #[test]
    fn drop_control_uses_the_launcher_texture() {
        assert_eq!(control_tex(Id::Drop), Some("drop"));
        let png: &[u8] = include_bytes!("../../../horizon-client-render/src/touch_icons/controls/drop.png");
        assert!(png.starts_with(b"\x89PNG"));
    }

    #[test]
    fn drop_press_follows_key_drop_not_east() {
        let settings = PadSettings::default();
        assert_eq!(settings.binding("key.drop"), Some(Button::DPadDown));
        assert!(matches!(drop_touch_button(settings.binding("key.drop")), DropPress::Pad(Button::DPadDown)));
        assert!(matches!(drop_touch_button(Some(Button::West)), DropPress::Pad(Button::West)));
        assert!(matches!(drop_touch_button(None), DropPress::Direct));
        assert!(!matches!(drop_touch_button(settings.binding("key.drop")), DropPress::Pad(Button::East)));
    }

    #[test]
    fn stock_drop_sits_left_of_the_hotbar_not_in_more() {
        let layout = TouchLayout::compact("modern");
        let drop = layout.spec(Id::Drop);
        assert!(drop.visible);
        assert!(!drop.in_more);
        assert!((drop.x - 0.34).abs() < 0.001);
        assert!((drop.y - 0.91).abs() < 0.001);
    }

    #[test]
    fn a_buried_stock_drop_is_moved_and_a_placed_one_is_not() {
        let mut buried = TouchLayout::compact("modern");
        buried.controls.insert(
            Id::Drop,
            super::Spec { x: 0.94, y: 0.36, size: 15.6, opacity: 1.0, visible: true, look: None, in_more: true },
        );
        assert!(buried.ensure_drop());
        let drop = buried.spec(Id::Drop);
        assert!(drop.visible && !drop.in_more);
        assert!((drop.x - 0.34).abs() < 0.001 && (drop.y - 0.91).abs() < 0.001);

        let mut placed = TouchLayout::compact("modern");
        placed.controls.insert(
            Id::Drop,
            super::Spec { x: 0.12, y: 0.4, size: 12.0, opacity: 1.0, visible: true, look: None, in_more: false },
        );
        assert!(!placed.ensure_drop());
        assert!((placed.spec(Id::Drop).x - 0.12).abs() < 0.001);
    }
}
