use horizon_mod_sdk::{
    Mod, Registration, chat, export_mod, hud,
    input::{self, HandFrame},
    log, net, render,
};

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Idle,
    Swing,
    Inspect,
    Wave,
}

impl Action {
    pub fn duration(self) -> f32 {
        match self {
            Self::Idle => 0.0,
            Self::Swing => 0.36,
            Self::Inspect => 1.1,
            Self::Wave => 0.8,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Swing => "swing",
            Self::Inspect => "inspect",
            Self::Wave => "wave",
        }
    }

    pub fn from_arg(arg: &str) -> Option<Self> {
        match arg {
            "idle" => Some(Self::Idle),
            "swing" => Some(Self::Swing),
            "inspect" => Some(Self::Inspect),
            "wave" => Some(Self::Wave),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BonePose {
    pub rotation: [f32; 3],
    pub translation: [f32; 3],
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ViewPose {
    pub arm: BonePose,
    pub empty_arm: BonePose,
    pub item: BonePose,
}

fn ease(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    v * v * (3.0 - 2.0 * v)
}

pub fn inspect_blend(t: f32) -> f32 {
    let phase = (t.max(0.0) / Action::Inspect.duration()).min(1.0);
    if phase < 0.25 {
        ease(phase / 0.25)
    } else if phase < 0.75 {
        1.0
    } else {
        ease((1.0 - phase) / 0.25)
    }
}

pub fn shader_params(action: Action, t: f32, pose: ViewPose) -> [[f32; 4]; 8] {
    let mut params = [[f32::NAN; 4]; 8];
    let duration = action.duration();
    params[0] = [
        action as u8 as f32,
        if duration > 0.0 {
            (t.max(0.0) / duration).min(1.0)
        } else {
            0.0
        },
        pose.arm.rotation[0],
        pose.item.rotation[2],
    ];
    params
}

pub fn pose_for(action: Action, t: f32) -> ViewPose {
    let t = t.max(0.0);
    match action {
        Action::Idle => {
            let b = (t * 3.2).sin() * 1.5;
            ViewPose {
                arm: BonePose {
                    rotation: [-8.0 + b, 0.0, 0.0],
                    translation: [0.0; 3],
                },
                empty_arm: BonePose {
                    rotation: [-8.0 + b * 0.75, 0.0, 0.0],
                    translation: [0.0; 3],
                },
                item: BonePose {
                    rotation: [b * 0.5, 0.0, 0.0],
                    translation: [0.0, b * 0.002, 0.0],
                },
            }
        }
        Action::Swing => {
            let phase = (t / Action::Swing.duration()).min(1.0);
            let s = (std::f32::consts::PI * phase).sin();
            ViewPose {
                arm: BonePose {
                    rotation: [-10.0 - 62.0 * s, 16.0 * s, -6.0 * s],
                    translation: [0.0, -0.05 * s, -0.08 * s],
                },
                empty_arm: BonePose {
                    rotation: [-10.0 - 62.0 * s, 12.0 * s, -4.0 * s],
                    translation: [0.0, -0.04 * s, -0.06 * s],
                },
                item: BonePose {
                    rotation: [-38.0 * s, 0.0, 12.0 * s],
                    translation: [0.0, -0.02 * s, -0.10 * s],
                },
            }
        }
        Action::Inspect => {
            let w = inspect_blend(t);
            ViewPose {
                arm: BonePose {
                    rotation: [-10.0 - 30.0 * w, 28.0 * w, 8.0 * w],
                    translation: [0.0, 0.02 * w, 0.0],
                },
                empty_arm: BonePose {
                    rotation: [-10.0 - 16.0 * w, 8.0 * w, 4.0 * w],
                    translation: [0.0; 3],
                },
                item: BonePose {
                    rotation: [-12.0 - 55.0 * w, 0.0, 70.0 * w],
                    translation: [0.0, 0.09 * w, -0.03 * w],
                },
            }
        }
        Action::Wave => {
            let p = t * std::f32::consts::TAU / Action::Wave.duration();
            let s = p.sin();
            let c = (p + 0.6).sin();
            ViewPose {
                arm: BonePose {
                    rotation: [-28.0, 10.0 * c, 45.0 * s],
                    translation: [0.0, 0.03 * s, 0.0],
                },
                empty_arm: BonePose {
                    rotation: [-28.0, 6.0 * c, 45.0 * s],
                    translation: [0.0, 0.02 * s, 0.0],
                },
                item: BonePose {
                    rotation: [0.0, 0.0, 30.0 * s],
                    translation: [0.0, 0.02 * s, 0.0],
                },
            }
        }
    }
}

pub fn offhand_pose(frame: &HandFrame) -> ViewPose {
    let height = frame.equip_height[1].clamp(0.0, 1.0);
    let arc = (std::f32::consts::PI * frame.swing_progress[1].clamp(0.0, 1.0)).sin();
    ViewPose {
        arm: BonePose {
            rotation: [
                -8.0 - 28.0 * height - 22.0 * arc,
                0.0,
                6.0 * height - 8.0 * arc,
            ],
            translation: [0.0, -0.02 * height, -0.03 * arc],
        },
        empty_arm: BonePose {
            rotation: [
                -8.0 - 24.0 * height - 18.0 * arc,
                0.0,
                5.0 * height - 6.0 * arc,
            ],
            translation: [0.0, -0.01 * height, -0.02 * arc],
        },
        item: BonePose {
            rotation: [-10.0 - 40.0 * arc, 0.0, -18.0 * height],
            translation: [0.0, 0.02 * height, 0.0],
        },
    }
}

std::thread_local! {
    static POSE: std::cell::RefCell<Option<ViewPose>> = const { std::cell::RefCell::new(None) };
}

pub fn current_pose() -> Option<ViewPose> {
    POSE.with(|p| *p.borrow())
}

fn pose_array(bone: BonePose) -> render::Pose {
    [
        bone.translation[0],
        bone.translation[1],
        bone.translation[2],
        bone.rotation[0],
        bone.rotation[1],
        bone.rotation[2],
        1.0,
    ]
}

pub fn sleeve_pose(bone: BonePose) -> [f32; 9] {
    [
        bone.translation[0],
        bone.translation[1],
        bone.translation[2],
        bone.rotation[0] * 0.5,
        bone.rotation[1] * 0.5,
        bone.rotation[2] * 0.5,
        1.0,
        1.0,
        1.0,
    ]
}

pub fn item_layer_pose(bone: BonePose, layer: u32) -> [f32; 9] {
    let sign = if layer.is_multiple_of(2) { 1.0 } else { -1.0 };
    [
        bone.translation[0] * 0.5,
        bone.translation[1] * 0.5,
        bone.translation[2] * 0.5,
        bone.rotation[0] * 0.25,
        bone.rotation[1] * sign * 0.35,
        bone.rotation[2] * 0.35,
        1.0,
        1.0 + 0.02 * sign,
        1.0,
    ]
}

pub fn held_layer_pose(bone: BonePose) -> render::Pose {
    [
        bone.translation[0] * 0.75,
        bone.translation[1] * 0.75 + 0.03,
        bone.translation[2] * 0.75,
        bone.rotation[0] * -0.5 - 12.0,
        bone.rotation[1] + 20.0,
        bone.rotation[2] * -0.5,
        1.05,
    ]
}

struct FirstPersonDemo {
    action: Action,
    action_time: f32,
    held: String,
    swing_progress: Option<f32>,
    swing_override: bool,
    equip_override: bool,
}

impl FirstPersonDemo {
    fn set_action(&mut self, action: Action) {
        self.action = action;
        self.action_time = 0.0;
    }

    fn cycle(&mut self) {
        let next = match self.action {
            Action::Idle => Action::Swing,
            Action::Swing => Action::Inspect,
            Action::Inspect => Action::Wave,
            Action::Wave => Action::Idle,
        };
        self.set_action(next);
    }

    fn announce_server_event(&self, player: u128, kind: &str, name: &str) {
        let mut data = format!("{kind}:{name}").into_bytes();
        data.extend_from_slice(&player.to_be_bytes());
        net::send_to_player(player, &format!("fp_demo:{kind}"), &data);
    }

    fn publish_overrides(&mut self) {
        let swing = (self.action == Action::Swing)
            .then(|| (self.action_time / Action::Swing.duration()).clamp(0.0, 1.0));
        if swing.is_some() || self.swing_override {
            render::swing_progress(render::Hand::Main, swing);
            self.swing_override = swing.is_some();
        }
        let equip = (self.action == Action::Inspect).then(|| inspect_blend(self.action_time) * 0.9);
        if equip.is_some() || self.equip_override {
            render::equip_progress(render::Hand::Main, equip);
            self.equip_override = equip.is_some();
        }
    }
}

impl Mod for FirstPersonDemo {
    fn init() -> Result<(Self, Registration), String> {
        input::register_key("fp_action", "First-person action", "key.keyboard.v");
        log::write(log::Level::Info, "first-person demo ready");
        Ok((
            Self {
                action: Action::Idle,
                action_time: 0.0,
                held: String::new(),
                swing_progress: None,
                swing_override: false,
                equip_override: false,
            },
            Registration::new().command("fp").on_tick().on_frame(),
        ))
    }

    fn tick(&mut self, _tick: u64) {
        self.held = input::held().map(|item| item.id).unwrap_or_default();
        for event in input::poll() {
            if let input::Event::KeyDown(name) = event
                && name == "fp_action"
            {
                self.cycle();
            }
        }
        let swing = input::hand_state()
            .and_then(|state| state.swing)
            .filter(|swing| swing.hand == render::Hand::Main)
            .map(|swing| swing.progress);
        if swing.is_some() && (self.swing_progress.is_none() || swing < self.swing_progress) {
            self.set_action(Action::Swing);
        }
        self.swing_progress = swing;
    }

    fn frame(&mut self, seconds: f32) {
        let dt = seconds.clamp(0.0, 0.25);
        self.action_time += dt;
        if self.action != Action::Idle && self.action_time >= self.action.duration() {
            self.set_action(Action::Idle);
        }
        let pose = pose_for(self.action, self.action_time);
        self.publish_overrides();
        render::shader_pack_params(shader_params(self.action, self.action_time, pose));
        POSE.with(|p| *p.borrow_mut() = Some(pose));
        render::hand_pose(render::Hand::Main, pose_array(pose.arm));
        render::arm_pose(render::Hand::Main, pose_array(pose.empty_arm));
        render::item_pose(render::Hand::Main, pose_array(pose.item));
        render::arm_part_pose(render::Hand::Main, "right_sleeve", sleeve_pose(pose.arm));
        for layer in 0..2 {
            render::item_part_pose(render::Hand::Main, layer, item_layer_pose(pose.item, layer));
        }
        if self.action == Action::Inspect {
            render::item_glint(render::Hand::Main, Some(true));
            render::item_tint(render::Hand::Main, Some(0xFF_E0_F0_FF));
            render::use_animation(render::Hand::Main, Some(render::UseAnimation::Spyglass));
            render::held_item_model(render::Hand::Main, Some("minecraft:spyglass"));
            render::held_item_layer(
                render::Hand::Main,
                "minecraft:emerald",
                Some(0x40_FF_FF_FF),
                true,
            );
            render::held_item_layer_pose(render::Hand::Main, 0, held_layer_pose(pose.item));
        }
        if let Some(frame) = input::hand_frame() {
            let off = offhand_pose(&frame);
            render::hand_pose(render::Hand::Off, pose_array(off.arm));
            render::arm_pose(render::Hand::Off, pose_array(off.empty_arm));
            render::item_pose(render::Hand::Off, pose_array(off.item));
            render::arm_part_pose(render::Hand::Off, "left_sleeve", sleeve_pose(off.arm));
            for layer in 0..2 {
                render::item_part_pose(render::Hand::Off, layer, item_layer_pose(off.item, layer));
            }
            if frame.items[1].is_some() {
                render::held_item_layer(
                    render::Hand::Off,
                    "minecraft:emerald",
                    Some(0x40_FF_FF_FF),
                    true,
                );
            }
        }
        hud::set_panel(
            hud::Corner::TopLeft,
            &[hud::Line {
                text: format!(
                    "{} {:.0} {:.0} {}",
                    self.action.label(),
                    pose.arm.rotation[0],
                    pose.item.rotation[2],
                    self.held
                ),
                color: 0x66_DD_FF,
            }],
        );
    }

    fn command(&mut self, name: &str, args: &str) -> Result<Option<String>, String> {
        if name != "fp" {
            return Err("unknown command".into());
        }
        let Some(action) = Action::from_arg(args.trim()) else {
            return Err("use idle, swing, inspect or wave".into());
        };
        self.set_action(action);
        Ok(Some(format!("view model: {}", self.action.label())))
    }

    fn wants_server_plugin_messages() -> bool {
        true
    }

    fn server_plugin_message(&mut self, player: u128, channel: &str, data: &[u8]) {
        if channel == "fp_demo:say"
            && let Ok(line) = std::str::from_utf8(data)
        {
            chat::as_player(player, line);
            return;
        }
        if channel != "fp_demo:pose" {
            return;
        }
        let mut answer = Vec::with_capacity(data.len() + 1);
        answer.push(self.action as u8);
        answer.extend_from_slice(data);
        net::send_to_player(player, "fp_demo:answer", &answer);
    }

    fn wants_server_player_events() -> bool {
        true
    }

    fn server_player_joined(&mut self, player: u128, name: &str) {
        self.announce_server_event(player, "joined", name);
    }

    fn server_player_left(&mut self, player: u128, name: &str) {
        self.announce_server_event(player, "left", name);
    }
}

export_mod!(FirstPersonDemo);
