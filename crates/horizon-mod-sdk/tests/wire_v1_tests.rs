//! Host-side SDK smoke: the same C call the game makes, with
//! postcard bytes in and out and no phone or game binary involved.
use horizon_mod_sdk::{
    __host, Registration, Server, camera, chat, clipboard, game, hud, input, net, render,
    wire::{self, Call, Input, Request, SdkCall},
    world,
};
use std::{cell::RefCell, ffi::c_void};

thread_local! {
    static CALLS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn note(s: impl Into<String>) {
    CALLS.with(|c| c.borrow_mut().push(s.into()));
}

const EXPORTS: __host::Exports = __host::Exports {
    init: || {
        note("init");
        horizon_mod_sdk::info("v1 init");
        Ok(Registration::new().on_tick().on_frame().command("wave"))
    },
    tick: |tick| {
        note(format!("tick:{tick}"));
        let p = game::get_player().unwrap();
        hud::set_panel(
            hud::Corner::TopLeft,
            &[hud::Line {
                text: format!("{:.1}", p.x),
                color: 0x33_44_55,
            }],
        );
    },
    frame: |seconds| {
        note(format!("frame:{seconds:.1}"));
        chat::show("frame ran");
        render::hand_pose(
            render::Hand::Main,
            [0.5, -0.25, 0.125, 12.0, -24.0, 36.0, 1.25],
        );
        render::item_pose(
            render::Hand::Off,
            [-0.5, 0.25, -0.125, -12.0, 24.0, -36.0, 0.75],
        );
        render::arm_pose(
            render::Hand::Main,
            [0.25, -0.5, 0.75, -6.0, 12.0, -18.0, 1.5],
        );
    },
    command: |name, args| {
        note(format!("command:{name}:{args}"));
        Ok(Some(format!("{name} {args}")))
    },
    chat: |text| note(format!("chat:{text}")),
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const AFTER_HAND_SOURCE: &str = "fn tint() {}";

const AFTER_HAND_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        let mut params = [0.0; __host::POST_PARAMS];
        params[0] = 0.25;
        params[1] = 0.75;
        render::set_hand_post(AFTER_HAND_SOURCE);
        render::set_hand_post_params(&params);
        render::set_hand_post_data(&[7, 9]);
        render::entity_outline(12, Some(0x22_33_44));
        render::entity_tint(12, Some(0x80FF_8040));
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const WORLD_POST_SOURCE: &str = "fn world_pass() {}";

const WORLD_POST_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        let mut params = [0.0; __host::POST_PARAMS];
        params[0] = 0.125;
        params[1] = f32::NAN;
        render::set_post(WORLD_POST_SOURCE);
        render::set_params(&params);
        render::set_data(&[3, 5, 8]);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const WORLD_PRE_SOURCE: &str = "fn world_pre() {}";

const WORLD_PRE_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        let mut params = [0.0; __host::POST_PARAMS];
        params[0] = 0.2;
        render::set_world_pre(WORLD_PRE_SOURCE);
        render::set_world_pre_params(&params);
        render::set_world_pre_data(&[1, 2, 3]);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const CLEAR_WORLD_PRE_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| render::clear_world_pre(),
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const CLEAR_WORLD_POST_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| render::clear_post(),
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const HAND_VISIBLE_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        render::hand_visible(render::Hand::Main, false);
        render::hand_visible(render::Hand::Off, true);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const LOG_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        horizon_mod_sdk::log::write(horizon_mod_sdk::log::Level::Debug, "debug");
        horizon_mod_sdk::log::write(horizon_mod_sdk::log::Level::Info, "info");
        horizon_mod_sdk::warn("warn");
        horizon_mod_sdk::log::write(horizon_mod_sdk::log::Level::Error, "error");
        for i in 0..260 {
            horizon_mod_sdk::log::write(horizon_mod_sdk::log::Level::Info, &format!("line {i}"));
        }
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const CLIPBOARD_READ_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| chat::show(&format!("[{}]", clipboard::get())),
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const ARM_PART_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        render::arm_part_pose(
            render::Hand::Main,
            "right_sleeve",
            [0.25, -0.5, 0.75, -6.0, 12.0, -18.0, 1.0, 1.0, 1.0],
        );
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const ITEM_PART_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        render::item_part_pose(
            render::Hand::Off,
            1,
            [0.25, -0.5, 0.75, -6.0, 12.0, -18.0, 1.0, 2.0, 0.5],
        );
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const GLINT_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        render::item_glint(render::Hand::Main, Some(true));
        render::item_glint(render::Hand::Off, Some(false));
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const GLINT_RESTORE_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        render::item_glint(render::Hand::Main, None);
        render::item_glint(render::Hand::Off, Some(true));
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const ITEM_TINT_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        render::item_tint(render::Hand::Main, Some(0x80FF_0080));
        render::item_tint(render::Hand::Off, None);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const USE_ANIMATION_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        render::use_animation(render::Hand::Main, Some(render::UseAnimation::Spyglass));
        render::use_animation(render::Hand::Off, None);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const SWING_PROGRESS_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        render::swing_progress(render::Hand::Main, Some(0.25));
        render::swing_progress(render::Hand::Off, None);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const EQUIP_PROGRESS_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        render::equip_progress(render::Hand::Main, Some(-2.0));
        render::equip_progress(render::Hand::Off, Some(2.0));
        render::equip_progress(render::Hand::Main, Some(f32::NAN));
        render::equip_progress(render::Hand::Off, None);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const HELD_ITEM_MODEL_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        render::held_item_model(render::Hand::Main, Some("mymod:view_model"));
        render::held_item_model(render::Hand::Off, None);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const HAND_LAYER_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        render::hand_layer(
            render::Hand::Main,
            "right_arm",
            "entity/cape",
            Some(0x80FF_0080),
            true,
        );
        render::hand_layer(render::Hand::Off, "left_arm", "entity/cape", None, false);
        render::hand_layer(
            render::Hand::Main,
            "right_sleeve",
            "entity/sleeve",
            None,
            false,
        );
        render::hand_layer(render::Hand::Main, "missing", "entity/cape", None, false);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const VIEW_PARTS_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        render::item_visible(render::Hand::Main, false);
        render::arm_visible(render::Hand::Main, true);
        render::item_visible(render::Hand::Off, true);
        render::arm_visible(render::Hand::Off, false);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const KEYS_AND_CLAIMS_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        input::register_key("fp_action", "Wave", "key.keyboard.v");
        input::register_key("fp_action", "Inspect", "key.keyboard.i");
        input::register_key("fp_action", "Inspect", "key.keyboard.i");
        input::register_key("fp_other", "Swap", "key.keyboard.g");
        let ids: Vec<String> = (0..70).map(|i| format!("minecraft:item{i}")).collect();
        input::claim_items(&ids);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const SERVER_CHAT_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        for line in net::server_chat() {
            note(format!(
                "chat:{:032x}|{}|{}|{}",
                line.uuid, line.name, line.permission, line.text
            ));
        }
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const TINT_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        render::entity_tint(41, Some(0x80FF_8040));
        render::entity_tint(42, None);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const ENTITY_VISIBLE_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        render::entity_visible(41, false);
        render::entity_visible(42, true);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const LAYER_VISIBLE_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        hud::hide_layer(hud::VanillaLayer::ScoreboardSidebar);
        hud::show_layer(hud::VanillaLayer::BossOverlay);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const LAYER_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        render::entity_layer(41, "humanoid", "entity/cape", Some(0x40FF_0080), true);
        render::entity_layer(42, "humanoid", "entity/cape", None, false);
        render::entity_glow(43, "entity/cape", Some(0x40FF_0080));
        render::entity_glow(44, "", None);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const PART_POSE_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        render::entity_part_pose(
            41,
            "right_arm",
            [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 1.5, 2.0, 0.5],
        );
        render::entity_part_pose(42, "head", [0.0; 9]);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const CLEAR_HAND_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| render::clear_hand_post(),
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const HUD_PRE_SOURCE: &str = "fn hud_pre() {}";

const HUD_PRE_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        let mut params = [0.0; __host::POST_PARAMS];
        params[0] = 0.4;
        render::set_hud_pre(HUD_PRE_SOURCE);
        render::set_hud_pre_params(&params);
        render::set_hud_pre_data(&[11, 13]);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const CLEAR_HUD_PRE_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| render::clear_hud_pre(),
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const THREE_PASSES_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        render::set_post("fn world() {}");
        render::set_params(&[0.25, 0.5, 0.75, 1.0]);
        render::set_hand_post("fn hand() {}");
        render::set_hud_pre("fn hud() {}");
        render::set_hud_pre_data(&[3, 5]);
        render::set_hud_post("fn hud_post() {}");
        render::set_hud_post_data(&[7, 9]);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const HUD_POST_SOURCE: &str = "fn hud_post() {}";

const HUD_POST_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        let mut params = [0.0; __host::POST_PARAMS];
        params[0] = 0.6;
        render::set_hud_post(HUD_POST_SOURCE);
        render::set_hud_post_params(&params);
        render::set_hud_post_data(&[17, 19]);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    server_plugin_message: |_, _, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const TRANSLUCENT_SOURCE: &str = "fn translucent() {}";

const TRANSLUCENT_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        let mut params = [0.0; __host::POST_PARAMS];
        params[0] = 0.8;
        params[1] = f32::NAN;
        render::set_translucent(TRANSLUCENT_SOURCE);
        render::set_translucent_params(&params);
        render::set_translucent_data(&[23, 29]);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    server_plugin_message: |_, _, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const CLEAR_TRANSLUCENT_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        render::set_post("fn world() {}");
        render::set_hand_post("fn hand() {}");
        render::set_hud_post("fn hud() {}");
        render::clear_translucent();
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    server_plugin_message: |_, _, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const CLEAR_HUD_POST_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| render::clear_hud_post(),
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    server_plugin_message: |_, _, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const CLEAR_HAND_ONLY_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| render::clear_hand_post(),
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const OVERLAY_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        render::block_highlight([1, 2, 3], 0xffff_0000, 2.0);
        render::light_marker([4, 5, 6], Some(3), Some(12));
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const WORLD_PRIMITIVE_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        assert!(render::world_primitive(
            render::WorldShape::Line {
                from: [1.0, 2.0, 3.0],
                to: [4.0, 5.0, 6.0],
                color: 0xffff_0000,
                width: 2.0,
            },
            true
        ));
        assert!(render::world_primitive(
            render::WorldShape::FilledBox {
                min: [0.0; 3],
                max: [1.0; 3],
                color: 0x40ff_ff00,
            },
            false
        ));
        assert!(render::world_primitive(
            render::WorldShape::BoxOutline {
                min: [8.0, 9.0, 10.0],
                max: [11.0, 12.0, 13.0],
                color: 0xff00_00ff,
                width: 99.0,
            },
            true
        ));
        assert!(render::world_primitive(
            render::WorldShape::Beam {
                base: [1.0, 2.0, 3.0],
                height: 9999,
                color: 0xff12_3456,
            },
            false
        ));
        assert!(render::world_primitive(
            render::WorldShape::Text {
                at: [7.0, 8.0, 9.0],
                text: "x".repeat(200),
                color: 0xffff_ffff,
                scale: f32::NAN,
                scale_with_distance: true,
                background: true,
            },
            false
        ));
        assert!(!render::world_primitive(
            render::WorldShape::Line {
                from: [f64::NAN, 0.0, 0.0],
                to: [1.0, 1.0, 1.0],
                color: 0xffff_0000,
                width: 1.0,
            },
            false
        ));
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const ENTITY_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        render::name_tag(7, Some(false), Some("ally".to_string()));
        assert!(render::particle(
            "mymod:spark",
            [1.0, 2.0, 3.0],
            [4.0, 5.0, 6.0]
        ));
        assert!(!render::particle("spark", [0.0; 3], [0.0; 3]));
        assert!(render::particle_visible("minecraft:rain", false));
        assert!(!render::particle_visible("spark", false));
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const VIEW_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        let view = camera::get().expect("rendered camera");
        assert_eq!(view.fov, 62.5);
        assert_eq!(view.third_person_distance, Some(3.25));
        assert_eq!(view.hurt_ticks, 4);
        render::entity_scale(7, Some(1.5));
        assert!(camera::set_fov(70.0));
        assert!(!camera::set_fov(0.0));
        camera::set_perspective(camera::Perspective::ThirdPersonBack);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const CAMERA_CONTROLS_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        assert!(camera::set_angles(275.0, -45.0));
        assert!(camera::look(91.0, 12.5));
        assert!(camera::set_third_person_distance(6.5));
        assert!(camera::set_hurt_scale(0.25));
        assert!(!camera::set_angles(f32::NAN, 0.0));
        assert!(!camera::set_angles(10.0, 90.5));
        assert!(!camera::set_third_person_distance(1025.0));
        assert!(!camera::set_hurt_scale(4.5));
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const NET_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        assert!(net::available());
        assert!(chat::tell(None, "hi"));
        assert!(net::send("cells:state", &[1]));
        assert!(!net::send("bad channel", &[1]));
        assert!(!net::send("cells:state", &[0; 30_001]));
        assert!(net::send_raw("my:channel", &[2]));
        assert!(!net::send_raw("my:channel", &[0; 32_768]));
        assert!(net::register_channel("cells:ready"));
        clipboard::set("copy");
        chat::open("/tp ");
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const WAITING_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        assert!(!net::serverbound_ready());
        assert!(!chat::tell(None, "hi"));
        assert!(!net::send("cells:state", &[1]));
        assert!(!net::send_raw("my:channel", &[2]));
        assert!(!net::register_channel("cells:ready"));
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const UNREGISTER_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        assert!(net::unregister_channel("cells:ready"));
        assert!(net::unregister_channels(&["cells:state", "cells:recipe"]));
        assert!(!net::unregister_channels(&[]));
        assert!(!net::unregister_channel("horizon:mod_net"));
        assert!(!net::unregister_channel("nocolon"));
        assert!(!net::unregister_channel(&"a".repeat(257)));
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const REGISTER_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        assert!(net::register_channels(&["mymod:ready", "mymod:state"]));
        assert!(!net::register_channels(&[]));
        assert!(!net::register_channels(&["horizon:mod_net"]));
        assert!(!net::register_channels(&["nocolon"]));
        let long = "a".repeat(257);
        assert!(!net::register_channels(&[&long]));
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const CHAT_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {},
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |text| {
        if text == "/secret" {
            chat::intercept(chat::Action::Cancel);
        } else {
            chat::intercept(chat::Action::Replace(text.replace("bad", "good")));
        }
    },
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const SCOREBOARD_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let line = match net::scoreboard() {
            Some(b) => {
                let rows: Vec<String> = b
                    .rows
                    .iter()
                    .map(|r| format!("{}={}", r.name, r.score))
                    .collect();
                format!("{}:{}:{}", b.objective, b.title, rows.join(","))
            }
            None => "none".into(),
        };
        chat::show(&line);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const TEAMS_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let teams = net::teams();
        let line: Vec<String> = teams
            .iter()
            .map(|t| {
                format!(
                    "{}|{}|{}|{}|{}|{}",
                    t.name,
                    t.display_name,
                    t.color.as_deref().unwrap_or("-"),
                    t.prefix,
                    t.suffix,
                    t.players.join(",")
                )
            })
            .collect();
        chat::show(&line.join(";"));
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const OBJECTIVES_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let objectives: Vec<String> = net::objectives()
            .iter()
            .map(|o| {
                format!(
                    "{}|{}|{}",
                    o.name,
                    o.title,
                    o.slot.as_deref().unwrap_or("-")
                )
            })
            .collect();
        let rows = net::objective_scores("money")
            .map(|r| {
                r.iter()
                    .map(|s| format!("{}={}", s.name, s.score))
                    .collect::<Vec<_>>()
                    .join(",")
            })
            .unwrap_or_else(|| "none".into());
        chat::show(&format!("{}#{}", objectives.join(";"), rows));
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const PLAYERS_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let players = net::players();
        let me = players.iter().find(|p| p.me).map(|p| p.name.clone());
        let named = players
            .iter()
            .find(|p| !p.me)
            .and_then(|p| p.display_name.clone())
            .unwrap_or_default();
        chat::show(&format!(
            "{}:{}:{}",
            players.len(),
            me.unwrap_or_default(),
            named
        ));
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const SERVER_INFO_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| match net::server_info() {
        Some(info) => {
            let border = info.border.map_or("none".to_string(), |b| {
                format!(
                    "{}|{}|{}|{}|{}",
                    b.center[0], b.center[1], b.size, b.target_size, b.status
                )
            });
            chat::show(&format!(
                "{}|{}|{}|{}",
                info.permission, info.difficulty, info.difficulty_locked, border
            ));
        }
        None => chat::show("none"),
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const SERVER_TEXT_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let latency = game::latency().map_or_else(|| "none".to_string(), |ms| ms.to_string());
        chat::show(&format!(
            "{}|{}|{}|{}",
            net::tab_header(),
            net::tab_footer(),
            net::server_brand(),
            latency
        ));
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const HUD_VISIBILITY_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        chat::show(&format!(
            "{}|{}|{}",
            game::hud_visible(),
            game::debug_screen(),
            net::tab_list_visible()
        ));
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const SERVER_ADDRESS_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        chat::show(&net::server_address());
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const CONNECTION_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let text = match net::connection() {
            Some(c) => format!(
                "{}|{}|{}",
                c.view_distance, c.simulation_distance, c.secure_chat
            ),
            None => "none".into(),
        };
        chat::show(&text);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const FLIGHT_CLOCK_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let clock = game::get_clock()
            .map(|c| format!("{}/{}", c.game_time, c.day_time))
            .unwrap_or_else(|| "none".into());
        chat::show(&format!("{}|{}", game::player_flying(), clock));
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const SERVER_STATE_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let channels = net::channels().join(",");
        let entities = net::entities()
            .iter()
            .map(|e| {
                format!(
                    "{}:{}@{:.1},{:.1},{:.1}",
                    e.id, e.kind, e.position[0], e.position[1], e.position[2]
                )
            })
            .collect::<Vec<_>>()
            .join(";");
        chat::show(&format!("{channels}|{entities}"));
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const NAMED_ENTITIES_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let line = net::entities()
            .iter()
            .map(|e| format!("{}:{}@{}", e.id, e.kind, e.name.as_deref().unwrap_or("-")))
            .collect::<Vec<_>>()
            .join(";");
        chat::show(&line);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const HUD_LAYERS_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let line = hud::hud_layers()
            .iter()
            .map(|l| format!("{l:?}"))
            .collect::<Vec<_>>()
            .join(",");
        chat::show(&line);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const TAB_PLAYERS_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let line = net::tab_players()
            .iter()
            .map(|p| format!("{}|{}|{}", p.name, p.drawn_name, p.list_order))
            .collect::<Vec<_>>()
            .join(",");
        chat::show(&line);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const TAB_ROWS_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let line = net::tab_rows()
            .iter()
            .map(|r| {
                let score = match &r.score {
                    Some(s) => format!("{}|{}", s.text.clone().unwrap_or_default(), s.value),
                    None => "-".into(),
                };
                format!(
                    "{}|{}|{}|{}|{}",
                    r.drawn_name,
                    r.ping_sprite,
                    if r.head { "head" } else { "nohead" },
                    if r.face.is_some() { "face" } else { "noface" },
                    score
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        chat::show(&line);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const SERVER_LINKS_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let line = net::server_links()
            .iter()
            .map(|l| {
                let kind = l
                    .kind
                    .map_or_else(|| "custom".to_string(), |k| k.to_string());
                format!("{}|{}|{}", l.label, kind, l.url)
            })
            .collect::<Vec<_>>()
            .join(";");
        chat::show(&line);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const CHAT_ROWS_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let line = net::chat_rows()
            .iter()
            .map(|row| {
                let source = match row.source {
                    net::ChatSource::Player => "player",
                    net::ChatSource::Server => "server",
                    net::ChatSource::Client => "client",
                };
                format!("{}|{}", row.text, source)
            })
            .collect::<Vec<_>>()
            .join(";");
        chat::show(&line);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const BOAT_ROWING_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let line = game::boat_rowing().map_or_else(
            || "none".into(),
            |row| format!("{}|{:?}|{:?}", row.boat_id, row.phase[0], row.phase[1]),
        );
        chat::show(&line);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const SLEEP_STATE_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let line = match game::sleep_state() {
            None => "none".into(),
            Some(game::SleepState::Awake) => "awake".into(),
            Some(game::SleepState::Sleeping { bed, elapsed_ticks }) => {
                format!("sleeping|{bed:?}|{elapsed_ticks}")
            }
            Some(game::SleepState::Waking { elapsed_ticks }) => format!("waking|{elapsed_ticks}"),
        };
        chat::show(&line);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const HAND_FRAME_NONE_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        chat::show(if input::hand_frame().is_none() {
            "none"
        } else {
            "frame"
        })
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const TITLES_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let t = net::titles();
        let field = |v: &Option<String>| v.clone().unwrap_or_else(|| "-".into());
        chat::show(&format!(
            "{}|{}|{}",
            field(&t.title),
            field(&t.subtitle),
            field(&t.action_bar)
        ));
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const BOSS_BARS_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let line = net::boss_bars()
            .iter()
            .map(|b| format!("{}|{:.2}|{}|{}", b.name, b.progress, b.color, b.overlay))
            .collect::<Vec<_>>()
            .join(",");
        chat::show(&line);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const BLOCK_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let at = |pos: (i32, i32, i32)| match net::block_id(pos.0, pos.1, pos.2) {
            Some(b) => format!("{}#{}", b.id, b.state),
            None => "air".into(),
        };
        let biome = |pos: (i32, i32, i32)| {
            world::biome(pos.0, pos.1, pos.2).unwrap_or_else(|| "none".into())
        };
        let weather = match game::weather() {
            Some(w) => format!(
                "{}/{}/{:.2}/{:.2}",
                w.raining, w.thundering, w.rain, w.thunder
            ),
            None => "none".into(),
        };
        chat::show(&format!(
            "{}|{}|{}|{}|{}",
            at((10, 64, -3)),
            at((0, 0, 0)),
            biome((10, 64, -3)),
            biome((0, 0, 0)),
            weather,
        ));
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const TIME_SINCE_REST_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let rest = world::time_since_rest().map_or_else(|| "none".into(), |t| t.to_string());
        chat::show(&rest);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const SERVER_PLAYERS_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let rows = net::server_players()
            .iter()
            .map(|p| {
                format!(
                    "{}|{}|{}|{}|{}|{}",
                    p.uuid, p.name, p.latency, p.game_mode, p.dimension, p.permission
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        chat::show(&rows);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const PLAYER_CHANNELS_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| chat::show(&net::player_channels(0x1234).join(",")),
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const PLAYER_CLIENT_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let line = net::player_client(0x1234)
            .map(|c| {
                format!(
                    "{}|{}|{}|{}|{}|{}|{}|{:?}",
                    c.brand,
                    c.language,
                    c.view_distance,
                    c.chat_visibility,
                    c.main_hand,
                    c.particle_status,
                    c.sent_chunks,
                    c.wire_bytes
                )
            })
            .unwrap_or_else(|| "none".to_owned());
        chat::show(&line);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

extern "C" fn take(ctx: *mut c_void, bytes: *const u8, len: usize) {
    // SAFETY: `ctx` is the test's Vec, `bytes` live for the callback.
    unsafe { (*ctx.cast::<Vec<u8>>()).extend_from_slice(std::slice::from_raw_parts(bytes, len)) };
}

fn tab_players() -> Vec<net::Player> {
    vec![
        net::Player {
            uuid: 1,
            name: "Alice".into(),
            game_mode: 1,
            latency: 42,
            me: true,
            display_name: None,
        },
        net::Player {
            uuid: 2,
            name: "Bob".into(),
            game_mode: 0,
            latency: -1,
            me: false,
            display_name: Some("[ADMIN] Bob".into()),
        },
    ]
}

fn connected_players() -> Vec<net::ServerPlayer> {
    vec![
        net::ServerPlayer {
            uuid: 0x1234,
            name: "Alice".into(),
            latency: 42,
            game_mode: 1,
            dimension: "minecraft:overworld".into(),
            permission: 4,
        },
        net::ServerPlayer {
            uuid: 0xabcd,
            name: "Bob".into(),
            latency: -1,
            game_mode: 3,
            dimension: "minecraft:the_end".into(),
            permission: 0,
        },
    ]
}

fn broadcast_chat_lines() -> Vec<net::ServerChatLine> {
    vec![
        net::ServerChatLine {
            uuid: 0x1234,
            name: "Alice".into(),
            permission: 4,
            text: "hello".into(),
        },
        net::ServerChatLine {
            uuid: 0xabcd,
            name: "Bob".into(),
            permission: 0,
            text: "world".into(),
        },
    ]
}

extern "C" fn server_chat_atlas(
    ctx: *mut c_void,
    kind: u32,
    req: *const u8,
    len: usize,
    reply: wire::ReplyFn,
    reply_ctx: *mut c_void,
) {
    if kind == net::SERVER_CHAT_READ {
        let bytes = postcard::to_allocvec(&broadcast_chat_lines()).unwrap();
        reply(reply_ctx, bytes.as_ptr(), bytes.len());
    } else {
        atlas(ctx, kind, req, len, reply, reply_ctx);
    }
}

extern "C" fn server_players_atlas(
    ctx: *mut c_void,
    kind: u32,
    req: *const u8,
    len: usize,
    reply: wire::ReplyFn,
    reply_ctx: *mut c_void,
) {
    if kind == net::SERVER_PLAYERS_READ {
        let bytes = postcard::to_allocvec(&connected_players()).unwrap();
        reply(reply_ctx, bytes.as_ptr(), bytes.len());
    } else {
        atlas(ctx, kind, req, len, reply, reply_ctx);
    }
}

extern "C" fn server_list_name_atlas(
    ctx: *mut c_void,
    kind: u32,
    req: *const u8,
    len: usize,
    reply: wire::ReplyFn,
    reply_ctx: *mut c_void,
) {
    if kind == net::SERVER_LIST_NAME_READ {
        let bytes = unsafe { std::slice::from_raw_parts(req, len) };
        let uuid: u128 = postcard::from_bytes(bytes).expect("the host asks about one player");
        let name = (uuid == 0x1234).then(|| "[ADMIN] Bob".to_owned());
        let bytes = postcard::to_allocvec(&name).unwrap();
        reply(reply_ctx, bytes.as_ptr(), bytes.len());
    } else {
        atlas(ctx, kind, req, len, reply, reply_ctx);
    }
}

extern "C" fn server_nickname_atlas(
    ctx: *mut c_void,
    kind: u32,
    req: *const u8,
    len: usize,
    reply: wire::ReplyFn,
    reply_ctx: *mut c_void,
) {
    if kind == net::SERVER_NICKNAME_READ {
        let bytes = unsafe { std::slice::from_raw_parts(req, len) };
        let uuid: u128 = postcard::from_bytes(bytes).expect("the host asks about one player");
        let name = (uuid == 0x1234).then(|| "Count Bob".to_owned());
        let bytes = postcard::to_allocvec(&name).unwrap();
        reply(reply_ctx, bytes.as_ptr(), bytes.len());
    } else {
        atlas(ctx, kind, req, len, reply, reply_ctx);
    }
}

extern "C" fn server_display_name_atlas(
    ctx: *mut c_void,
    kind: u32,
    req: *const u8,
    len: usize,
    reply: wire::ReplyFn,
    reply_ctx: *mut c_void,
) {
    if kind == net::SERVER_DISPLAY_NAME_READ {
        let bytes = unsafe { std::slice::from_raw_parts(req, len) };
        let uuid: u128 = postcard::from_bytes(bytes).expect("the host asks about one player");
        let name = (uuid == 0x1234).then(|| "Count Bob".to_owned());
        let bytes = postcard::to_allocvec(&name).unwrap();
        reply(reply_ctx, bytes.as_ptr(), bytes.len());
    } else {
        atlas(ctx, kind, req, len, reply, reply_ctx);
    }
}

extern "C" fn server_list_latency_atlas(
    ctx: *mut c_void,
    kind: u32,
    req: *const u8,
    len: usize,
    reply: wire::ReplyFn,
    reply_ctx: *mut c_void,
) {
    if kind == net::SERVER_LIST_LATENCY_READ {
        let bytes = unsafe { std::slice::from_raw_parts(req, len) };
        let uuid: u128 = postcard::from_bytes(bytes).expect("the host asks about one player");
        let latency = (uuid == 0x1234).then_some(250);
        let bytes = postcard::to_allocvec(&latency).unwrap();
        reply(reply_ctx, bytes.as_ptr(), bytes.len());
    } else {
        atlas(ctx, kind, req, len, reply, reply_ctx);
    }
}

extern "C" fn server_list_order_atlas(
    ctx: *mut c_void,
    kind: u32,
    req: *const u8,
    len: usize,
    reply: wire::ReplyFn,
    reply_ctx: *mut c_void,
) {
    if kind == net::SERVER_LIST_ORDER_READ {
        let bytes = unsafe { std::slice::from_raw_parts(req, len) };
        let uuid: u128 = postcard::from_bytes(bytes).expect("the host asks about one player");
        let order = (uuid == 0x1234).then_some(4);
        let bytes = postcard::to_allocvec(&order).unwrap();
        reply(reply_ctx, bytes.as_ptr(), bytes.len());
    } else {
        atlas(ctx, kind, req, len, reply, reply_ctx);
    }
}

extern "C" fn player_channels_atlas(
    ctx: *mut c_void,
    kind: u32,
    req: *const u8,
    len: usize,
    reply: wire::ReplyFn,
    reply_ctx: *mut c_void,
) {
    if kind == net::PLAYER_CHANNELS_READ {
        let bytes = unsafe { std::slice::from_raw_parts(req, len) };
        let uuid: u128 = postcard::from_bytes(bytes).expect("the host asks about one player");
        let channels = if uuid == 0x1234 {
            vec!["cells:state".to_owned(), "voice:talk".to_owned()]
        } else {
            Vec::new()
        };
        let bytes = postcard::to_allocvec(&channels).unwrap();
        reply(reply_ctx, bytes.as_ptr(), bytes.len());
    } else {
        atlas(ctx, kind, req, len, reply, reply_ctx);
    }
}

extern "C" fn player_client_atlas(
    ctx: *mut c_void,
    kind: u32,
    req: *const u8,
    len: usize,
    reply: wire::ReplyFn,
    reply_ctx: *mut c_void,
) {
    if kind == net::PLAYER_CLIENT_READ {
        let bytes = unsafe { std::slice::from_raw_parts(req, len) };
        let uuid: u128 = postcard::from_bytes(bytes).expect("the host asks about one player");
        let client = (uuid == 0x1234).then_some(net::PlayerClient {
            brand: "fabric".into(),
            language: "en_us".into(),
            view_distance: 12,
            chat_visibility: 1,
            main_hand: 1,
            particle_status: 2,
            sent_chunks: 441,
            wire_bytes: Some((1234, 5678)),
        });
        let bytes = postcard::to_allocvec(&client).unwrap();
        reply(reply_ctx, bytes.as_ptr(), bytes.len());
    } else {
        atlas(ctx, kind, req, len, reply, reply_ctx);
    }
}

extern "C" fn legacy_player_list_atlas(
    _ctx: *mut c_void,
    kind: u32,
    _req: *const u8,
    _len: usize,
    reply: wire::ReplyFn,
    reply_ctx: *mut c_void,
) {
    if kind == wire::PLAYERS_READ {
        let bytes = wire::encode_players_v1(tab_players());
        reply(reply_ctx, bytes.as_ptr(), bytes.len());
    }
}

extern "C" fn legacy_tab_atlas(
    _ctx: *mut c_void,
    kind: u32,
    _req: *const u8,
    _len: usize,
    reply: wire::ReplyFn,
    reply_ctx: *mut c_void,
) {
    if kind == wire::TAB_PLAYERS_READ {
        let bytes = wire::encode_tab_players_v1(vec![net::TabPlayer {
            uuid: 2,
            name: "Bob".into(),
            display_name: Some("[ADMIN] Bob".into()),
            drawn_name: "[ADMIN] Bob".into(),
            team: None,
            game_mode: 0,
            latency: 30,
            me: false,
            spectator: false,
            list_order: 7,
        }]);
        reply(reply_ctx, bytes.as_ptr(), bytes.len());
    }
}

extern "C" fn waking_atlas(
    _ctx: *mut c_void,
    kind: u32,
    _req: *const u8,
    _len: usize,
    reply: wire::ReplyFn,
    reply_ctx: *mut c_void,
) {
    if kind == wire::SLEEP_STATE_READ {
        let bytes =
            postcard::to_allocvec(&Some(game::SleepState::Waking { elapsed_ticks: 9 })).unwrap();
        reply(reply_ctx, bytes.as_ptr(), bytes.len());
    }
}

extern "C" fn atlas(
    _ctx: *mut c_void,
    kind: u32,
    req: *const u8,
    len: usize,
    reply: wire::ReplyFn,
    reply_ctx: *mut c_void,
) {
    // SAFETY: the SDK keeps the request bytes alive for the callback.
    let query = unsafe { std::slice::from_raw_parts(req, len) };
    let out = match kind {
        wire::RESOURCE_READ => {
            let id: &str = postcard::from_bytes(query).unwrap();
            let bytes = (id == "demo:animations/player.animation.json").then_some(b"{}".as_slice());
            postcard::to_allocvec(&bytes).unwrap()
        }
        wire::RESOURCE_LIST => {
            let (namespace, directory): (&str, &str) = postcard::from_bytes(query).unwrap();
            let ids = if (namespace, directory) == ("demo", "animations") {
                vec!["demo:animations/player.animation.json"]
            } else {
                Vec::new()
            };
            postcard::to_allocvec(&ids).unwrap()
        }
        wire::BLOCK_READ => {
            let pos: (i32, i32, i32) = postcard::from_bytes(query).unwrap();
            let block = (pos == (10, 64, -3)).then_some(net::Block {
                id: "minecraft:stone".into(),
                state: 1,
            });
            postcard::to_allocvec(&block).unwrap()
        }
        wire::BIOME_READ => {
            let pos: (i32, i32, i32) = postcard::from_bytes(query).unwrap();
            let biome = (pos == (10, 64, -3)).then(|| "minecraft:badlands".to_owned());
            postcard::to_allocvec(&biome).unwrap()
        }
        wire::WEATHER_READ => {
            assert!(query.is_empty());
            postcard::to_allocvec(&Some(game::Weather {
                raining: true,
                thundering: false,
                rain: 0.75,
                thunder: 0.0,
            }))
            .unwrap()
        }
        wire::CAMERA_READ => postcard::to_allocvec(&Some(camera::State {
            position: [1.0, 2.0, 3.0],
            yaw: 60.0,
            pitch: -10.0,
            fov: 62.5,
            perspective: camera::Perspective::ThirdPersonBack,
            third_person_distance: Some(3.25),
            hurt_ticks: 4,
            hurt_yaw: 120.0,
        }))
        .unwrap(),
        wire::MOTION_READ => {
            assert!(query.is_empty());
            postcard::to_allocvec(&Some((
                [0.125_f64, -0.75, 0.25],
                3.5_f64,
                false,
                true,
                false,
            )))
            .unwrap()
        }
        wire::INVENTORY_READ => {
            use horizon_mod_sdk::inventory::{
                Inventory, Menu, Query, Slot, Stack, TooltipLine, TooltipSpan,
            };
            let query: Query = postcard::from_bytes(query).unwrap();
            match query {
                Query::Inventory => {
                    let stack = Stack {
                        id: "minecraft:diamond_pickaxe".into(),
                        count: 1,
                        damage: 5,
                        max_damage: 1561,
                        enchantments: vec![("minecraft:fortune".into(), 3)],
                        stored_enchantments: Vec::new(),
                    };
                    postcard::to_allocvec(&Some(Inventory {
                        slots: vec![Some(stack), None],
                        armor: [None, None, None, None],
                        offhand: None,
                        selected_hotbar: 0,
                    }))
                    .unwrap()
                }
                Query::Menu => postcard::to_allocvec(&Some(Menu {
                    kind: Some("minecraft:chest".into()),
                    slots: vec![(0, None)],
                    carried: None,
                }))
                .unwrap(),
                Query::Tooltip(Slot::Armor(0)) => postcard::to_allocvec(&vec![TooltipLine {
                    text: "Diamond Helmet".into(),
                    argb: 0xff_ff_ff_ff,
                }])
                .unwrap(),
                Query::Tooltip(_) => postcard::to_allocvec(&Vec::<TooltipLine>::new()).unwrap(),
                Query::StyledTooltip(Slot::Inventory(0)) => {
                    postcard::to_allocvec(&vec![vec![TooltipSpan {
                        text: "Sharp".into(),
                        argb: 0xff33_00ff,
                        shadow_argb: Some(0xff00_0000),
                        font: Some("minecraft:default".into()),
                        bold: true,
                        italic: false,
                        underlined: true,
                        strikethrough: false,
                        obfuscated: true,
                    }]])
                    .unwrap()
                }
                Query::StyledTooltip(_) => {
                    postcard::to_allocvec(&Vec::<Vec<TooltipSpan>>::new()).unwrap()
                }
                Query::Components(slot) => {
                    let patch = match slot {
                        Slot::Carried => Some(r#"{"minecraft:custom_data":{quest:7}}"#),
                        Slot::Inventory(0) => Some("{}"),
                        _ => None,
                    };
                    postcard::to_allocvec(&patch).unwrap()
                }
            }
        }
        wire::EFFECTS_READ => postcard::to_allocvec(&vec![game::StatusEffect {
            id: "minecraft:speed".into(),
            remaining_ticks: Some(40),
            amplifier: 1,
            ambient: false,
            show_particles: true,
            show_icon: true,
        }])
        .unwrap(),
        wire::PLAYERS_WITH_DISPLAY_NAMES_READ => postcard::to_allocvec(&tab_players()).unwrap(),
        wire::SCOREBOARD_READ => postcard::to_allocvec(&Some(net::Scoreboard {
            objective: "obj".into(),
            title: "Server".into(),
            rows: vec![
                net::SidebarRow {
                    name: "Alice".into(),
                    score: "10".into(),
                },
                net::SidebarRow {
                    name: "Bob".into(),
                    score: "3".into(),
                },
            ],
        }))
        .unwrap(),
        wire::TEAMS_READ => postcard::to_allocvec(&vec![
            net::Team {
                name: "blue".into(),
                display_name: "Blue".into(),
                color: Some("blue".into()),
                prefix: "[B] ".into(),
                suffix: "".into(),
                players: vec!["Alice".into(), "Bob".into()],
            },
            net::Team {
                name: "spec".into(),
                display_name: "spec".into(),
                color: None,
                prefix: "".into(),
                suffix: " [S]".into(),
                players: vec!["Carol".into()],
            },
        ])
        .unwrap(),
        wire::OBJECTIVES_READ => postcard::to_allocvec(&vec![
            net::Objective {
                name: "money".into(),
                title: "Coins".into(),
                slot: Some("sidebar".into()),
            },
            net::Objective {
                name: "kills".into(),
                title: "Kills".into(),
                slot: Some("sidebar.team.red".into()),
            },
        ])
        .unwrap(),
        wire::OBJECTIVE_SCORES_READ => {
            let name: String = postcard::from_bytes(query).unwrap();
            let rows = if name == "money" {
                Some(vec![
                    net::ObjectiveScore {
                        name: "Bob".into(),
                        score: "30".into(),
                    },
                    net::ObjectiveScore {
                        name: "Alice".into(),
                        score: "10".into(),
                    },
                ])
            } else {
                None
            };
            postcard::to_allocvec(&rows).unwrap()
        }
        wire::SERVER_ADDRESS_READ => {
            postcard::to_allocvec(&"example.org:25565".to_string()).unwrap()
        }
        wire::CONNECTION_READ => postcard::to_allocvec(&Some(net::Connection {
            view_distance: 10,
            simulation_distance: 6,
            secure_chat: true,
        }))
        .unwrap(),
        wire::CHANNELS_READ => {
            assert!(query.is_empty());
            postcard::to_allocvec(&vec![
                "fabric:registry/sync".to_owned(),
                "voxy:info".to_owned(),
            ])
            .unwrap()
        }
        net::ENTITIES_WITH_NAME_READ => {
            assert!(query.is_empty());
            let item = net::Entity {
                id: 7,
                kind: "minecraft:item".into(),
                position: [-2.0, 70.5, 9.0],
                name: None,
            };
            let zombie = net::Entity {
                id: 42,
                kind: "minecraft:zombie".into(),
                position: [1.5, 64.0, -3.5],
                name: Some("Zed".into()),
            };
            postcard::to_allocvec(&vec![item, zombie]).unwrap()
        }
        net::SERVER_LINKS_READ => {
            assert!(query.is_empty());
            postcard::to_allocvec(&vec![
                net::ServerLink {
                    label: "Bug Report".into(),
                    kind: Some(0),
                    url: "https://bugs.example.org".into(),
                },
                net::ServerLink {
                    label: "Discord".into(),
                    kind: None,
                    url: "https://discord.example.org/invite".into(),
                },
            ])
            .unwrap()
        }
        net::CHAT_ROWS_READ => {
            assert!(query.is_empty());
            postcard::to_allocvec(&vec![
                net::ChatRow {
                    text: "<Bob> hello".into(),
                    source: net::ChatSource::Player,
                },
                net::ChatRow {
                    text: "Welcome".into(),
                    source: net::ChatSource::Server,
                },
                net::ChatRow {
                    text: "Local note".into(),
                    source: net::ChatSource::Client,
                },
            ])
            .unwrap()
        }
        wire::STAT_READ => {
            let (kind, key): (String, String) = postcard::from_bytes(query).unwrap();
            let value = (kind == "minecraft:custom" && key == "minecraft:jump").then_some(42);
            postcard::to_allocvec(&value).unwrap()
        }
        wire::TIME_SINCE_REST_READ => {
            assert!(query.is_empty());
            postcard::to_allocvec(&Some(1200_u32)).unwrap()
        }
        wire::HUD_LAYERS_READ => postcard::to_allocvec(&vec![
            hud::VanillaLayer::Hotbar,
            hud::VanillaLayer::PlayerHealth,
        ])
        .unwrap(),
        wire::TAB_PLAYERS_READ => wire::encode_tab_players_v1(vec![net::TabPlayer {
            uuid: 2,
            name: "Bob".into(),
            display_name: Some("[ADMIN] Bob".into()),
            drawn_name: "[ADMIN] Bob".into(),
            team: None,
            game_mode: 0,
            latency: 30,
            me: false,
            spectator: false,
            list_order: 7,
        }]),
        wire::TAB_PLAYERS_WITH_ORDER_READ => postcard::to_allocvec(&vec![net::TabPlayer {
            uuid: 2,
            name: "Bob".into(),
            display_name: Some("[ADMIN] Bob".into()),
            drawn_name: "[ADMIN] Bob".into(),
            team: None,
            game_mode: 0,
            latency: 30,
            me: false,
            spectator: false,
            list_order: 7,
        }])
        .unwrap(),
        wire::TAB_ROWS_READ => postcard::to_allocvec(&vec![net::TabRow {
            uuid: 2,
            drawn_name: "[ADMIN] Bob".into(),
            spectator: false,
            latency: 30,
            ping_icon: true,
            ping_sprite: "icon/ping_5".into(),
            head: true,
            face: Some("skins/abc".into()),
            hat: true,
            score: Some(net::ScoreCell {
                text: Some("12".into()),
                value: 12,
            }),
        }])
        .unwrap(),
        wire::TITLES_READ => postcard::to_allocvec(&net::Titles {
            title: Some("Welcome".into()),
            subtitle: None,
            action_bar: Some("Ready".into()),
        })
        .unwrap(),
        wire::SERVER_INFO_READ => postcard::to_allocvec(&Some(net::ServerInfo {
            permission: 2,
            difficulty: 3,
            difficulty_locked: true,
            border: Some(net::WorldBorder {
                center: [100.0, -200.0],
                size: 500.0,
                target_size: 250.0,
                remaining_ticks: 40,
                status: "shrinking".into(),
            }),
        }))
        .unwrap(),
        wire::BOSS_BARS_READ => postcard::to_allocvec(&vec![
            net::BossBar {
                name: "Ender Dragon".into(),
                progress: 0.5,
                color: "pink".into(),
                overlay: "progress".into(),
            },
            net::BossBar {
                name: "Raid".into(),
                progress: 1.0,
                color: "red".into(),
                overlay: "notched_10".into(),
            },
        ])
        .unwrap(),
        wire::HAND_STATE_READ => {
            use horizon_mod_sdk::input::{HandState, HandSwing, HandUse};

            postcard::to_allocvec(&Some(HandState {
                main_hand_left: true,
                equip_height: [0.75, 1.0],
                swing: Some(HandSwing {
                    hand: render::Hand::Main,
                    progress: 0.5,
                    duration_ticks: 6,
                }),
                using: Some(HandUse {
                    hand: render::Hand::Off,
                    item_id: "minecraft:apple".into(),
                    elapsed_ticks: 8,
                    remaining_ticks: Some(24),
                }),
            }))
            .unwrap()
        }
        wire::HAND_FRAME_READ => {
            use horizon_mod_sdk::input::{HandFrame, HeldItem};

            postcard::to_allocvec(&Some(HandFrame {
                equip_height: [0.875, 1.0],
                swing_progress: [0.375, 0.0],
                items: [
                    None,
                    Some(HeldItem {
                        id: "minecraft:apple".into(),
                        count: 1,
                        slot: 40,
                        custom_name: None,
                        custom_data: None,
                    }),
                ],
            }))
            .unwrap()
        }
        wire::BOAT_ROWING_READ => postcard::to_allocvec(&Some(game::BoatRowing {
            boat_id: 42,
            phase: [Some(0.25), None],
        }))
        .unwrap(),
        wire::SLEEP_STATE_READ => postcard::to_allocvec(&Some(game::SleepState::Sleeping {
            bed: [10, 64, -3],
            elapsed_ticks: 45,
        }))
        .unwrap(),
        wire::ACTION_HELD_READ => {
            let action: &str = postcard::from_bytes(query).unwrap();
            postcard::to_allocvec(&(action == "key.attack")).unwrap()
        }
        net::SERVER_MODE_READ => postcard::to_allocvec(&true).unwrap(),
        net::SERVERBOUND_READY_READ => postcard::to_allocvec(&true).unwrap(),
        wire::CLIPBOARD_READ => Vec::new(),
        _ => vec![0],
    };
    reply(reply_ctx, out.as_ptr(), out.len());
}

extern "C" fn client_window_atlas(
    ctx: *mut c_void,
    kind: u32,
    req: *const u8,
    len: usize,
    reply: wire::ReplyFn,
    reply_ctx: *mut c_void,
) {
    if kind == net::SERVER_MODE_READ {
        let out = postcard::to_allocvec(&false).unwrap();
        reply(reply_ctx, out.as_ptr(), out.len());
    } else {
        atlas(ctx, kind, req, len, reply, reply_ctx);
    }
}

extern "C" fn not_joined_atlas(
    ctx: *mut c_void,
    kind: u32,
    req: *const u8,
    len: usize,
    reply: wire::ReplyFn,
    reply_ctx: *mut c_void,
) {
    if kind == net::SERVERBOUND_READY_READ {
        let out = postcard::to_allocvec(&false).unwrap();
        reply(reply_ctx, out.as_ptr(), out.len());
    } else {
        atlas(ctx, kind, req, len, reply, reply_ctx);
    }
}

extern "C" fn joined_send_state_atlas(
    ctx: *mut c_void,
    kind: u32,
    req: *const u8,
    len: usize,
    reply: wire::ReplyFn,
    reply_ctx: *mut c_void,
) {
    if kind == net::SEND_STATE_READ {
        let out = postcard::to_allocvec(&net::SendState {
            server: Server::Integrated,
            mod_net: true,
        })
        .unwrap();
        reply(reply_ctx, out.as_ptr(), out.len());
    } else {
        atlas(ctx, kind, req, len, reply, reply_ctx);
    }
}

extern "C" fn old_host_atlas(
    ctx: *mut c_void,
    kind: u32,
    req: *const u8,
    len: usize,
    reply: wire::ReplyFn,
    reply_ctx: *mut c_void,
) {
    if matches!(kind, net::SERVER_MODE_READ | net::SERVERBOUND_READY_READ) {
        let out: [u8; 0] = [];
        reply(reply_ctx, out.as_ptr(), 0);
    } else if matches!(
        kind,
        wire::CHANNELS_READ
            | wire::ENTITIES_READ
            | net::ENTITIES_WITH_NAME_READ
            | net::SERVER_LINKS_READ
            | net::CHAT_ROWS_READ
            | net::SERVER_PLAYERS_READ
            | net::SERVER_CHAT_READ
    ) {
        let out = [0u8];
        reply(reply_ctx, out.as_ptr(), out.len());
    } else {
        atlas(ctx, kind, req, len, reply, reply_ctx);
    }
}

extern "C" fn entities_v1_atlas(
    ctx: *mut c_void,
    kind: u32,
    req: *const u8,
    len: usize,
    reply: wire::ReplyFn,
    reply_ctx: *mut c_void,
) {
    if kind == net::ENTITIES_WITH_NAME_READ {
        let out: [u8; 0] = [];
        reply(reply_ctx, out.as_ptr(), 0);
    } else if kind == wire::ENTITIES_READ {
        let out = postcard::to_allocvec(&vec![
            (7, "minecraft:item".to_owned(), [-2.0, 70.5, 9.0]),
            (42, "minecraft:zombie".to_owned(), [1.5, 64.0, -3.5]),
        ])
        .unwrap();
        reply(reply_ctx, out.as_ptr(), out.len());
    } else {
        atlas(ctx, kind, req, len, reply, reply_ctx);
    }
}

fn call_with(exports: &__host::Exports, req: &Request, version: u32) -> wire::Reply {
    call_with_atlas(exports, req, version, atlas)
}

fn call_with_atlas(
    exports: &__host::Exports,
    req: &Request,
    version: u32,
    atlas: wire::AtlasFn,
) -> wire::Reply {
    let bytes = postcard::to_allocvec(req).unwrap();
    let mut out = Vec::new();
    let call = SdkCall {
        version,
        req: bytes.as_ptr(),
        len: bytes.len(),
        reply: take,
        reply_ctx: (&raw mut out).cast(),
        atlas,
        atlas_ctx: std::ptr::null_mut(),
        atlas_version: 0,
    };
    wire::serve(exports, &call);
    postcard::from_bytes(&out).unwrap()
}

fn call_with_atlas_version(
    exports: &__host::Exports,
    req: &Request,
    version: u32,
    atlas_version: u64,
) -> wire::Reply {
    let bytes = postcard::to_allocvec(req).unwrap();
    let mut out = Vec::new();
    let call = SdkCall {
        version,
        req: bytes.as_ptr(),
        len: bytes.len(),
        reply: take,
        reply_ctx: (&raw mut out).cast(),
        atlas,
        atlas_ctx: std::ptr::null_mut(),
        atlas_version,
    };
    wire::serve(exports, &call);
    postcard::from_bytes(&out).unwrap()
}

fn call(req: &Request, version: u32) -> wire::Reply {
    call_with(&EXPORTS, req, version)
}

fn request(call: Call, input: Input) -> Request {
    Request { call, input }
}

#[test]
fn the_mod_answers_every_call_the_game_makes() {
    assert_eq!(wire::VERSION, 2);
    CALLS.with(|c| c.borrow_mut().clear());

    let init = call(
        &request(
            Call::Init {
                id: "demo".into(),
                name: "Demo".into(),
                data_dir: "/tmp/unused".into(),
            },
            Input::default(),
        ),
        wire::VERSION,
    );
    assert_eq!(
        init.init,
        Some(Ok(Registration::new().on_tick().on_frame().command("wave")))
    );
    assert!(init.logs.iter().any(|(_, line)| line == "v1 init"));

    let snapshot = __host::Snapshot {
        player: Some(game::Player {
            x: 1.5,
            ..game::Player::default()
        }),
        ..__host::Snapshot::default()
    };
    let tick = call(
        &request(
            Call::Tick(17),
            Input {
                snapshot: Some(snapshot),
                ..Input::default()
            },
        ),
        wire::VERSION,
    );
    let (corner, lines) = tick.panel.unwrap();
    assert_eq!(corner, hud::Corner::TopLeft);
    assert_eq!(lines[0].text, "1.5");
    assert_eq!(lines[0].color, 0x33_44_55);

    let frame = call(&request(Call::Frame(0.25), Input::default()), wire::VERSION);
    assert_eq!(
        frame.out,
        [
            __host::Output::Chat {
                name: "Demo".into(),
                text: "frame ran".into()
            },
            __host::Output::HandPose {
                hand: render::Hand::Main,
                pose: [0.5, -0.25, 0.125, 12.0, -24.0, 36.0, 1.25]
            },
            __host::Output::ItemPose {
                hand: render::Hand::Off,
                pose: [-0.5, 0.25, -0.125, -12.0, 24.0, -36.0, 0.75]
            },
            __host::Output::ArmPose {
                hand: render::Hand::Main,
                pose: [0.25, -0.5, 0.75, -6.0, 12.0, -18.0, 1.5]
            }
        ]
    );

    let command = call(
        &request(
            Call::Command {
                name: "wave".into(),
                args: "now".into(),
            },
            Input::default(),
        ),
        wire::VERSION,
    );
    assert_eq!(command.command, Some(Ok(Some("wave now".into()))));

    call(
        &request(Call::Chat("hi".into()), Input::default()),
        wire::VERSION,
    );
    call(&request(Call::Sync, Input::default()), wire::VERSION);

    assert_eq!(
        CALLS.with(|c| c.borrow().clone()),
        [
            "init",
            "tick:17",
            "frame:0.2",
            "command:wave:now",
            "chat:hi",
        ]
    );
}

/// A mod asks for incoming chat by registering `on_chat`; the host reads that flag back from
/// the Init reply and only then sends `Call::Chat`, whose line reaches the mod's handler.
#[test]
fn on_chat_registers_the_flag_and_a_chat_call_reaches_the_mod() {
    thread_local! {
        static CHAT: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }
    let exports = __host::Exports {
        init: || Ok(Registration::new().on_chat()),
        tick: |_| {},
        frame: |_| {},
        command: |_, _| Err("none".into()),
        chat: |text| CHAT.with(|c| c.borrow_mut().push(text.to_owned())),
        player_chat: |_| {},
        plugin_message: |_, _| {},
        chat_info: |_| {},
        disconnect: |_| {},
        server_plugin_message: |_, _, _| {},
        incoming_chat: |_| {},
        server_player_joined: |_, _| {},
        server_player_left: |_, _| {},
    };
    let init = call_with(
        &exports,
        &request(
            Call::Init {
                id: "reader".into(),
                name: "Reader".into(),
                data_dir: "/tmp/unused".into(),
            },
            Input::default(),
        ),
        wire::VERSION,
    );
    let registration = init.init.expect("init ran").expect("init ok");
    assert!(registration.chat, "on_chat sets the flag the host gates on");
    assert!(!registration.tick && !registration.frame);

    call_with(
        &exports,
        &request(Call::Chat("Alice: hello".into()), Input::default()),
        wire::VERSION,
    );
    assert_eq!(CHAT.with(|c| c.borrow().clone()), ["Alice: hello"]);
}

#[test]
fn a_tick_reads_block_and_texture_sprites_through_the_atlas() {
    use horizon_mod_sdk::atlas;

    fn sprite() -> atlas::Sprite {
        atlas::Sprite {
            array: 1,
            layer: 7,
            animated: false,
            cutout: true,
        }
    }

    extern "C" fn sprites_atlas(
        _ctx: *mut c_void,
        kind: u32,
        req: *const u8,
        len: usize,
        reply: wire::ReplyFn,
        reply_ctx: *mut c_void,
    ) {
        let bytes = unsafe { std::slice::from_raw_parts(req, len) };
        let names: Vec<String> = postcard::from_bytes(bytes).unwrap();
        assert_eq!(names.len(), 2);
        assert_eq!(names[0], "minecraft:stone");
        assert_eq!(names[1], "missing");
        let out = match kind {
            0 => postcard::to_allocvec(&vec![
                Some(atlas::BlockFaces {
                    sides: vec![vec![atlas::Face {
                        sprite: sprite(),
                        rect: (0.0, 0.0, 1.0, 1.0),
                        inset: 0.5,
                        uv: (0.0, 0.0, 1.0, 1.0, 2.0, 2.0),
                        tint: atlas::Tint::Fixed(0x112233),
                        translucent: false,
                    }]],
                    particle: Some(sprite()),
                    cube: true,
                }),
                None,
            ])
            .unwrap(),
            1 => postcard::to_allocvec(&vec![Some(sprite()), None]).unwrap(),
            _ => vec![0],
        };
        reply(reply_ctx, out.as_ptr(), out.len());
    }

    const SPRITES: __host::Exports = __host::Exports {
        tick: |_| {
            let names = vec!["minecraft:stone".to_owned(), "missing".to_owned()];
            let blocks = atlas::block_sprites(&names);
            assert_eq!(blocks.len(), 2);
            assert!(blocks[1].is_none());
            let block = blocks[0].as_ref().unwrap();
            assert!(block.cube);
            assert_eq!(block.particle, Some(sprite()));
            assert_eq!(block.sides.len(), 1);
            assert_eq!(block.sides[0].len(), 1);
            assert_eq!(block.sides[0][0].sprite, sprite());
            assert_eq!(block.sides[0][0].rect, (0.0, 0.0, 1.0, 1.0));
            assert_eq!(block.sides[0][0].inset, 0.5);
            assert_eq!(block.sides[0][0].uv, (0.0, 0.0, 1.0, 1.0, 2.0, 2.0));
            assert_eq!(block.sides[0][0].tint, atlas::Tint::Fixed(0x112233));
            assert!(!block.sides[0][0].translucent);

            let textures = atlas::texture_sprites(&names);
            assert_eq!(textures, vec![Some(sprite()), None]);
            assert_eq!(atlas::resources_version(), 17);
        },
        ..EXPORTS
    };
    let bytes = postcard::to_allocvec(&request(Call::Tick(1), Input::default())).unwrap();
    let mut out = Vec::new();
    let call = SdkCall {
        version: wire::VERSION,
        req: bytes.as_ptr(),
        len: bytes.len(),
        reply: take,
        reply_ctx: (&raw mut out).cast(),
        atlas: sprites_atlas,
        atlas_ctx: std::ptr::null_mut(),
        atlas_version: 17,
    };
    wire::serve(&SPRITES, &call);
    let reply: wire::Reply = postcard::from_bytes(&out).unwrap();
    assert!(!reply.panicked);
}

#[allow(dead_code)]
#[derive(serde::Deserialize)]
struct V1Input {
    snapshot: Option<serde::de::IgnoredAny>,
    events: Vec<serde::de::IgnoredAny>,
    typed: Vec<serde::de::IgnoredAny>,
    cursor: Option<Option<serde::de::IgnoredAny>>,
    surface: Vec<serde::de::IgnoredAny>,
    columns: Vec<serde::de::IgnoredAny>,
    screen_closed: bool,
    post_have: (u64, u64),
}

#[test]
fn a_frame_publishes_a_first_person_hand_pose() {
    let reply = call(&request(Call::Frame(0.25), Input::default()), wire::VERSION);
    assert!(reply.out.contains(&__host::Output::HandPose {
        hand: render::Hand::Main,
        pose: [0.5, -0.25, 0.125, 12.0, -24.0, 36.0, 1.25]
    }));
}

#[test]
fn a_frame_publishes_a_first_person_item_pose() {
    let reply = call(&request(Call::Frame(0.25), Input::default()), wire::VERSION);
    assert!(reply.out.contains(&__host::Output::ItemPose {
        hand: render::Hand::Off,
        pose: [-0.5, 0.25, -0.125, -12.0, 24.0, -36.0, 0.75]
    }));
}

#[test]
fn a_frame_publishes_a_first_person_arm_pose() {
    let reply = call(&request(Call::Frame(0.25), Input::default()), wire::VERSION);
    assert!(reply.out.contains(&__host::Output::ArmPose {
        hand: render::Hand::Main,
        pose: [0.25, -0.5, 0.75, -6.0, 12.0, -18.0, 1.5]
    }));
}

#[test]
fn a_frame_publishes_one_named_arm_part_pose() {
    let reply = call_with(
        &ARM_PART_EXPORTS,
        &request(Call::Frame(0.25), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.contains(&__host::Output::ArmPartPose {
        hand: render::Hand::Main,
        part: "right_sleeve".into(),
        pose: [0.25, -0.5, 0.75, -6.0, 12.0, -18.0, 1.0, 1.0, 1.0],
    }));
}

#[test]
fn a_frame_publishes_one_held_item_layer_pose() {
    let reply = call_with(
        &ITEM_PART_EXPORTS,
        &request(Call::Frame(0.25), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.contains(&__host::Output::ItemPartPose(
        render::Hand::Off,
        1,
        [0.25, -0.5, 0.75, -6.0, 12.0, -18.0, 1.0, 2.0, 0.5],
    )));
}

#[test]
fn a_frame_publishes_each_hands_glint_choice() {
    let reply = call_with(
        &GLINT_EXPORTS,
        &request(Call::Frame(0.25), Input::default()),
        wire::VERSION,
    );
    assert!(
        reply
            .out
            .contains(&__host::Output::ItemGlint(render::Hand::Main, Some(true)))
    );
    assert!(
        reply
            .out
            .contains(&__host::Output::ItemGlint(render::Hand::Off, Some(false)))
    );
}

#[test]
fn a_frame_can_restore_vanilla_glint_for_one_hand() {
    let reply = call_with(
        &GLINT_RESTORE_EXPORTS,
        &request(Call::Frame(0.25), Input::default()),
        wire::VERSION,
    );
    assert!(
        reply
            .out
            .contains(&__host::Output::ItemGlint(render::Hand::Main, None))
    );
    assert!(
        reply
            .out
            .contains(&__host::Output::ItemGlint(render::Hand::Off, Some(true)))
    );
}

#[test]
fn a_frame_publishes_each_hands_tint_choice() {
    let reply = call_with(
        &ITEM_TINT_EXPORTS,
        &request(Call::Frame(0.25), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.contains(&__host::Output::ItemTint(
        render::Hand::Main,
        Some(0x80FF_0080)
    )));
    assert!(
        reply
            .out
            .contains(&__host::Output::ItemTint(render::Hand::Off, None))
    );
}

const HELD_ITEM_LAYER_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        render::held_item_layer(render::Hand::Main, "mymod:view", Some(0x80FF_0080), true);
        render::held_item_layer(render::Hand::Main, "no_namespace", None, false);
        render::held_item_layer(render::Hand::Main, "mymod:", None, false);
        render::held_item_layer(render::Hand::Main, "my mod:view", None, false);
        render::held_item_layer(render::Hand::Off, &"x".repeat(129), None, false);
        render::held_item_layer(render::Hand::Off, "mymod:cover", None, false);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

#[test]
fn a_frame_publishes_held_item_layers_for_both_hands() {
    let reply = call_with(
        &HELD_ITEM_LAYER_EXPORTS,
        &request(Call::Frame(0.25), Input::default()),
        wire::VERSION,
    );
    let layers: Vec<_> = reply
        .out
        .iter()
        .filter_map(|out| match out {
            __host::Output::HeldItemLayer { hand, item, .. } => Some((*hand, item.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(
        layers,
        vec![
            (render::Hand::Main, "mymod:view"),
            (render::Hand::Off, "mymod:cover")
        ]
    );
    assert!(reply.out.contains(&__host::Output::HeldItemLayer {
        hand: render::Hand::Main,
        item: "mymod:view".to_owned(),
        color: Some(0x80FF_0080),
        full_bright: true,
    }));
    assert!(reply.out.contains(&__host::Output::HeldItemLayer {
        hand: render::Hand::Off,
        item: "mymod:cover".to_owned(),
        color: None,
        full_bright: false,
    }));
}

const HELD_ITEM_LAYER_POSE_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new().on_frame()),
    tick: |_| {},
    frame: |_| {
        render::held_item_layer(render::Hand::Main, "mymod:view", None, false);
        render::held_item_layer(render::Hand::Main, "mymod:cover", None, false);
        render::held_item_layer(render::Hand::Off, "mymod:off", None, false);
        render::held_item_layer_pose(render::Hand::Main, 1, [0.5, 0.0, 0.0, 0.0, 90.0, 0.0, 2.0]);
        render::held_item_layer_pose(render::Hand::Off, 0, [0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
        render::held_item_layer_pose(render::Hand::Main, 40, [1.0; 7]);
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

#[test]
fn a_frame_publishes_poses_for_extra_held_item_layers() {
    let reply = call_with(
        &HELD_ITEM_LAYER_POSE_EXPORTS,
        &request(Call::Frame(0.25), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert!(reply.out.contains(&__host::Output::HeldItemLayerPose(
        render::Hand::Main,
        1,
        [0.5, 0.0, 0.0, 0.0, 90.0, 0.0, 2.0],
    )));
    assert!(reply.out.contains(&__host::Output::HeldItemLayerPose(
        render::Hand::Off,
        0,
        [0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
    )));
    assert!(
        !reply
            .out
            .iter()
            .any(|out| matches!(out, __host::Output::HeldItemLayerPose(_, 40, _)))
    );
}

#[test]
fn a_frame_publishes_each_hands_swing_progress() {
    let reply = call_with(
        &SWING_PROGRESS_EXPORTS,
        &request(Call::Frame(0.25), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.contains(&__host::Output::SwingProgress(
        render::Hand::Main,
        Some(0.25)
    )));
    assert!(
        reply
            .out
            .contains(&__host::Output::SwingProgress(render::Hand::Off, None))
    );
}

#[test]
fn a_frame_publishes_each_hands_equip_progress_and_ignores_bad_values() {
    let reply = call_with(
        &EQUIP_PROGRESS_EXPORTS,
        &request(Call::Frame(0.25), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert_eq!(
        reply.out,
        vec![
            __host::Output::EquipProgress(render::Hand::Main, Some(0.0)),
            __host::Output::EquipProgress(render::Hand::Off, Some(1.0)),
            __host::Output::EquipProgress(render::Hand::Off, None),
        ]
    );
}

#[test]
fn a_frame_publishes_a_use_animation_and_a_vanilla_restore() {
    let reply = call_with(
        &USE_ANIMATION_EXPORTS,
        &request(Call::Frame(0.25), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.contains(&__host::Output::UseAnimation(
        render::Hand::Main,
        Some(render::UseAnimation::Spyglass)
    )));
    assert!(
        reply
            .out
            .contains(&__host::Output::UseAnimation(render::Hand::Off, None))
    );
}

#[test]
fn a_frame_publishes_each_hands_held_item_model() {
    let reply = call_with(
        &HELD_ITEM_MODEL_EXPORTS,
        &request(Call::Frame(0.25), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.contains(&__host::Output::HeldItemModel(
        render::Hand::Main,
        Some("mymod:view_model".to_owned())
    )));
    assert!(
        reply
            .out
            .contains(&__host::Output::HeldItemModel(render::Hand::Off, None))
    );
}

#[test]
fn a_frame_can_hide_one_hand_and_show_the_other() {
    let reply = call_with(
        &HAND_VISIBLE_EXPORTS,
        &request(Call::Frame(0.25), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.contains(&__host::Output::HandVisible {
        hand: render::Hand::Main,
        visible: false,
    }));
    assert!(reply.out.contains(&__host::Output::HandVisible {
        hand: render::Hand::Off,
        visible: true,
    }));
}

#[test]
fn a_frame_can_hide_an_item_without_hiding_the_arm() {
    let reply = call_with(
        &VIEW_PARTS_EXPORTS,
        &request(Call::Frame(0.25), Input::default()),
        wire::VERSION,
    );
    assert!(
        reply
            .out
            .contains(&__host::Output::ItemVisible(render::Hand::Main, false))
    );
    assert!(
        reply
            .out
            .contains(&__host::Output::ArmVisible(render::Hand::Main, true))
    );
    assert!(
        reply
            .out
            .contains(&__host::Output::ItemVisible(render::Hand::Off, true))
    );
    assert!(
        reply
            .out
            .contains(&__host::Output::ArmVisible(render::Hand::Off, false))
    );
}

#[test]
fn a_v1_frame_publishes_hand_layers_and_drops_unknown_parts() {
    let reply = call_with(
        &HAND_LAYER_EXPORTS,
        &request(Call::Frame(0.25), Input::default()),
        wire::VERSION,
    );
    let layers: Vec<_> = reply
        .out
        .iter()
        .filter_map(|output| match output {
            __host::Output::HandLayer {
                hand,
                model,
                texture,
                color,
                full_bright,
            } => Some((
                *hand,
                model.as_str(),
                texture.as_str(),
                *color,
                *full_bright,
            )),
            _ => None,
        })
        .collect();
    assert_eq!(
        layers,
        vec![
            (
                render::Hand::Main,
                "right_arm",
                "entity/cape",
                Some(0x80FF_0080),
                true,
            ),
            (render::Hand::Off, "left_arm", "entity/cape", None, false,),
            (
                render::Hand::Main,
                "right_sleeve",
                "entity/sleeve",
                None,
                false,
            ),
        ]
    );
}

#[test]
fn a_v1_frame_can_hide_a_vanilla_hud_layer_and_show_another() {
    let reply = call_with(
        &LAYER_VISIBLE_EXPORTS,
        &request(Call::Frame(0.25), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.contains(&__host::Output::HudLayerVisible {
        layer: "minecraft:scoreboard_sidebar".to_owned(),
        visible: false,
    }));
    assert!(reply.out.contains(&__host::Output::HudLayerVisible {
        layer: "minecraft:boss_overlay".to_owned(),
        visible: true,
    }));
}

#[test]
fn a_v1_frame_publishes_entity_tints_and_a_restore() {
    let reply = call_with(
        &TINT_EXPORTS,
        &request(Call::Frame(0.25), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.contains(&__host::Output::EntityTint {
        entity_id: 41,
        color: Some(0x80FF_8040),
    }));
    assert!(reply.out.contains(&__host::Output::EntityTint {
        entity_id: 42,
        color: None
    }));
}

#[test]
fn a_v1_frame_publishes_entity_visibility_and_a_restore() {
    let reply = call_with(
        &ENTITY_VISIBLE_EXPORTS,
        &request(Call::Frame(0.25), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.contains(&__host::Output::EntityVisible {
        entity_id: 41,
        visible: false,
    }));
    assert!(reply.out.contains(&__host::Output::EntityVisible {
        entity_id: 42,
        visible: true,
    }));
}

#[test]
fn a_v1_frame_publishes_entity_layers() {
    let reply = call_with(
        &LAYER_EXPORTS,
        &request(Call::Frame(0.25), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.contains(&__host::Output::EntityLayer {
        entity_id: 41,
        model: "humanoid".to_owned(),
        texture: "entity/cape".to_owned(),
        color: Some(0x40FF_0080),
        full_bright: true,
    }));
    assert!(reply.out.contains(&__host::Output::EntityLayer {
        entity_id: 42,
        model: "humanoid".to_owned(),
        texture: "entity/cape".to_owned(),
        color: None,
        full_bright: false,
    }));
    assert!(reply.out.contains(&__host::Output::EntityGlow {
        entity_id: 43,
        texture: "entity/cape".to_owned(),
        color: Some(0x40FF_0080),
    }));
    assert!(
        !reply
            .out
            .iter()
            .any(|out| matches!(out, __host::Output::EntityGlow { entity_id: 44, .. }))
    );
}

#[test]
fn a_v1_frame_publishes_named_entity_part_poses() {
    let reply = call_with(
        &PART_POSE_EXPORTS,
        &request(Call::Frame(0.25), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert!(reply.out.contains(&__host::Output::EntityPartPose {
        entity_id: 41,
        part: "right_arm".to_owned(),
        pose: [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 1.5, 2.0, 0.5],
    }));
    assert!(reply.out.contains(&__host::Output::EntityPartPose {
        entity_id: 42,
        part: "head".to_owned(),
        pose: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
    }));
}

#[test]
fn a_v1_request_keeps_its_original_byte_prefix() {
    const SYNC_V1: &[u8] = &[5, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    let bytes = postcard::to_allocvec(&request(Call::Sync, Input::default())).unwrap();
    assert!(bytes.starts_with(SYNC_V1), "{bytes:?}");
}

#[test]
fn a_v1_mod_decodes_an_input_with_the_appended_field() {
    let bytes = postcard::to_allocvec(&Input::default()).unwrap();
    let old: V1Input = postcard::from_bytes(&bytes).unwrap();
    assert!(!old.screen_closed);
    assert_eq!(old.post_have, (0, 0));
}

#[test]
fn a_call_from_another_wire_version_never_runs_the_mod() {
    CALLS.with(|c| c.borrow_mut().clear());
    let reply = call(&request(Call::Tick(1), Input::default()), wire::VERSION + 1);
    assert!(reply.panicked);
    assert!(CALLS.with(|c| c.borrow().is_empty()));
}

#[test]
fn a_frame_publishes_the_world_pass_and_can_take_it_away() {
    __host::with(|s| {
        s.post_source = None;
        s.post_params = None;
        s.post_data = None;
    });
    let init = call_with(
        &WORLD_POST_EXPORTS,
        &request(
            Call::Init {
                id: "world-pass".into(),
                name: "World pass".into(),
                data_dir: "/tmp/unused".into(),
            },
            Input::default(),
        ),
        wire::VERSION,
    );
    assert_eq!(init.init, Some(Ok(Registration::new().on_frame())));

    let first = call_with(
        &WORLD_POST_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    let post = first.post.expect("a world pass");
    assert_ne!(post.hash, 0);
    assert_eq!(post.source.as_deref(), Some(WORLD_POST_SOURCE));
    let params = post.params.expect("world pass params");
    assert_eq!(params[0], 0.125);
    assert_eq!(params[1], 0.0);
    assert_eq!(post.data.as_deref(), Some(&[3, 5, 8][..]));
    assert_eq!(post.data_version, 1);
    assert!(!post.no_data);

    let again = call_with(
        &WORLD_POST_EXPORTS,
        &request(
            Call::Frame(0.2),
            Input {
                post_have: (post.hash, post.data_version),
                ..Input::default()
            },
        ),
        wire::VERSION,
    );
    let again = again.post.expect("a world pass after the frame");
    assert_eq!(again.hash, post.hash);
    assert!(again.source.is_none());
    assert!(again.data.is_none());
    assert!(!again.no_data);

    let cleared = call_with(
        &CLEAR_WORLD_POST_EXPORTS,
        &request(
            Call::Frame(0.3),
            Input {
                post_have: (post.hash, post.data_version),
                ..Input::default()
            },
        ),
        wire::VERSION,
    );
    assert!(cleared.post.is_none());
}

fn hand_post(reply: &wire::Reply) -> &__host::Output {
    reply
        .out
        .iter()
        .find(|o| matches!(o, __host::Output::HandPost { .. }))
        .expect("a hand post")
}

#[test]
fn a_frame_publishes_the_after_hand_pass_and_outline() {
    __host::with(|s| {
        s.hand_post_source = None;
        s.hand_post_params = None;
        s.hand_post_data = None;
    });
    let init = call_with(
        &AFTER_HAND_EXPORTS,
        &request(
            Call::Init {
                id: "after-hand".into(),
                name: "After hand".into(),
                data_dir: "/tmp/unused".into(),
            },
            Input::default(),
        ),
        wire::VERSION,
    );
    assert_eq!(init.init, Some(Ok(Registration::new().on_frame())));

    let first = call_with(
        &AFTER_HAND_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    let __host::Output::HandPost {
        hash,
        source,
        params,
        data_version,
        data,
        no_data,
        clear,
    } = hand_post(&first)
    else {
        panic!("a hand post");
    };
    assert_eq!(source.as_deref(), Some(AFTER_HAND_SOURCE));
    let params = params.as_ref().unwrap();
    assert_eq!(params[0], 0.25);
    assert_eq!(params[1], 0.75);
    assert_eq!(data.as_deref(), Some(&[7, 9][..]));
    assert_eq!(*data_version, 1);
    assert!(!no_data && !clear);
    assert!(first.out.contains(&__host::Output::EntityOutline {
        entity_id: 12,
        color: Some(0x22_33_44),
    }));
    assert!(first.out.contains(&__host::Output::EntityTint {
        entity_id: 12,
        color: Some(0x80FF_8040),
    }));

    let again = call_with(
        &AFTER_HAND_EXPORTS,
        &request(
            Call::Frame(0.2),
            Input {
                hand_post_have: (*hash, *data_version),
                ..Input::default()
            },
        ),
        wire::VERSION,
    );
    let __host::Output::HandPost {
        source,
        data,
        clear,
        ..
    } = hand_post(&again)
    else {
        panic!("a hand post");
    };
    assert!(source.is_none());
    assert!(data.is_none());
    assert!(!clear);
}

#[test]
fn a_frame_can_take_the_after_hand_pass_away() {
    __host::with(|s| {
        s.hand_post_source = None;
        s.hand_post_params = None;
        s.hand_post_data = None;
    });
    call_with(
        &CLEAR_HAND_EXPORTS,
        &request(
            Call::Init {
                id: "clear-hand".into(),
                name: "Clear hand".into(),
                data_dir: "/tmp/unused".into(),
            },
            Input::default(),
        ),
        wire::VERSION,
    );
    let reply = call_with(
        &CLEAR_HAND_EXPORTS,
        &request(
            Call::Frame(0.1),
            Input {
                hand_post_have: (3, 4),
                ..Input::default()
            },
        ),
        wire::VERSION,
    );
    let __host::Output::HandPost { clear, .. } = hand_post(&reply) else {
        panic!("a hand post");
    };
    assert!(clear);
}

fn hud_pre(reply: &wire::Reply) -> &__host::Output {
    reply
        .out
        .iter()
        .find(|o| matches!(o, __host::Output::HudPre { .. }))
        .expect("a pass before the HUD")
}

fn hud_post(reply: &wire::Reply) -> &__host::Output {
    reply
        .out
        .iter()
        .find(|o| matches!(o, __host::Output::HudPost { .. }))
        .expect("a pass after the HUD")
}

#[test]
fn a_frame_publishes_the_pass_before_the_hud() {
    __host::with(|s| {
        s.hud_pre_source = None;
        s.hud_pre_params = None;
        s.hud_pre_data = None;
        s.hud_pre_sent = None;
    });
    let first = call_with(
        &HUD_PRE_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    let __host::Output::HudPre {
        hash,
        source,
        params,
        data_version,
        data,
        no_data,
        clear,
    } = hud_pre(&first)
    else {
        panic!("a pass before the HUD");
    };
    assert_eq!(source.as_deref(), Some(HUD_PRE_SOURCE));
    let params = params.as_ref().unwrap();
    assert_eq!(params[0], 0.4);
    assert_eq!(data.as_deref(), Some(&[11, 13][..]));
    assert_eq!(*data_version, 1);
    assert!(!no_data && !clear);

    let again = call_with(
        &HUD_PRE_EXPORTS,
        &request(Call::Frame(0.2), Input::default()),
        wire::VERSION,
    );
    let __host::Output::HudPre { source, data, .. } = hud_pre(&again) else {
        panic!("a pass before the HUD");
    };
    assert!(source.is_none() && data.is_none());
    assert!(*hash != 0);
}

#[test]
fn a_frame_can_take_the_pass_before_the_hud_away() {
    __host::with(|s| {
        s.hud_pre_source = None;
        s.hud_pre_params = None;
        s.hud_pre_data = None;
        s.hud_pre_sent = Some((7, 9));
    });
    let reply = call_with(
        &CLEAR_HUD_PRE_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    let __host::Output::HudPre { clear, .. } = hud_pre(&reply) else {
        panic!("a pass before the HUD");
    };
    assert!(clear);
}

#[test]
fn a_frame_publishes_the_pass_after_the_hud() {
    __host::with(|s| {
        s.hud_post_source = None;
        s.hud_post_params = None;
        s.hud_post_data = None;
        s.hud_post_sent = None;
    });
    let first = call_with(
        &HUD_POST_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    let __host::Output::HudPost {
        hash,
        source,
        params,
        data_version,
        data,
        no_data,
        clear,
    } = hud_post(&first)
    else {
        panic!("a pass after the HUD");
    };
    assert_eq!(source.as_deref(), Some(HUD_POST_SOURCE));
    assert_eq!(params.as_ref().unwrap()[0], 0.6);
    assert_eq!(data.as_deref(), Some(&[17, 19][..]));
    assert_eq!(*data_version, 1);
    assert!(!no_data && !clear);

    let again = call_with(
        &HUD_POST_EXPORTS,
        &request(Call::Frame(0.2), Input::default()),
        wire::VERSION,
    );
    let __host::Output::HudPost { source, data, .. } = hud_post(&again) else {
        panic!("a pass after the HUD");
    };
    assert!(source.is_none() && data.is_none());
    assert!(*hash != 0);
}

#[test]
fn a_frame_can_take_the_pass_after_the_hud_away() {
    __host::with(|s| {
        s.hud_post_source = None;
        s.hud_post_params = None;
        s.hud_post_data = None;
        s.hud_post_sent = Some((7, 9));
    });
    let reply = call_with(
        &CLEAR_HUD_POST_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    let __host::Output::HudPost { clear, .. } = hud_post(&reply) else {
        panic!("a pass after the HUD");
    };
    assert!(clear);
}

#[test]
fn the_world_hand_and_hud_passes_keep_their_own_slots() {
    __host::with(|s| {
        s.post_source = None;
        s.post_params = None;
        s.post_data = None;
        s.hand_post_source = None;
        s.hand_post_params = None;
        s.hand_post_data = None;
        s.hud_pre_source = None;
        s.hud_pre_params = None;
        s.hud_pre_data = None;
        s.hud_pre_sent = None;
        s.hud_post_source = None;
        s.hud_post_params = None;
        s.hud_post_data = None;
        s.hud_post_sent = None;
    });

    let frame = call_with(
        &THREE_PASSES_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    let world = frame.post.as_ref().expect("a pass over the world");
    assert_eq!(world.source.as_deref(), Some("fn world() {}"));
    assert_eq!(world.params.unwrap()[2], 0.75);
    let __host::Output::HandPost {
        hash,
        source,
        data_version,
        clear,
        ..
    } = hand_post(&frame)
    else {
        panic!("a pass after the hand");
    };
    assert_eq!(source.as_deref(), Some("fn hand() {}"));
    assert!(!clear);
    let have_hand = (*hash, *data_version);
    let __host::Output::HudPre {
        source,
        data,
        clear,
        ..
    } = hud_pre(&frame)
    else {
        panic!("a pass before the HUD");
    };
    assert_eq!(source.as_deref(), Some("fn hud() {}"));
    assert_eq!(data.as_deref(), Some(&[3, 5][..]));
    assert!(!clear);
    let __host::Output::HudPost {
        source,
        data,
        clear,
        ..
    } = hud_post(&frame)
    else {
        panic!("a pass after the HUD");
    };
    assert_eq!(source.as_deref(), Some("fn hud_post() {}"));
    assert_eq!(data.as_deref(), Some(&[7, 9][..]));
    assert!(!clear);

    let cleared = call_with(
        &CLEAR_HAND_ONLY_EXPORTS,
        &request(
            Call::Frame(0.2),
            Input {
                hand_post_have: have_hand,
                ..Input::default()
            },
        ),
        wire::VERSION,
    );
    assert!(cleared.post.is_some());
    let __host::Output::HandPost { clear, .. } = hand_post(&cleared) else {
        panic!("a pass after the hand");
    };
    assert!(clear);
    let __host::Output::HudPre {
        source,
        data,
        clear,
        ..
    } = hud_pre(&cleared)
    else {
        panic!("a pass before the HUD");
    };
    assert!(source.is_none() && data.is_none());
    assert!(!clear);
    let __host::Output::HudPost { source, clear, .. } = hud_post(&cleared) else {
        panic!("a pass after the HUD");
    };
    assert!(source.is_none());
    assert!(!clear);
}

fn translucent(reply: &wire::Reply) -> &__host::Output {
    reply
        .out
        .iter()
        .find(|o| matches!(o, __host::Output::Translucent { .. }))
        .expect("a pass after translucent terrain")
}

fn world_pre(reply: &wire::Reply) -> &__host::Output {
    reply
        .out
        .iter()
        .find(|o| matches!(o, __host::Output::WorldPre { .. }))
        .expect("a pass before the world")
}

#[test]
fn a_frame_publishes_the_pass_before_the_world() {
    __host::with(|s| {
        s.world_pre_source = None;
        s.world_pre_params = None;
        s.world_pre_data = None;
        s.world_pre_sent = None;
    });
    let first = call_with(
        &WORLD_PRE_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    let __host::Output::WorldPre {
        hash,
        source,
        params,
        data_version,
        data,
        no_data,
        clear,
    } = world_pre(&first)
    else {
        panic!("a pass before the world");
    };
    assert_eq!(source.as_deref(), Some(WORLD_PRE_SOURCE));
    assert_eq!(params.as_ref().unwrap()[0], 0.2);
    assert_eq!(data.as_deref(), Some(&[1, 2, 3][..]));
    assert_eq!(*data_version, 1);
    assert!(!no_data && !clear);

    let again = call_with(
        &WORLD_PRE_EXPORTS,
        &request(Call::Frame(0.2), Input::default()),
        wire::VERSION,
    );
    let __host::Output::WorldPre { source, data, .. } = world_pre(&again) else {
        panic!("a pass before the world");
    };
    assert!(source.is_none() && data.is_none());
    assert!(*hash != 0);
}

#[test]
fn a_frame_can_take_the_pass_before_the_world_away() {
    __host::with(|s| {
        s.world_pre_source = None;
        s.world_pre_params = None;
        s.world_pre_data = None;
        s.world_pre_sent = Some((7, 9));
    });
    let reply = call_with(
        &CLEAR_WORLD_PRE_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    let __host::Output::WorldPre { clear, .. } = world_pre(&reply) else {
        panic!("a pass before the world");
    };
    assert!(clear);
}

#[test]
fn a_frame_publishes_the_pass_after_translucent_terrain() {
    __host::with(|s| {
        s.translucent_source = None;
        s.translucent_params = None;
        s.translucent_data = None;
        s.translucent_sent = None;
    });
    let first = call_with(
        &TRANSLUCENT_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    let __host::Output::Translucent {
        hash,
        source,
        params,
        data_version,
        data,
        no_data,
        clear,
    } = translucent(&first)
    else {
        panic!("a pass after translucent terrain");
    };
    assert_eq!(source.as_deref(), Some(TRANSLUCENT_SOURCE));
    assert_eq!(params.as_ref().unwrap()[0], 0.8);
    assert_eq!(params.as_ref().unwrap()[1], 0.0);
    assert_eq!(data.as_deref(), Some(&[23, 29][..]));
    assert_eq!(*data_version, 1);
    assert!(!no_data && !clear);

    let again = call_with(
        &TRANSLUCENT_EXPORTS,
        &request(Call::Frame(0.2), Input::default()),
        wire::VERSION,
    );
    let __host::Output::Translucent { source, data, .. } = translucent(&again) else {
        panic!("a pass after translucent terrain");
    };
    assert!(source.is_none() && data.is_none());
    assert!(*hash != 0);
}

#[test]
fn clearing_the_translucent_pass_leaves_the_other_passes_alone() {
    __host::with(|s| {
        s.post_source = None;
        s.post_params = None;
        s.post_data = None;
        s.hand_post_source = None;
        s.hand_post_params = None;
        s.hand_post_data = None;
        s.hud_post_source = None;
        s.hud_post_params = None;
        s.hud_post_data = None;
        s.hud_post_sent = None;
        s.translucent_source = None;
        s.translucent_params = None;
        s.translucent_data = None;
        s.translucent_sent = Some((7, 9));
    });
    let reply = call_with(
        &CLEAR_TRANSLUCENT_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert_eq!(
        reply.post.as_ref().unwrap().source.as_deref(),
        Some("fn world() {}")
    );
    let __host::Output::HandPost { source, .. } = hand_post(&reply) else {
        panic!("a pass after the hand");
    };
    assert_eq!(source.as_deref(), Some("fn hand() {}"));
    let __host::Output::HudPost { source, .. } = hud_post(&reply) else {
        panic!("a pass after the HUD");
    };
    assert_eq!(source.as_deref(), Some("fn hud() {}"));
    let __host::Output::Translucent { clear, .. } = translucent(&reply) else {
        panic!("a pass after translucent terrain");
    };
    assert!(clear);
}

#[test]
fn a_frame_publishes_network_and_clipboard_requests() {
    __host::with(|s| {
        s.snapshot.server = Server::Integrated;
        s.snapshot.mod_net = true;
    });
    let reply = call_with(
        &NET_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.contains(&__host::Output::Tell {
        target: None,
        text: "hi".into(),
    }));
    assert!(reply.out.contains(&__host::Output::ModNet {
        channel: "cells:state".into(),
        data: vec![1],
    }));
    assert!(reply.out.contains(&__host::Output::RawNet {
        channel: "my:channel".into(),
        data: vec![2],
    }));
    assert!(reply.out.contains(&__host::Output::RawNet {
        channel: "minecraft:register".into(),
        data: b"cells:ready\0".to_vec(),
    }));
    assert!(reply.out.contains(&__host::Output::Clipboard {
        text: "copy".into(),
    }));
    assert!(reply.out.contains(&__host::Output::OpenChat {
        text: "/tp ".into(),
    }));
}

#[test]
fn a_frame_sends_with_the_live_state_after_the_snapshot_lags() {
    __host::with(|s| {
        s.snapshot.server = Server::None;
        s.snapshot.mod_net = false;
    });
    let reply = call_with_atlas(
        &NET_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        joined_send_state_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.contains(&__host::Output::Tell {
        target: None,
        text: "hi".into(),
    }));
    assert!(reply.out.contains(&__host::Output::ModNet {
        channel: "cells:state".into(),
        data: vec![1],
    }));
    assert!(reply.out.contains(&__host::Output::RawNet {
        channel: "my:channel".into(),
        data: vec![2],
    }));
    assert!(reply.out.contains(&__host::Output::RawNet {
        channel: "minecraft:register".into(),
        data: b"cells:ready\0".to_vec(),
    }));
}

#[test]
fn a_connection_still_joining_queues_no_plugin_packets() {
    use horizon_mod_sdk::Server;

    __host::with(|s| {
        s.snapshot.server = Server::Integrated;
        s.snapshot.mod_net = true;
    });
    let reply = call_with_atlas(
        &WAITING_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        not_joined_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.is_empty());
}

#[test]
fn an_old_host_keeps_sending_plugin_packets_before_join() {
    use horizon_mod_sdk::Server;

    __host::with(|s| {
        s.snapshot.server = Server::Integrated;
        s.snapshot.mod_net = true;
    });
    let reply = call_with_atlas(
        &NET_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        old_host_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.contains(&__host::Output::Tell {
        target: None,
        text: "hi".into(),
    }));
    assert!(reply.out.contains(&__host::Output::ModNet {
        channel: "cells:state".into(),
        data: vec![1],
    }));
    assert!(reply.out.contains(&__host::Output::RawNet {
        channel: "my:channel".into(),
        data: vec![2],
    }));
}

#[test]
fn a_frame_withdraws_registered_channels_from_the_server() {
    __host::with(|s| s.snapshot.server = Server::Integrated);
    let reply = call_with(
        &UNREGISTER_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert_eq!(
        reply.out,
        [
            __host::Output::RawNet {
                channel: "minecraft:unregister".into(),
                data: b"cells:ready\0".to_vec(),
            },
            __host::Output::RawNet {
                channel: "minecraft:unregister".into(),
                data: b"cells:state\0cells:recipe\0".to_vec(),
            },
        ]
    );
}

#[test]
fn a_frame_registers_several_plugin_channels_with_one_packet() {
    __host::with(|s| s.snapshot.server = Server::Integrated);
    let reply = call_with(
        &REGISTER_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert_eq!(
        reply.out,
        [__host::Output::RawNet {
            channel: "minecraft:register".into(),
            data: b"mymod:ready\0mymod:state\0".to_vec(),
        }]
    );
}

#[test]
fn an_outgoing_chat_call_carries_the_mods_answer() {
    let cancel = call_with(
        &CHAT_EXPORTS,
        &request(Call::PlayerChat("/secret".into()), Input::default()),
        wire::VERSION,
    );
    assert_eq!(
        cancel.out,
        [__host::Output::ChatAct {
            action: chat::Action::Cancel
        }]
    );
    let rewrite = call_with(
        &CHAT_EXPORTS,
        &request(Call::PlayerChat("a bad idea".into()), Input::default()),
        wire::VERSION,
    );
    assert_eq!(
        rewrite.out,
        [__host::Output::ChatAct {
            action: chat::Action::Replace("a good idea".into())
        }]
    );
}

#[test]
fn an_incoming_chat_call_carries_the_mods_answer() {
    let cancel = call_with(
        &INCOMING_CHAT_EXPORTS,
        &request(Call::IncomingChat("a spam line".into()), Input::default()),
        wire::VERSION,
    );
    assert_eq!(
        cancel.out,
        [__host::Output::ChatAct {
            action: chat::Action::Cancel
        }]
    );
    let rewrite = call_with(
        &INCOMING_CHAT_EXPORTS,
        &request(Call::IncomingChat("a bad line".into()), Input::default()),
        wire::VERSION,
    );
    assert_eq!(
        rewrite.out,
        [__host::Output::ChatAct {
            action: chat::Action::Replace("a good line".into())
        }]
    );
}

const INCOMING_CHAT_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {},
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |text| {
        if text.contains("spam") {
            chat::intercept(chat::Action::Cancel);
        } else {
            chat::intercept(chat::Action::Replace(text.replace("bad", "good")));
        }
    },
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const PLUGIN_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {},
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |channel, data| {
        note(format!("{channel}:{}", data.len()));
    },
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

const CHAT_INFO_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {},
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |line| {
        note(format!(
            "{}/{}/{}/{} {}",
            line.system, line.overlay, line.sender, line.chat_type, line.text
        ));
    },
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

#[test]
fn a_chat_info_call_reaches_an_opted_in_mod_with_its_fields() {
    let line = chat::ChatLine {
        text: "<Bob> hi".into(),
        system: false,
        overlay: false,
        sender: "123e4567-e89b-12d3-a456-426614174000".into(),
        chat_type: "minecraft:chat".into(),
    };
    let _ = call_with(
        &CHAT_INFO_EXPORTS,
        &request(Call::ChatInfo(line.clone()), Input::default()),
        wire::VERSION,
    );
    assert_eq!(
        CALLS.with(|c| c.borrow().last().cloned()),
        Some("false/false/123e4567-e89b-12d3-a456-426614174000/minecraft:chat <Bob> hi".into())
    );
}

#[test]
fn a_plugin_message_reaches_an_opted_in_mod() {
    let _ = call_with(
        &PLUGIN_EXPORTS,
        &request(
            Call::PluginMessage {
                channel: "bungee:main".into(),
                data: vec![9, 8, 7],
            },
            Input::default(),
        ),
        wire::VERSION,
    );
    assert_eq!(
        CALLS.with(|c| c.borrow().last().cloned()),
        Some("bungee:main:3".into())
    );
}

#[test]
fn a_frame_reads_the_player_list() {
    let reply = call_with(
        &PLAYERS_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "2:Alice:[ADMIN] Bob"
    )));
}

#[test]
fn legacy_player_list_keeps_the_original_records() {
    #[derive(Debug, PartialEq, serde::Deserialize)]
    struct OldPlayer {
        uuid: u128,
        name: String,
        game_mode: i32,
        latency: i32,
        me: bool,
    }

    let bytes = wire::encode_players_v1(tab_players());
    let (players, remaining) = postcard::take_from_bytes::<Vec<OldPlayer>>(&bytes).unwrap();
    assert!(remaining.is_empty());
    assert_eq!(
        players,
        [
            OldPlayer {
                uuid: 1,
                name: "Alice".into(),
                game_mode: 1,
                latency: 42,
                me: true,
            },
            OldPlayer {
                uuid: 2,
                name: "Bob".into(),
                game_mode: 0,
                latency: -1,
                me: false,
            },
        ]
    );

    let reply = call_with_atlas(
        &PLAYERS_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        legacy_player_list_atlas,
    );
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "2:Alice:"
    )));
}

#[test]
fn a_frame_reads_the_sidebar_scoreboard() {
    let reply = call_with(
        &SCOREBOARD_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "obj:Server:Alice=10,Bob=3"
    )));
}

#[test]
fn a_frame_reads_the_scoreboard_teams() {
    let reply = call_with(
        &TEAMS_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. }
            if text == "blue|Blue|blue|[B] ||Alice,Bob;spec|spec|-|| [S]|Carol"
    )));
}

#[test]
fn a_frame_reads_all_objectives_and_one_objectives_scores() {
    let reply = call_with(
        &OBJECTIVES_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. }
            if text == "money|Coins|sidebar;kills|Kills|sidebar.team.red#Bob=30,Alice=10"
    )));
}

#[test]
fn a_frame_reads_server_info_from_the_snapshot() {
    let reply = call_with(
        &SERVER_INFO_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. }
            if text == "2|3|true|100|-200|500|250|shrinking"
    )));
}

#[test]
fn a_frame_reads_the_tab_text_brand_and_latency_from_the_snapshot() {
    let snapshot = __host::Snapshot {
        tab_header: "Welcome".into(),
        tab_footer: "24 players online".into(),
        server_brand: "Paper".into(),
        latency: Some(42),
        ..__host::Snapshot::default()
    };
    let reply = call_with(
        &SERVER_TEXT_EXPORTS,
        &request(
            Call::Frame(0.1),
            Input {
                snapshot: Some(snapshot),
                ..Input::default()
            },
        ),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "Welcome|24 players online|Paper|42"
    )));

    let empty = call_with(
        &SERVER_TEXT_EXPORTS,
        &request(
            Call::Frame(0.2),
            Input {
                snapshot: Some(__host::Snapshot::default()),
                ..Input::default()
            },
        ),
        wire::VERSION,
    );
    assert!(!empty.panicked);
    assert!(empty.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "|||none"
    )));
}

#[test]
fn a_frame_reads_hud_and_debug_visibility() {
    let hidden = __host::Snapshot {
        hud_visible: false,
        debug_screen: true,
        tab_list_visible: false,
        ..__host::Snapshot::default()
    };
    let reply = call_with(
        &HUD_VISIBILITY_EXPORTS,
        &request(
            Call::Frame(0.1),
            Input {
                snapshot: Some(hidden),
                ..Input::default()
            },
        ),
        wire::VERSION,
    );
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "false|true|false"
    )));

    let shown = __host::Snapshot {
        hud_visible: true,
        debug_screen: false,
        tab_list_visible: true,
        ..__host::Snapshot::default()
    };
    let reply = call_with(
        &HUD_VISIBILITY_EXPORTS,
        &request(
            Call::Frame(0.1),
            Input {
                snapshot: Some(shown),
                ..Input::default()
            },
        ),
        wire::VERSION,
    );
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "true|false|true"
    )));
}

#[test]
fn a_frame_reads_the_flight_flag_and_the_clock_from_the_snapshot() {
    let reply = call_with(
        &FLIGHT_CLOCK_EXPORTS,
        &request(
            Call::Frame(0.1),
            Input {
                snapshot: Some(__host::Snapshot {
                    flying: true,
                    clock: Some(game::Clock {
                        game_time: 1234,
                        day_time: 8000,
                    }),
                    ..__host::Snapshot::default()
                }),
                ..Input::default()
            },
        ),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "true|1234/8000"
    )));

    let empty = call_with(
        &FLIGHT_CLOCK_EXPORTS,
        &request(
            Call::Frame(0.2),
            Input {
                snapshot: Some(__host::Snapshot::default()),
                ..Input::default()
            },
        ),
        wire::VERSION,
    );
    assert!(!empty.panicked);
    assert!(empty.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "false|none"
    )));
}

#[test]
fn a_frame_reads_the_connection_facts() {
    let reply = call_with(
        &CONNECTION_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "10|6|true"
    )));
}

#[test]
fn a_frame_reads_registered_channels_and_tracked_entities() {
    let reply = call_with(
        &SERVER_STATE_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. }
            if text == "fabric:registry/sync,voxy:info|7:minecraft:item@-2.0,70.5,9.0;42:minecraft:zombie@1.5,64.0,-3.5"
    )));
}

#[test]
fn a_frame_reads_the_custom_names_of_tracked_entities() {
    let reply = call_with(
        &NAMED_ENTITIES_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. }
            if text == "7:minecraft:item@-;42:minecraft:zombie@Zed"
    )));
}

#[test]
fn an_old_host_keeps_tracked_entities_but_loses_their_names() {
    let reply = call_with_atlas(
        &NAMED_ENTITIES_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        entities_v1_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. }
            if text == "7:minecraft:item@-;42:minecraft:zombie@-"
    )));
}

#[test]
fn an_old_host_has_no_channels_or_tracked_entities_to_report() {
    let reply = call_with_atlas(
        &SERVER_STATE_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        old_host_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "|"
    )));
}

#[test]
fn a_server_mod_reads_the_connected_players() {
    let reply = call_with_atlas(
        &SERVER_PLAYERS_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        server_players_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. }
            if text == "4660|Alice|42|1|minecraft:overworld|4,43981|Bob|-1|3|minecraft:the_end|0"
    )));
}

const SERVER_LIST_NAME_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let name = net::server_list_name(0x1234).unwrap_or_else(|| "none".into());
        let missing = net::server_list_name(0xabcd).unwrap_or_else(|| "none".into());
        chat::show(&format!("{name}|{missing}"));
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

#[test]
fn a_server_mod_reads_one_players_tab_name() {
    let reply = call_with_atlas(
        &SERVER_LIST_NAME_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        server_list_name_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "[ADMIN] Bob|none"
    )));
}

#[test]
fn an_old_host_has_no_tab_name_to_report() {
    let reply = call_with_atlas(
        &SERVER_LIST_NAME_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        old_host_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "none|none"
    )));
}

const SERVER_NICKNAME_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let name = net::server_nickname(0x1234).unwrap_or_else(|| "none".into());
        let missing = net::server_nickname(0xabcd).unwrap_or_else(|| "none".into());
        chat::show(&format!("{name}|{missing}"));
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

#[test]
fn a_server_mod_reads_one_players_nickname() {
    let reply = call_with_atlas(
        &SERVER_NICKNAME_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        server_nickname_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "Count Bob|none"
    )));
}

#[test]
fn an_old_host_has_no_nickname_to_report() {
    let reply = call_with_atlas(
        &SERVER_NICKNAME_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        old_host_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "none|none"
    )));
}

const SERVER_DISPLAY_NAME_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let name = net::server_display_name(0x1234).unwrap_or_else(|| "none".into());
        let missing = net::server_display_name(0xabcd).unwrap_or_else(|| "none".into());
        chat::show(&format!("{name}|{missing}"));
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

#[test]
fn a_server_mod_reads_one_players_chat_display_name() {
    let reply = call_with_atlas(
        &SERVER_DISPLAY_NAME_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        server_display_name_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "Count Bob|none"
    )));
}

#[test]
fn an_old_host_has_no_chat_display_name_to_report() {
    let reply = call_with_atlas(
        &SERVER_DISPLAY_NAME_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        old_host_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "none|none"
    )));
}

const SERVER_LIST_LATENCY_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let shown = net::server_list_latency(0x1234).unwrap_or(-1);
        let missing = net::server_list_latency(0xabcd).unwrap_or(-1);
        chat::show(&format!("{shown}|{missing}"));
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

#[test]
fn a_server_mod_reads_one_players_shown_tab_ping() {
    let reply = call_with_atlas(
        &SERVER_LIST_LATENCY_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        server_list_latency_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "250|-1"
    )));
}

#[test]
fn an_old_host_has_no_shown_tab_ping_to_report() {
    let reply = call_with_atlas(
        &SERVER_LIST_LATENCY_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        old_host_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "-1|-1"
    )));
}

const SERVER_LIST_ORDER_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let set = net::server_list_order(0x1234).unwrap_or(-1);
        let missing = net::server_list_order(0xabcd).unwrap_or(-1);
        chat::show(&format!("{set}|{missing}"));
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

#[test]
fn a_server_mod_reads_one_players_tab_order() {
    let reply = call_with_atlas(
        &SERVER_LIST_ORDER_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        server_list_order_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "4|-1"
    )));
}

#[test]
fn an_old_host_has_no_tab_order_to_report() {
    let reply = call_with_atlas(
        &SERVER_LIST_ORDER_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        old_host_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "-1|-1"
    )));
}

#[test]
fn a_server_mod_reads_one_players_registered_channels() {
    let reply = call_with_atlas(
        &PLAYER_CHANNELS_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        player_channels_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "cells:state,voice:talk"
    )));
}

#[test]
fn an_old_host_has_no_channels_for_a_player() {
    let reply = call_with_atlas(
        &PLAYER_CHANNELS_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        old_host_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text.is_empty()
    )));
}

#[test]
fn a_server_mod_reads_one_players_client_facts() {
    let reply = call_with_atlas(
        &PLAYER_CLIENT_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        player_client_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. }
            if text == "fabric|en_us|12|1|1|2|441|Some((1234, 5678))"
    )));
}

#[test]
fn an_old_host_has_no_client_facts_for_a_player() {
    let reply = call_with_atlas(
        &PLAYER_CLIENT_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        old_host_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "none"
    )));
}

#[test]
fn an_old_host_has_no_server_players_to_report() {
    let reply = call_with_atlas(
        &SERVER_PLAYERS_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        old_host_atlas,
    );
    assert!(!reply.panicked);
    assert!(
        reply
            .out
            .iter()
            .any(|o| matches!(o, __host::Output::Chat { text, .. } if text.is_empty()))
    );
}

extern "C" fn server_player_state_atlas(
    ctx: *mut c_void,
    kind: u32,
    req: *const u8,
    len: usize,
    reply: wire::ReplyFn,
    reply_ctx: *mut c_void,
) {
    if kind == net::SERVER_PLAYER_STATE_READ {
        let bytes = unsafe { std::slice::from_raw_parts(req, len) };
        let uuid: u128 = postcard::from_bytes(bytes).expect("the host asks about one player");
        let state = (uuid == 0x1234).then_some(net::PlayerState {
            health: 14.5,
            food: 17,
            saturation: 2.5,
            xp_level: 12,
            xp_progress: 0.25,
            sprinting: true,
            sneaking: false,
            gliding: false,
            on_ground: true,
            using_item: true,
            blocking: true,
        });
        let bytes = postcard::to_allocvec(&state).unwrap();
        reply(reply_ctx, bytes.as_ptr(), bytes.len());
    } else {
        atlas(ctx, kind, req, len, reply, reply_ctx);
    }
}

const SERVER_PLAYER_STATE_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let shown = net::server_player_state(0x1234)
            .map(|s| {
                format!(
                    "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
                    s.health,
                    s.food,
                    s.saturation,
                    s.xp_level,
                    s.xp_progress,
                    s.sprinting,
                    s.sneaking,
                    s.gliding,
                    s.on_ground,
                    s.using_item,
                    s.blocking
                )
            })
            .unwrap_or_else(|| "none".to_owned());
        let missing = net::server_player_state(0xabcd).is_none();
        chat::show(&format!("{shown}|{missing}"));
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

#[test]
fn a_server_mod_reads_one_players_body_state() {
    let reply = call_with_atlas(
        &SERVER_PLAYER_STATE_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        server_player_state_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. }
            if text == "14.5|17|2.5|12|0.25|true|false|false|true|true|true|true"
    )));
}

#[test]
fn an_old_host_has_no_server_player_state_to_report() {
    let reply = call_with_atlas(
        &SERVER_PLAYER_STATE_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        old_host_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "none|true"
    )));
}

#[test]
fn a_frame_reads_the_server_links() {
    let reply = call_with(
        &SERVER_LINKS_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. }
            if text == "Bug Report|0|https://bugs.example.org;Discord|custom|https://discord.example.org/invite"
    )));
}

#[test]
fn an_old_host_has_no_server_links_to_report() {
    let reply = call_with_atlas(
        &SERVER_LINKS_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        old_host_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text.is_empty()
    )));
}

#[test]
fn a_frame_reads_the_chat_lines_in_draw_order() {
    let reply = call_with(
        &CHAT_ROWS_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. }
            if text == "<Bob> hello|player;Welcome|server;Local note|client"
    )));
}

#[test]
fn a_host_without_chat_rows_has_nothing_to_redraw() {
    let reply = call_with_atlas(
        &CHAT_ROWS_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        old_host_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text.is_empty()
    )));
}

const STAT_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let read =
            |k: &str, key: &str| game::stat(k, key).map_or_else(|| "-".into(), |v| v.to_string());
        chat::show(&format!(
            "{}|{}",
            read("minecraft:custom", "minecraft:jump"),
            read("custom", "sneak_time")
        ));
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

#[test]
fn a_frame_reads_a_player_statistic() {
    let reply = call_with(
        &STAT_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "42|-"
    )));
}

#[test]
fn a_frame_reads_the_drawn_hud_layers() {
    let reply = call_with(
        &HUD_LAYERS_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "Hotbar,PlayerHealth"
    )));
}

#[test]
fn a_frame_reads_the_drawn_tab_list() {
    let reply = call_with(
        &TAB_PLAYERS_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "Bob|[ADMIN] Bob|7"
    )));
}

#[test]
fn a_frame_reads_the_drawn_tab_rows() {
    let reply = call_with(
        &TAB_ROWS_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. }
            if text == "[ADMIN] Bob|icon/ping_5|head|face|12|12"
    )));
}

#[test]
fn a_legacy_tab_lookup_leaves_the_list_order_at_zero() {
    let reply = call_with_atlas(
        &TAB_PLAYERS_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        legacy_tab_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "Bob|[ADMIN] Bob|0"
    )));
}

#[test]
fn a_frame_reads_the_server_address() {
    let reply = call_with(
        &SERVER_ADDRESS_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "example.org:25565"
    )));
}

#[test]
fn a_frame_reads_the_boss_bars() {
    let reply = call_with(
        &BOSS_BARS_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. }
            if text == "Ender Dragon|0.50|pink|progress,Raid|1.00|red|notched_10"
    )));
}

#[test]
fn a_frame_reads_blocks_of_the_loaded_world() {
    let reply = call_with(
        &BLOCK_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. }
            if text == "minecraft:stone#1|air|minecraft:badlands|none|true/false/0.75/0.00"
    )));
}

#[test]
fn a_frame_reads_the_time_since_rest() {
    let reply = call_with(
        &TIME_SINCE_REST_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "1200"
    )));
}

#[test]
fn a_frame_reads_title_subtitle_and_action_bar() {
    let reply = call_with(
        &TITLES_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "Welcome|-|Ready"
    )));
}

#[test]
fn a_v1_frame_publishes_block_and_light_overlays() {
    let reply = call_with(
        &OVERLAY_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.contains(&__host::Output::BlockHighlight {
        pos: [1, 2, 3],
        argb: 0xffff_0000,
        width: 2.0,
    }));
    assert!(reply.out.contains(&__host::Output::LightMarker {
        pos: [4, 5, 6],
        block: Some(3),
        sky: Some(12),
    }));
}

#[test]
fn a_v1_frame_publishes_world_primitives() {
    let reply = call_with(
        &WORLD_PRIMITIVE_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.contains(&__host::Output::WorldPrimitive {
        shape: render::WorldShape::Line {
            from: [1.0, 2.0, 3.0],
            to: [4.0, 5.0, 6.0],
            color: 0xffff_0000,
            width: 2.0,
        },
        through_walls: true,
    }));
    assert!(reply.out.contains(&__host::Output::WorldPrimitive {
        shape: render::WorldShape::FilledBox {
            min: [0.0; 3],
            max: [1.0; 3],
            color: 0x40ff_ff00,
        },
        through_walls: false,
    }));
    assert!(reply.out.contains(&__host::Output::WorldPrimitive {
        shape: render::WorldShape::BoxOutline {
            min: [8.0, 9.0, 10.0],
            max: [11.0, 12.0, 13.0],
            color: 0xff00_00ff,
            width: 4.0,
        },
        through_walls: true,
    }));
    assert!(reply.out.contains(&__host::Output::WorldPrimitive {
        shape: render::WorldShape::Beam {
            base: [1.0, 2.0, 3.0],
            height: 2048,
            color: 0xff12_3456,
        },
        through_walls: false,
    }));
    assert!(reply.out.contains(&__host::Output::WorldPrimitive {
        shape: render::WorldShape::Text {
            at: [7.0, 8.0, 9.0],
            text: "x".repeat(render::WORLD_TEXT_CHARS),
            color: 0xffff_ffff,
            scale: 1.0,
            scale_with_distance: true,
            background: true,
        },
        through_walls: false,
    }));
    assert_eq!(
        reply
            .out
            .iter()
            .filter(|o| matches!(o, __host::Output::WorldPrimitive { .. }))
            .count(),
        5
    );
}

#[test]
fn a_v1_frame_publishes_name_tags_and_particles() {
    let reply = call_with(
        &ENTITY_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(reply.out.contains(&__host::Output::NameTag {
        entity_id: 7,
        visible: Some(false),
        text: Some("ally".into()),
    }));
    assert_eq!(
        reply
            .out
            .iter()
            .filter(|o| matches!(o, __host::Output::Particle { .. }))
            .count(),
        1
    );
    assert!(reply.out.contains(&__host::Output::Particle {
        name: "mymod:spark".into(),
        at: [1.0, 2.0, 3.0],
        velocity: [4.0, 5.0, 6.0],
    }));
    assert!(reply.out.contains(&__host::Output::ParticleVisible(
        "minecraft:rain".into(),
        false
    )));
}

#[test]
fn tick_state_and_held_input_are_visible_until_the_next_snapshot() {
    const PLAYER: __host::Exports = __host::Exports {
        tick: |_| {
            let p = game::player_state().unwrap();
            assert!(p.swimming && p.sleeping && p.in_water);
            assert!(p.falling && p.fall_flying && p.sneaking && p.sprinting);
            assert!(p.crawling && p.riding);
            assert_eq!(p.rowing, [true, false]);
            let offhand = p.offhand.unwrap();
            assert_eq!(offhand.id, "minecraft:shield");
            assert_eq!(offhand.count, 1);
            assert_eq!(offhand.slot, 45);
            assert_eq!(p.attack_strength, 0.5);
            assert_eq!(p.time_since_rest, Some(29));
            assert!(horizon_mod_sdk::input::key_held("key.mouse.left"));
        },
        frame: |_| {
            assert_eq!(
                game::player_state().is_some(),
                horizon_mod_sdk::input::key_held("key.mouse.left")
            );
        },
        ..EXPORTS
    };
    let tick = request(
        Call::Tick(1),
        Input {
            snapshot: Some(__host::Snapshot::default()),
            player_state: Some(game::PlayerState {
                swimming: true,
                sleeping: true,
                in_water: true,
                falling: true,
                fall_flying: true,
                sneaking: true,
                sprinting: true,
                crawling: true,
                riding: true,
                rowing: [true, false],
                offhand: Some(input::HeldItem {
                    id: "minecraft:shield".into(),
                    count: 1,
                    slot: 45,
                    custom_name: None,
                    custom_data: None,
                }),
                attack_strength: 0.5,
                time_since_rest: Some(29),
            }),
            held_keys: vec!["key.mouse.left".into()],
            ..Input::default()
        },
    );
    assert!(!call_with(&PLAYER, &tick, wire::VERSION).panicked);
    let frame = request(Call::Frame(0.01), Input::default());
    assert!(!call_with(&PLAYER, &frame, wire::VERSION).panicked);
    assert!(game::player_state().is_some());
    let leave = request(
        Call::Sync,
        Input {
            snapshot: Some(__host::Snapshot::default()),
            ..Input::default()
        },
    );
    assert!(!call_with(&PLAYER, &leave, wire::VERSION).panicked);
    assert!(!call_with(&PLAYER, &frame, wire::VERSION).panicked);
    assert_eq!(game::player_state(), None);
}

#[test]
fn a_mod_reads_and_lists_assets_during_its_callback() {
    use horizon_mod_sdk::resources;

    const ID: &str = "demo:animations/player.animation.json";
    const ASSETS: __host::Exports = __host::Exports {
        frame: |_| {
            assert_eq!(resources::list("demo", "animations"), [ID]);
            assert_eq!(resources::read(ID).as_deref(), Some(b"{}".as_slice()));
            assert!(resources::read("demo:missing.json").is_none());
        },
        ..EXPORTS
    };
    let frame = request(Call::Frame(0.1), Input::default());
    assert!(!call_with(&ASSETS, &frame, wire::VERSION).panicked);
    assert!(resources::read(ID).is_none());
}

#[test]
fn a_frame_sees_the_resource_version_and_a_reload_changes_it() {
    use horizon_mod_sdk::resources;

    thread_local! {
        static SEEN: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    }
    const VERSION: __host::Exports = __host::Exports {
        frame: |_| SEEN.with(|v| v.borrow_mut().push(resources::version())),
        ..EXPORTS
    };
    SEEN.with(|v| v.borrow_mut().clear());
    let frame = request(Call::Frame(0.1), Input::default());
    let first = call_with_atlas_version(&VERSION, &frame, wire::VERSION, 41);
    let second = call_with_atlas_version(&VERSION, &frame, wire::VERSION, 42);
    assert!(!first.panicked && !second.panicked);
    assert_eq!(SEEN.with(|v| v.borrow().clone()), [41, 42]);
    __host::with(|s| s.atlas = None);
    assert_eq!(resources::version(), 0);
}

#[test]
fn a_wheel_event_delivers_both_axes_and_actions_use_the_click_queue() {
    use horizon_mod_sdk::input;

    const WHEEL: __host::Exports = __host::Exports {
        tick: |_| {
            assert_eq!(
                input::poll(),
                [input::Event::Scroll {
                    horizontal: 0.25,
                    vertical: -1.5
                }]
            );
            input::click_attack();
            input::click_use();
        },
        ..EXPORTS
    };
    let req = request(
        Call::Tick(2),
        Input {
            events: vec![input::Event::Scroll {
                horizontal: 0.25,
                vertical: -1.5,
            }],
            ..Input::default()
        },
    );
    let reply = call_with(&WHEEL, &req, wire::VERSION);
    assert!(!reply.panicked);
    assert_eq!(
        reply.out,
        [
            __host::Output::Click { attack: true },
            __host::Output::Click { attack: false }
        ]
    );
}

#[test]
fn a_v1_frame_publishes_render_scale_and_camera_changes() {
    use horizon_mod_sdk::camera::Change;

    let reply = call_with(
        &VIEW_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert_eq!(
        reply
            .out
            .iter()
            .filter(|o| matches!(o, __host::Output::Camera(_)))
            .count(),
        2
    );
    assert!(reply.out.contains(&__host::Output::RenderScale {
        entity_id: 7,
        scale: Some(1.5),
    }));
    assert!(
        reply
            .out
            .contains(&__host::Output::Camera(Change::Fov(70.0)))
    );
    assert!(
        reply
            .out
            .contains(&__host::Output::Camera(Change::Perspective(
                camera::Perspective::ThirdPersonBack
            )))
    );
}

#[test]
fn a_frame_publishes_camera_angles_look_distance_and_hurt_scale() {
    use horizon_mod_sdk::camera::Change;

    let reply = call_with(
        &CAMERA_CONTROLS_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert_eq!(
        reply.out,
        [
            __host::Output::Camera(Change::Angles {
                yaw: 275.0,
                pitch: -45.0,
            }),
            __host::Output::Camera(Change::Look {
                yaw: 91.0,
                pitch: 12.5,
            }),
            __host::Output::Camera(Change::Distance(6.5)),
            __host::Output::Camera(Change::HurtScale(0.25)),
        ]
    );
}

#[test]
fn a_frame_reads_the_complete_world_camera_state() {
    const CAMERA_STATE: __host::Exports = __host::Exports {
        frame: |_| {
            let view = camera::get().expect("rendered camera");
            assert_eq!(view.position, [1.0, 2.0, 3.0]);
            assert_eq!(view.yaw, 60.0);
            assert_eq!(view.pitch, -10.0);
            assert_eq!(view.fov, 62.5);
            assert_eq!(view.perspective, camera::Perspective::ThirdPersonBack);
            assert_eq!(view.third_person_distance, Some(3.25));
            assert_eq!(view.hurt_ticks, 4);
            assert_eq!(view.hurt_yaw, 120.0);
        },
        ..EXPORTS
    };
    let reply = call_with(
        &CAMERA_STATE,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
}

#[test]
fn an_old_host_has_no_camera_state_to_report() {
    extern "C" fn no_camera_atlas(
        ctx: *mut c_void,
        kind: u32,
        req: *const u8,
        len: usize,
        reply: wire::ReplyFn,
        reply_ctx: *mut c_void,
    ) {
        if kind == wire::CAMERA_READ {
            let out: [u8; 0] = [];
            reply(reply_ctx, out.as_ptr(), 0);
        } else {
            atlas(ctx, kind, req, len, reply, reply_ctx);
        }
    }
    const NO_CAMERA: __host::Exports = __host::Exports {
        frame: |_| assert!(camera::get().is_none()),
        ..EXPORTS
    };
    let reply = call_with_atlas(
        &NO_CAMERA,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        no_camera_atlas,
    );
    assert!(!reply.panicked);
}

#[test]
fn a_frame_can_read_gameplay_actions_without_a_physical_key_snapshot() {
    use horizon_mod_sdk::input;

    const ACTIONS: __host::Exports = __host::Exports {
        frame: |_| {
            assert!(input::action_held("key.attack"));
            assert!(!input::action_held("key.use"));
        },
        ..EXPORTS
    };
    let reply = call_with(
        &ACTIONS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
}

#[test]
fn a_frame_reads_a_descending_player_at_the_water_surface() {
    let exports = __host::Exports {
        frame: |_| {
            let motion = game::motion().expect("the local player is present");
            assert_eq!(motion.velocity, [0.125, -0.75, 0.25]);
            assert_eq!(motion.fall_distance, 3.5);
            assert!(!motion.on_ground);
            assert!(motion.in_water);
            assert!(!motion.eyes_in_water);
        },
        ..EXPORTS
    };
    let reply = call_with(
        &exports,
        &request(Call::Frame(0.05), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert_eq!(game::motion(), None);
}

#[test]
fn a_frame_can_read_an_offhand_use_and_rendered_hand_inputs() {
    const HAND_STATE: __host::Exports = __host::Exports {
        frame: |_| {
            let state = horizon_mod_sdk::input::hand_state().unwrap();
            assert!(state.main_hand_left);
            assert_eq!(state.equip_height, [0.75, 1.0]);
            let swing = state.swing.unwrap();
            assert_eq!(swing.hand, render::Hand::Main);
            assert_eq!(swing.progress, 0.5);
            let using = state.using.unwrap();
            assert_eq!(using.hand, render::Hand::Off);
            assert_eq!(using.item_id, "minecraft:apple");
            assert_eq!((using.elapsed_ticks, using.remaining_ticks), (8, Some(24)));

            let frame = horizon_mod_sdk::input::hand_frame().unwrap();
            assert_eq!(frame.equip_height, [0.875, 1.0]);
            assert_eq!(frame.swing_progress, [0.375, 0.0]);
            let [main, off] = frame.items;
            assert!(main.is_none());
            let off = off.unwrap();
            assert_eq!((off.id.as_str(), off.slot), ("minecraft:apple", 40));
        },
        ..EXPORTS
    };
    let reply = call_with(
        &HAND_STATE,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
}

#[test]
fn an_old_host_has_no_rendered_hand_frame() {
    let reply = call_with_atlas(
        &HAND_FRAME_NONE_EXPORTS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        legacy_player_list_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "none"
    )));
}

#[test]
fn a_frame_reads_both_renderer_stacks_and_their_slots() {
    extern "C" fn stacks_atlas(
        ctx: *mut c_void,
        kind: u32,
        req: *const u8,
        len: usize,
        reply: wire::ReplyFn,
        reply_ctx: *mut c_void,
    ) {
        use horizon_mod_sdk::input::{HandFrame, HeldItem};

        if kind == wire::HAND_FRAME_READ {
            let out = postcard::to_allocvec(&Some(HandFrame {
                equip_height: [0.4, 0.8],
                swing_progress: [0.0, 0.3],
                items: [
                    Some(HeldItem {
                        id: "minecraft:diamond_sword".into(),
                        count: 1,
                        slot: 1,
                        custom_name: None,
                        custom_data: None,
                    }),
                    Some(HeldItem {
                        id: "minecraft:torch".into(),
                        count: 2,
                        slot: 40,
                        custom_name: None,
                        custom_data: None,
                    }),
                ],
            }))
            .unwrap();
            reply(reply_ctx, out.as_ptr(), out.len());
        } else {
            atlas(ctx, kind, req, len, reply, reply_ctx);
        }
    }
    const STACKS: __host::Exports = __host::Exports {
        frame: |_| {
            let frame = input::hand_frame().unwrap();
            assert_eq!(frame.equip_height, [0.4, 0.8]);
            assert_eq!(frame.swing_progress, [0.0, 0.3]);
            let [main, off] = frame.items;
            let main = main.unwrap();
            let off = off.unwrap();
            assert_eq!(
                (main.id.as_str(), main.count, main.slot),
                ("minecraft:diamond_sword", 1, 1)
            );
            assert_eq!(
                (off.id.as_str(), off.count, off.slot),
                ("minecraft:torch", 2, 40)
            );
        },
        ..EXPORTS
    };
    let reply = call_with_atlas(
        &STACKS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
        stacks_atlas,
    );
    assert!(!reply.panicked);
}

#[test]
fn a_frame_reads_the_ridden_boat_paddles() {
    let frame = request(Call::Frame(0.1), Input::default());
    let reply = call_with(&BOAT_ROWING_EXPORTS, &frame, wire::VERSION);
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "42|Some(0.25)|None"
    )));

    let old = call_with_atlas(
        &BOAT_ROWING_EXPORTS,
        &frame,
        wire::VERSION,
        legacy_player_list_atlas,
    );
    assert!(!old.panicked);
    assert!(old.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "none"
    )));
}

#[test]
fn a_frame_reads_the_bed_transition() {
    let frame = request(Call::Frame(0.1), Input::default());
    let sleeping = call_with(&SLEEP_STATE_EXPORTS, &frame, wire::VERSION);
    assert!(!sleeping.panicked);
    assert!(sleeping.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "sleeping|[10, 64, -3]|45"
    )));

    let waking = call_with_atlas(&SLEEP_STATE_EXPORTS, &frame, wire::VERSION, waking_atlas);
    assert!(!waking.panicked);
    assert!(waking.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "waking|9"
    )));

    let old = call_with_atlas(
        &SLEEP_STATE_EXPORTS,
        &frame,
        wire::VERSION,
        legacy_player_list_atlas,
    );
    assert!(!old.panicked);
    assert!(old.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "none"
    )));
}

#[test]
fn a_mod_can_read_a_slot_tooltip_and_current_effect_duration() {
    use horizon_mod_sdk::inventory::{self, Slot};

    const HUD: __host::Exports = __host::Exports {
        frame: |_| {
            assert_eq!(inventory::tooltip(Slot::Armor(0))[0].text, "Diamond Helmet");
            assert!(inventory::tooltip(Slot::Offhand).is_empty());
            let effects = game::status_effects();
            assert_eq!(effects[0].id, "minecraft:speed");
            assert_eq!(effects[0].remaining_ticks, Some(40));
            assert_eq!(effects[0].amplifier, 1);
        },
        ..EXPORTS
    };
    let frame = request(Call::Frame(0.1), Input::default());
    assert!(!call_with(&HUD, &frame, wire::VERSION).panicked);
}

#[test]
fn overlays_and_tooltip_lines_are_separate_from_the_mod_screen() {
    use horizon_mod_sdk::ui;

    const PAINT: __host::Exports = __host::Exports {
        frame: |_| {
            hud::overlay(
                hud::Layer::Effects,
                &[ui::Draw::Fill((ui::Rect::default(), 0xff000000))],
            );
            hud::append_tooltip(
                "minecraft:book",
                &[hud::Line {
                    text: "Read".into(),
                    color: 0xff00ff,
                }],
            );
        },
        ..EXPORTS
    };
    let frame = request(Call::Frame(0.1), Input::default());
    let reply = call_with(&PAINT, &frame, wire::VERSION);
    assert!(!reply.panicked);
    assert!(reply.screen.is_none());
    assert!(matches!(
        &reply.out[..],
        [
            __host::Output::HudOverlay { layer: hud::Layer::Effects, draws },
            __host::Output::Tooltip { item_id, lines },
        ] if draws.len() == 1 && item_id == "minecraft:book" && lines[0].text == "Read"
    ));
}

#[test]
fn a_mod_can_read_player_and_container_slots() {
    use horizon_mod_sdk::inventory;

    const SLOTS: __host::Exports = __host::Exports {
        frame: |_| {
            let inv = inventory::get().expect("player inventory");
            assert_eq!(inv.selected_hotbar, 0);
            assert_eq!(inv.slots.len(), 2);
            let held = inv.slots[0].as_ref().expect("held stack");
            assert_eq!(held.id, "minecraft:diamond_pickaxe");
            assert_eq!(held.damage, 5);
            assert_eq!(held.enchantments, [("minecraft:fortune".into(), 3)]);
            let menu = inventory::menu().expect("open container");
            assert_eq!(menu.kind.as_deref(), Some("minecraft:chest"));
            assert_eq!(menu.slots, [(0, None)]);
        },
        ..EXPORTS
    };
    let frame = request(Call::Frame(0.1), Input::default());
    assert!(!call_with(&SLOTS, &frame, wire::VERSION).panicked);
}

#[test]
fn a_mod_can_read_stack_local_components() {
    use horizon_mod_sdk::inventory::{self, Slot};

    const COMPONENTS: __host::Exports = __host::Exports {
        frame: |_| {
            assert_eq!(
                inventory::components(Slot::Carried).as_deref(),
                Some(r#"{"minecraft:custom_data":{quest:7}}"#)
            );
            assert_eq!(
                inventory::components(Slot::Inventory(0)).as_deref(),
                Some("{}")
            );
            assert_eq!(inventory::components(Slot::Offhand), None);
            assert!(inventory::styled_tooltip(Slot::Offhand).is_empty());
        },
        ..EXPORTS
    };
    let frame = request(Call::Frame(0.1), Input::default());
    assert!(!call_with(&COMPONENTS, &frame, wire::VERSION).panicked);
}

#[test]
fn a_mod_reads_tooltip_spans_with_their_formatting() {
    use horizon_mod_sdk::inventory::{self, Slot};

    const STYLED: __host::Exports = __host::Exports {
        frame: |_| {
            let lines = inventory::styled_tooltip(Slot::Inventory(0));
            assert_eq!(lines.len(), 1);
            assert_eq!(lines[0].len(), 1);
            let span = &lines[0][0];
            chat::show(&format!(
                "{}|{:08x}|{:08x}|{}|{}{}{}{}{}",
                span.text,
                span.argb,
                span.shadow_argb.unwrap_or(0),
                span.font.as_deref().unwrap_or("none"),
                span.bold as u8,
                span.italic as u8,
                span.underlined as u8,
                span.strikethrough as u8,
                span.obfuscated as u8
            ));
            assert!(inventory::styled_tooltip(Slot::Armor(1)).is_empty());
        },
        ..EXPORTS
    };
    let frame = request(Call::Frame(0.1), Input::default());
    let reply = call_with(&STYLED, &frame, wire::VERSION);
    assert!(!reply.panicked);
    assert!(
        reply
            .out
            .iter()
            .any(|o| matches!(o, __host::Output::Chat { text, .. }
            if text == "Sharp|ff3300ff|ff000000|minecraft:default|10101"))
    );
}

#[test]
fn a_disconnect_reason_reaches_the_handler() {
    const DISCONNECT: __host::Exports = __host::Exports {
        disconnect: |reason| note(format!("disconnect:{reason}")),
        ..EXPORTS
    };
    CALLS.with(|c| c.borrow_mut().clear());
    let reply = call_with(
        &DISCONNECT,
        &request(
            Call::Disconnect("Server is restarting".into()),
            Input::default(),
        ),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert_eq!(
        CALLS.with(|c| c.borrow().clone()),
        ["disconnect:Server is restarting"]
    );
    let blank = call_with(
        &DISCONNECT,
        &request(Call::Disconnect(String::new()), Input::default()),
        wire::VERSION,
    );
    assert!(!blank.panicked);
    assert_eq!(
        CALLS.with(|c| c.borrow().last().cloned()),
        Some("disconnect:".into())
    );
}

#[test]
fn a_snapshot_keeps_the_main_hand_components() {
    const HELD: __host::Exports = __host::Exports {
        tick: |_| {
            let item = input::held().expect("main-hand stack");
            chat::show(&format!(
                "{}|{}|{}|{}|{}",
                item.id,
                item.count,
                item.slot,
                item.custom_name.as_deref().unwrap_or("none"),
                item.custom_data.as_deref().unwrap_or("none")
            ));
        },
        ..EXPORTS
    };
    let tick = request(
        Call::Tick(3),
        Input {
            snapshot: Some(__host::Snapshot {
                held: Some(input::HeldItem {
                    id: "minecraft:diamond_sword".into(),
                    count: 1,
                    slot: 4,
                    custom_name: Some(r#"{"text":"Carved"}"#.into()),
                    custom_data: Some("{animation:inspect}".into()),
                }),
                ..__host::Snapshot::default()
            }),
            ..Input::default()
        },
    );
    let reply = call_with(&HELD, &tick, wire::VERSION);
    assert!(!reply.panicked);
    assert!(
        reply
            .out
            .iter()
            .any(|o| matches!(o, __host::Output::Chat { text, .. }
        if text == "minecraft:diamond_sword|1|4|{\"text\":\"Carved\"}|{animation:inspect}"))
    );
}

#[test]
fn a_system_chat_line_keeps_its_overlay_and_empty_sender() {
    let line = chat::ChatLine {
        text: "<server> restart".into(),
        system: true,
        overlay: true,
        sender: String::new(),
        chat_type: "minecraft:system".into(),
    };
    call_with(
        &CHAT_INFO_EXPORTS,
        &request(Call::ChatInfo(line), Input::default()),
        wire::VERSION,
    );
    assert_eq!(
        CALLS.with(|c| c.borrow().last().cloned()),
        Some("true/true//minecraft:system <server> restart".into())
    );
}

const SERVER_PLUGIN_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {},
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |player, channel, data| {
        note(format!(
            "server:{player:032x}|{channel}|{}",
            String::from_utf8_lossy(data)
        ));
        assert!(net::send_to_player(player, "mymod:answer", b"pong"));
        assert!(!net::send_to_player(player, "horizon:mod_net", b"no"));
    },
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

#[test]
fn a_server_mod_answers_a_players_plugin_message() {
    let player = 0x0011_2233_4455_6677_8899_aabb_ccdd_eeff;
    let reply = call_with(
        &SERVER_PLUGIN_EXPORTS,
        &request(
            Call::ServerPluginMessage {
                player,
                channel: "voicechat:request_secret".into(),
                data: b"hi".to_vec(),
            },
            Input::default(),
        ),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert_eq!(
        CALLS.with(|c| c.borrow().last().cloned()),
        Some("server:00112233445566778899aabbccddeeff|voicechat:request_secret|hi".into())
    );
    assert!(reply.out.contains(&__host::Output::ServerPlugin {
        player,
        channel: "mymod:answer".into(),
        data: b"pong".to_vec(),
    }));
}

#[test]
fn a_server_mod_sets_one_players_tab_name() {
    const LIST: __host::Exports = __host::Exports {
        tick: |_| {
            assert!(net::set_list_name(0x1234, Some("[ADMIN] Bob")));
            assert!(net::set_list_name(0x1234, None));
        },
        ..SERVER_PLUGIN_EXPORTS
    };
    let reply = call_with(
        &LIST,
        &request(Call::Tick(1), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert_eq!(
        reply.out,
        vec![
            __host::Output::ServerListName {
                player: 0x1234,
                name: Some("[ADMIN] Bob".into()),
            },
            __host::Output::ServerListName {
                player: 0x1234,
                name: None,
            },
        ]
    );
}

#[test]
fn a_window_cannot_set_a_players_tab_name() {
    const LIST: __host::Exports = __host::Exports {
        tick: |_| assert!(!net::set_list_name(0x1234, Some("Bob"))),
        ..SERVER_PLUGIN_EXPORTS
    };
    let reply = call_with_atlas(
        &LIST,
        &request(Call::Tick(2), Input::default()),
        wire::VERSION,
        client_window_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.is_empty());
}

#[test]
fn a_server_mod_sets_one_players_tab_header_and_footer() {
    const LIST: __host::Exports = __host::Exports {
        tick: |_| {
            assert!(net::set_list_header_footer(
                0x1234,
                Some("Welcome"),
                Some("Ready")
            ));
            assert!(net::set_list_header_footer(0x1234, None, Some("")));
        },
        ..SERVER_PLUGIN_EXPORTS
    };
    let reply = call_with(
        &LIST,
        &request(Call::Tick(1), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert_eq!(
        reply.out,
        vec![
            __host::Output::ServerListHeaderFooter {
                player: 0x1234,
                header: Some("Welcome".into()),
                footer: Some("Ready".into()),
            },
            __host::Output::ServerListHeaderFooter {
                player: 0x1234,
                header: None,
                footer: Some(String::new()),
            },
        ]
    );
}

#[test]
fn a_window_cannot_set_a_players_tab_header_or_footer() {
    const LIST: __host::Exports = __host::Exports {
        tick: |_| {
            assert!(!net::server_mode());
            assert!(!net::set_list_header_footer(
                0x1234,
                Some("Welcome"),
                Some("Ready")
            ));
        },
        ..SERVER_PLUGIN_EXPORTS
    };
    let reply = call_with_atlas(
        &LIST,
        &request(Call::Tick(2), Input::default()),
        wire::VERSION,
        client_window_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.is_empty());
}

#[test]
fn a_server_mod_sets_one_players_tab_order() {
    const LIST: __host::Exports = __host::Exports {
        tick: |_| {
            assert!(net::set_list_order(0x1234, -3));
            assert!(net::set_list_order(0x1234, 7));
        },
        ..SERVER_PLUGIN_EXPORTS
    };
    let reply = call_with(
        &LIST,
        &request(Call::Tick(1), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert_eq!(
        reply.out,
        vec![
            __host::Output::ServerListOrder(0x1234, -3),
            __host::Output::ServerListOrder(0x1234, 7),
        ]
    );
}

#[test]
fn a_server_mod_sets_and_clears_one_players_shown_tab_ping() {
    const LIST: __host::Exports = __host::Exports {
        tick: |_| {
            assert!(net::set_list_latency(0x1234, Some(250)));
            assert!(net::set_list_latency(0x1234, None));
        },
        ..SERVER_PLUGIN_EXPORTS
    };
    let reply = call_with(
        &LIST,
        &request(Call::Tick(1), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert_eq!(
        reply.out,
        vec![
            __host::Output::ServerListLatency(0x1234, Some(250)),
            __host::Output::ServerListLatency(0x1234, None),
        ]
    );
}

#[test]
fn a_server_mod_hides_and_shows_one_players_row_for_one_viewer() {
    const LIST: __host::Exports = __host::Exports {
        tick: |_| {
            assert!(net::set_tab_player_visible(0x1234, 0x5678, false));
            assert!(net::set_tab_player_visible(0x1234, 0x5678, true));
        },
        ..SERVER_PLUGIN_EXPORTS
    };
    let reply = call_with(
        &LIST,
        &request(Call::Tick(1), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert_eq!(
        reply.out,
        vec![
            __host::Output::ServerTabPlayerVisible(0x1234, 0x5678, false),
            __host::Output::ServerTabPlayerVisible(0x1234, 0x5678, true),
        ]
    );
}

#[test]
fn a_server_mod_sends_one_viewer_a_block() {
    const BLOCK: __host::Exports = __host::Exports {
        tick: |_| {
            assert!(net::send_block_change(
                0x1234,
                [10, 64, -3],
                "minecraft:stone"
            ));
            assert!(net::send_block_change(0x1234, [0, 0, 0], "glass"));
        },
        ..SERVER_PLUGIN_EXPORTS
    };
    let reply = call_with(
        &BLOCK,
        &request(Call::Tick(1), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert_eq!(
        reply.out,
        vec![
            __host::Output::ServerBlockChange(0x1234, [10, 64, -3], "minecraft:stone".into()),
            __host::Output::ServerBlockChange(0x1234, [0, 0, 0], "glass".into()),
        ]
    );
}

#[test]
fn a_server_mod_sends_one_viewer_a_block_state() {
    const STATE: __host::Exports = __host::Exports {
        tick: |_| {
            assert!(net::send_block_state(
                0x1234,
                [10, 64, -3],
                "minecraft:oak_stairs",
                &[("facing", "east"), ("half", "top")],
            ));
            assert!(net::send_block_state(0x1234, [0, 0, 0], "stone", &[]));
        },
        ..SERVER_PLUGIN_EXPORTS
    };
    let reply = call_with(
        &STATE,
        &request(Call::Tick(1), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert_eq!(
        reply.out,
        vec![
            __host::Output::ServerBlockState(
                0x1234,
                [10, 64, -3],
                "minecraft:oak_stairs".into(),
                vec![
                    ("facing".into(), "east".into()),
                    ("half".into(), "top".into())
                ],
            ),
            __host::Output::ServerBlockState(0x1234, [0, 0, 0], "stone".into(), vec![]),
        ]
    );
}

#[test]
fn a_window_cannot_set_a_players_tab_order() {
    const LIST: __host::Exports = __host::Exports {
        tick: |_| {
            assert!(!net::server_mode());
            assert!(!net::set_list_order(0x1234, 7));
            assert!(!net::set_list_latency(0x1234, Some(250)));
            assert!(!net::set_tab_player_visible(0x1234, 0x5678, false));
            assert!(!net::hide_entity_from(0x1234, 42, true));
            assert!(!net::send_block_change(0x1234, [0, 0, 0], "stone"));
            assert!(!net::send_block_state(
                0x1234,
                [0, 0, 0],
                "stairs",
                &[("facing", "east")]
            ));
        },
        ..SERVER_PLUGIN_EXPORTS
    };
    let reply = call_with_atlas(
        &LIST,
        &request(Call::Tick(2), Input::default()),
        wire::VERSION,
        client_window_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.is_empty());
}

#[test]
fn a_server_mod_renames_a_player_in_chat() {
    const NAME: __host::Exports = __host::Exports {
        tick: |_| {
            assert!(net::set_nickname(0x1234, Some("Sir Bob")));
            assert!(net::set_nickname(0x1234, None));
        },
        ..SERVER_PLUGIN_EXPORTS
    };
    let reply = call_with(
        &NAME,
        &request(Call::Tick(1), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert_eq!(
        reply.out,
        vec![
            __host::Output::ServerNickname(0x1234, Some("Sir Bob".into())),
            __host::Output::ServerNickname(0x1234, None),
        ]
    );
}

#[test]
fn a_window_cannot_rename_a_player() {
    const NAME: __host::Exports = __host::Exports {
        tick: |_| {
            assert!(!net::server_mode());
            assert!(!net::set_nickname(0x1234, Some("Sir Bob")));
        },
        ..SERVER_PLUGIN_EXPORTS
    };
    let reply = call_with_atlas(
        &NAME,
        &request(Call::Tick(2), Input::default()),
        wire::VERSION,
        client_window_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.is_empty());
}

#[test]
fn a_server_mod_sets_a_players_name_in_chat_lines() {
    const NAME: __host::Exports = __host::Exports {
        tick: |_| {
            assert!(net::set_display_name(0x1234, Some("Count Bob")));
            assert!(net::set_display_name(0x1234, None));
        },
        ..SERVER_PLUGIN_EXPORTS
    };
    let reply = call_with(
        &NAME,
        &request(Call::Tick(1), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert_eq!(
        reply.out,
        vec![
            __host::Output::ServerDisplayName(0x1234, Some("Count Bob".into())),
            __host::Output::ServerDisplayName(0x1234, None),
        ]
    );
}

#[test]
fn a_server_mod_keeps_nickname_and_display_name_as_separate_outputs() {
    const NAMES: __host::Exports = __host::Exports {
        tick: |_| {
            assert!(net::set_nickname(0x1234, Some("Sir Bob")));
            assert!(net::set_display_name(0x1234, Some("Count Bob")));
            assert!(net::set_nickname(0x1234, None));
            assert!(net::set_display_name(0x1234, None));
        },
        ..SERVER_PLUGIN_EXPORTS
    };
    let reply = call_with(
        &NAMES,
        &request(Call::Tick(3), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert_eq!(
        reply.out,
        vec![
            __host::Output::ServerNickname(0x1234, Some("Sir Bob".into())),
            __host::Output::ServerDisplayName(0x1234, Some("Count Bob".into())),
            __host::Output::ServerNickname(0x1234, None),
            __host::Output::ServerDisplayName(0x1234, None),
        ]
    );
}

#[test]
fn a_window_cannot_set_a_players_display_name() {
    const NAME: __host::Exports = __host::Exports {
        tick: |_| {
            assert!(!net::server_mode());
            assert!(!net::set_display_name(0x1234, Some("Count Bob")));
        },
        ..SERVER_PLUGIN_EXPORTS
    };
    let reply = call_with_atlas(
        &NAME,
        &request(Call::Tick(2), Input::default()),
        wire::VERSION,
        client_window_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.is_empty());
}

#[test]
fn a_server_mod_tells_one_player() {
    const TELL: __host::Exports = __host::Exports {
        tick: |_| {
            assert!(net::tell_player(0x1234, "Ready"));
            // 32767 UTF-16 units of two bytes each still fit the vanilla limit
            let two_bytes = "\u{044F}".repeat(32767);
            assert!(net::tell_player(0x1234, &two_bytes));
            // one unit more, and a char outside the BMP counting as two, do not
            assert!(!net::tell_player(0x1234, &"\u{044F}".repeat(32768)));
            assert!(!net::tell_player(0x1234, &"\u{1F600}".repeat(16384)));
            assert!(!net::tell_player(0x1234, &"x".repeat(32768)));
        },
        ..SERVER_PLUGIN_EXPORTS
    };
    let reply = call_with(
        &TELL,
        &request(Call::Tick(1), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert_eq!(
        reply.out,
        vec![
            __host::Output::ServerAction(0x1234, net::ServerAction::Tell, "Ready".into()),
            __host::Output::ServerAction(0x1234, net::ServerAction::Tell, "\u{044F}".repeat(32767),),
        ]
    );
}

#[test]
fn a_server_mod_kicks_one_player() {
    const KICK: __host::Exports = __host::Exports {
        tick: |_| {
            assert!(net::kick_player(0x1234, "Bye"));
            assert!(!net::kick_player(0x1234, &"x".repeat(32768)));
            // the reason is counted the same way, in UTF-16 units
            assert!(!net::kick_player(0x1234, &"\u{1F600}".repeat(16384)));
        },
        ..SERVER_PLUGIN_EXPORTS
    };
    let reply = call_with(
        &KICK,
        &request(Call::Tick(2), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert_eq!(
        reply.out,
        vec![__host::Output::ServerAction(
            0x1234,
            net::ServerAction::Kick,
            "Bye".into(),
        )]
    );
}

#[test]
fn a_server_mod_shows_one_player_a_title() {
    const TITLE: __host::Exports = __host::Exports {
        tick: |_| {
            assert!(net::send_title(0x1234, "Ready", "Go", 5, 70, 20));
            assert!(!net::send_title(0x1234, "x", &"x".repeat(32768), 0, 0, 0));
        },
        ..SERVER_PLUGIN_EXPORTS
    };
    let reply = call_with(
        &TITLE,
        &request(Call::Tick(2), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert_eq!(
        reply.out,
        vec![__host::Output::ServerTitle {
            player: 0x1234,
            title: "Ready".into(),
            subtitle: "Go".into(),
            fade_in: 5,
            stay: 70,
            fade_out: 20,
        }]
    );
}

#[test]
fn a_server_mod_shows_one_player_an_action_bar() {
    const ACTION_BAR: __host::Exports = __host::Exports {
        tick: |_| {
            assert!(net::send_action_bar(0x1234, "Hold Shift"));
            assert!(!net::send_action_bar(0x1234, &"x".repeat(32768)));
            assert!(!net::send_action_bar(0x1234, &"\u{1F600}".repeat(16384)));
        },
        ..SERVER_PLUGIN_EXPORTS
    };
    let reply = call_with(
        &ACTION_BAR,
        &request(Call::Tick(2), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert_eq!(
        reply.out,
        vec![__host::Output::ServerAction(
            0x1234,
            net::ServerAction::ActionBar,
            "Hold Shift".into(),
        )]
    );
}

#[test]
fn a_server_mod_broadcasts_a_line_to_every_player() {
    const BROADCAST: __host::Exports = __host::Exports {
        tick: |_| {
            assert!(chat::broadcast("Ready"));
            assert!(!chat::broadcast(&"x".repeat(32768)));
        },
        ..SERVER_PLUGIN_EXPORTS
    };
    let reply = call_with(
        &BROADCAST,
        &request(Call::Tick(2), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert_eq!(
        reply.out,
        vec![__host::Output::ServerBroadcast("Ready".into())]
    );
}

#[test]
fn a_server_mod_sends_a_chat_line_as_a_player() {
    const AS_PLAYER: __host::Exports = __host::Exports {
        tick: |_| {
            assert!(chat::as_player(0x1234, "Ready"));
            assert!(!chat::as_player(0x1234, &"x".repeat(32768)));
        },
        ..SERVER_PLUGIN_EXPORTS
    };
    let reply = call_with(
        &AS_PLAYER,
        &request(Call::Tick(2), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert_eq!(
        reply.out,
        vec![__host::Output::ServerChatAs(0x1234, "Ready".into())]
    );
}

#[test]
fn a_window_cannot_tell_or_kick_a_player() {
    const DENIED: __host::Exports = __host::Exports {
        tick: |_| {
            assert!(!net::server_mode());
            assert!(!net::tell_player(0x1234, "Ready"));
            assert!(!net::kick_player(0x1234, "Bye"));
            assert!(!net::send_title(0x1234, "Ready", "Go", 5, 70, 20));
            assert!(!net::send_action_bar(0x1234, "Hold Shift"));
            assert!(!chat::broadcast("Ready"));
            assert!(!chat::as_player(0x1234, "Ready"));
        },
        ..SERVER_PLUGIN_EXPORTS
    };
    let reply = call_with_atlas(
        &DENIED,
        &request(Call::Tick(3), Input::default()),
        wire::VERSION,
        client_window_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.is_empty());
}

#[test]
fn a_window_queues_no_answer_to_a_player() {
    const ANSWER: __host::Exports = __host::Exports {
        tick: |_| {
            assert!(!net::server_mode());
            assert!(!net::send_to_player(0x1234, "mymod:answer", b"pong"));
            assert!(!net::send_to_players(&[0x1234], "mymod:answer", b"pong"));
            assert!(!net::broadcast_to_players("mymod:answer", b"pong"));
            assert!(!net::server_register_channel(0x1234, "mymod:answer"));
        },
        ..SERVER_PLUGIN_EXPORTS
    };
    let reply = call_with_atlas(
        &ANSWER,
        &request(Call::Tick(1), Input::default()),
        wire::VERSION,
        client_window_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.is_empty());
}

#[test]
fn an_old_host_keeps_the_server_answers_it_always_had() {
    const ANSWER: __host::Exports = __host::Exports {
        tick: |_| {
            assert!(net::server_mode());
            assert!(net::send_to_player(0x1234, "mymod:answer", b"pong"));
        },
        ..SERVER_PLUGIN_EXPORTS
    };
    let reply = call_with_atlas(
        &ANSWER,
        &request(Call::Tick(2), Input::default()),
        wire::VERSION,
        old_host_atlas,
    );
    assert!(!reply.panicked);
    assert_eq!(
        reply.out,
        vec![__host::Output::ServerPlugin {
            player: 0x1234,
            channel: "mymod:answer".into(),
            data: b"pong".to_vec(),
        }]
    );
}

#[test]
fn plugin_channel_rules_reject_bad_addresses_and_oversized_payloads() {
    assert!(net::valid_plugin_payload("mymod:state", &[1, 2]));
    assert!(net::valid_plugin_payload("mymod:a/b.c_d-9", &[]));
    assert!(net::valid_serverbound_payload(
        "mymod:state",
        &[0; net::SERVERBOUND_PAYLOAD_SIZE]
    ));
    assert!(!net::valid_serverbound_payload(
        "mymod:state",
        &[0; net::SERVERBOUND_PAYLOAD_SIZE + 1]
    ));
    assert!(net::valid_plugin_payload(
        "mymod:state",
        &[0; net::SERVERBOUND_PAYLOAD_SIZE + 1]
    ));
    assert!(!net::valid_plugin_payload("mymod", &[1]));
    assert!(!net::valid_plugin_payload("mymod:", &[1]));
    assert!(!net::valid_plugin_payload(":state", &[1]));
    assert!(!net::valid_plugin_payload("horizon:mod_net", &[1]));
    assert!(!net::valid_plugin_payload("MyMod:state", &[1]));
    assert!(!net::valid_plugin_payload(
        "mymod:state",
        &[0; (1 << 20) + 1]
    ));
}

#[test]
fn mod_net_messages_are_checked_for_channel_and_size() {
    assert!(net::valid_mod_net_message("mymod:state", &[]));
    assert!(net::valid_mod_net_message(
        "mymod:state",
        &[0; net::MOD_NET_DATA_SIZE]
    ));
    assert!(net::valid_mod_net_message(
        &format!("{}:b/c.d-e_9", "a".repeat(64)),
        &[]
    ));
    assert!(!net::valid_mod_net_message(
        "mymod:state",
        &[0; net::MOD_NET_DATA_SIZE + 1]
    ));
    assert!(!net::valid_mod_net_message(
        &format!("{}:state", "a".repeat(65)),
        &[]
    ));
    assert!(!net::valid_mod_net_message(
        &format!("mymod:{}", "b".repeat(65)),
        &[]
    ));
    assert!(!net::valid_mod_net_message("minecraft:state", &[]));
    assert!(!net::valid_mod_net_message("horizon:state", &[]));
    assert!(!net::valid_mod_net_message("mymod", &[]));
    assert!(!net::valid_mod_net_message("mymod:", &[]));
    assert!(!net::valid_mod_net_message(":state", &[]));
    assert!(!net::valid_mod_net_message("MyMod:state", &[]));
    assert!(!net::valid_mod_net_message("mymod:st:ate", &[]));
}

#[test]
fn a_server_mod_broadcasts_a_plugin_message_to_the_connected_players() {
    const BROADCAST: __host::Exports = __host::Exports {
        tick: |_| {
            assert!(net::broadcast_to_players("mymod:state", b"hi"));
            assert!(!net::broadcast_to_players("horizon:mod_net", b"no"));
        },
        ..SERVER_PLUGIN_EXPORTS
    };
    let reply = call_with_atlas(
        &BROADCAST,
        &request(Call::Tick(1), Input::default()),
        wire::VERSION,
        server_players_atlas,
    );
    assert!(!reply.panicked);
    for player in [0x1234_u128, 0xabcd_u128] {
        assert!(reply.out.contains(&__host::Output::ServerPlugin {
            player,
            channel: "mymod:state".into(),
            data: b"hi".to_vec(),
        }));
    }
    assert_eq!(reply.out.len(), 2);
}

#[test]
fn an_old_host_has_no_players_to_broadcast_to() {
    const BROADCAST: __host::Exports = __host::Exports {
        tick: |_| {
            assert!(!net::broadcast_to_players("mymod:state", b"hi"));
        },
        ..SERVER_PLUGIN_EXPORTS
    };
    let reply = call_with(
        &BROADCAST,
        &request(Call::Tick(2), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert!(reply.out.is_empty());
}

#[test]
fn a_server_mod_announces_plugin_channels_to_players() {
    let player = 0x0011_2233_4455_6677_8899_aabb_ccdd_eeff;
    const REGISTER: __host::Exports = __host::Exports {
        tick: |_| {
            let player = 0x0011_2233_4455_6677_8899_aabb_ccdd_eeff;
            assert!(net::server_register_channels(
                &[player, player],
                &["mymod:state", "mymod:ready"]
            ));
            assert!(net::server_unregister_channel(player, "mymod:state"));
            assert!(net::server_unregister_channels(
                &[player, player],
                &["mymod:ready", "mymod:state"]
            ));
            assert!(!net::server_register_channel(player, "horizon:mod_net"));
            assert!(!net::server_register_channels(&[], &["mymod:state"]));
            assert!(!net::server_register_channels(&[player], &[]));
            assert!(!net::server_register_channel(player, "bad"));
        },
        ..SERVER_PLUGIN_EXPORTS
    };
    let reply = call_with(
        &REGISTER,
        &request(Call::Tick(3), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert_eq!(
        reply.out,
        vec![
            __host::Output::ServerPlugin {
                player,
                channel: "minecraft:register".into(),
                data: b"mymod:state\0mymod:ready\0".to_vec(),
            },
            __host::Output::ServerPlugin {
                player,
                channel: "minecraft:unregister".into(),
                data: b"mymod:state\0".to_vec(),
            },
            __host::Output::ServerPlugin {
                player,
                channel: "minecraft:unregister".into(),
                data: b"mymod:ready\0mymod:state\0".to_vec(),
            },
        ]
    );
}

#[test]
fn a_frame_rebinds_a_named_key_and_caps_item_claims() {
    __host::with(|s| {
        s.keys.clear();
        s.claims.clear();
    });
    let reply = call_with(
        &KEYS_AND_CLAIMS_EXPORTS,
        &request(Call::Frame(0.0), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert_eq!(
        reply.keys,
        vec![
            __host::ModKey {
                name: "fp_action".into(),
                label: "Inspect".into(),
                key: "key.keyboard.i".into(),
            },
            __host::ModKey {
                name: "fp_other".into(),
                label: "Swap".into(),
                key: "key.keyboard.g".into(),
            },
        ]
    );
    assert_eq!(reply.claims.len(), 64);
    assert_eq!(
        reply.claims.first().map(String::as_str),
        Some("minecraft:item0")
    );
    assert_eq!(
        reply.claims.last().map(String::as_str),
        Some("minecraft:item63")
    );
    assert_eq!(
        reply
            .out
            .iter()
            .filter(|out| **out == __host::Output::Keys)
            .count(),
        3
    );
}

#[test]
fn a_frame_reads_the_servers_broadcast_chat() {
    CALLS.with(|c| c.borrow_mut().clear());
    let reply = call_with_atlas(
        &SERVER_CHAT_EXPORTS,
        &request(Call::Frame(1.0), Input::default()),
        wire::VERSION,
        server_chat_atlas,
    );
    assert!(!reply.panicked);
    assert_eq!(
        CALLS.with(|c| c.borrow().clone()),
        vec![
            "chat:00000000000000000000000000001234|Alice|4|hello",
            "chat:0000000000000000000000000000abcd|Bob|0|world",
        ]
    );
}

#[test]
fn an_old_host_has_no_broadcast_chat_to_report() {
    CALLS.with(|c| c.borrow_mut().clear());
    let reply = call_with_atlas(
        &SERVER_CHAT_EXPORTS,
        &request(Call::Frame(2.0), Input::default()),
        wire::VERSION,
        old_host_atlas,
    );
    assert!(!reply.panicked);
    assert!(CALLS.with(|c| c.borrow().is_empty()));
}

#[test]
fn a_frame_clamps_shake_and_drops_refused_strengths() {
    const SHAKE: __host::Exports = __host::Exports {
        frame: |_| {
            render::shake(2.5, 90.0);
            render::shake(f32::NAN, 1.0);
            render::shake(0.5, 0.0);
            render::shake(-1.0, 2.0);
        },
        ..EXPORTS
    };
    let reply = call_with(
        &SHAKE,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    let shakes: Vec<_> = reply
        .out
        .iter()
        .filter_map(|out| match out {
            __host::Output::Shake { strength, seconds } => Some((*strength, *seconds)),
            _ => None,
        })
        .collect();
    assert_eq!(shakes, [(1.0, 60.0)]);
}

#[test]
fn a_frame_reads_whether_the_server_takes_mod_messages() {
    use horizon_mod_sdk::net;

    thread_local! {
        static SEEN: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
    }
    const AVAILABLE: __host::Exports = __host::Exports {
        frame: |_| SEEN.with(|seen| seen.borrow_mut().push(net::available())),
        ..EXPORTS
    };
    SEEN.with(|seen| seen.borrow_mut().clear());
    __host::with(|s| s.snapshot.mod_net = true);
    let first = call_with(
        &AVAILABLE,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    __host::with(|s| s.snapshot.mod_net = false);
    let second = call_with(
        &AVAILABLE,
        &request(Call::Frame(0.2), Input::default()),
        wire::VERSION,
    );
    assert!(!first.panicked && !second.panicked);
    assert_eq!(SEEN.with(|seen| seen.borrow().clone()), [true, false]);
}

#[test]
fn a_frame_reads_the_live_send_state() {
    use horizon_mod_sdk::net;

    extern "C" fn no_send_state_atlas(
        ctx: *mut c_void,
        kind: u32,
        req: *const u8,
        len: usize,
        reply: wire::ReplyFn,
        reply_ctx: *mut c_void,
    ) {
        if kind == net::SEND_STATE_READ {
            let out: [u8; 0] = [];
            reply(reply_ctx, out.as_ptr(), 0);
        } else {
            atlas(ctx, kind, req, len, reply, reply_ctx);
        }
    }

    thread_local! {
        static SEEN: RefCell<Vec<Option<net::SendState>>> = const { RefCell::new(Vec::new()) };
    }
    const SEND_STATE: __host::Exports = __host::Exports {
        frame: |_| SEEN.with(|seen| seen.borrow_mut().push(net::send_state())),
        ..EXPORTS
    };
    let frame = request(Call::Frame(0.1), Input::default());
    SEEN.with(|seen| seen.borrow_mut().clear());
    let live = call_with_atlas(&SEND_STATE, &frame, wire::VERSION, joined_send_state_atlas);
    let old = call_with_atlas(&SEND_STATE, &frame, wire::VERSION, no_send_state_atlas);
    assert!(!live.panicked && !old.panicked);
    assert_eq!(
        SEEN.with(|seen| seen.borrow().clone()),
        [
            Some(net::SendState {
                server: Server::Integrated,
                mod_net: true,
            }),
            None
        ]
    );
}

#[test]
fn a_frame_reads_the_cursor_of_the_mods_screen() {
    use horizon_mod_sdk::ui;

    thread_local! {
        static SEEN: RefCell<Vec<Option<ui::Point>>> = const { RefCell::new(Vec::new()) };
    }
    const CURSOR: __host::Exports = __host::Exports {
        frame: |_| SEEN.with(|seen| seen.borrow_mut().push(ui::cursor())),
        ..EXPORTS
    };
    SEEN.with(|seen| seen.borrow_mut().clear());
    let shown = request(
        Call::Frame(0.1),
        Input {
            cursor: Some(Some(ui::Point { x: 12.0, y: 34.0 })),
            ..Input::default()
        },
    );
    let hidden = request(
        Call::Frame(0.2),
        Input {
            cursor: Some(None),
            ..Input::default()
        },
    );
    let first = call_with(&CURSOR, &shown, wire::VERSION);
    let second = call_with(&CURSOR, &hidden, wire::VERSION);
    assert!(!first.panicked && !second.panicked);
    assert_eq!(
        SEEN.with(|seen| seen.borrow().clone()),
        [Some(ui::Point { x: 12.0, y: 34.0 }), None]
    );
}

#[test]
fn a_tick_drains_typed_characters_once() {
    use horizon_mod_sdk::input;

    const TYPED: __host::Exports = __host::Exports {
        tick: |_| {
            assert_eq!(
                input::poll_typed(),
                [
                    input::Typed::Text("hi".into()),
                    input::Typed::Key("key.keyboard.enter".into()),
                ]
            );
            assert!(input::poll_typed().is_empty());
        },
        ..EXPORTS
    };
    let reply = call_with(
        &TYPED,
        &request(
            Call::Tick(3),
            Input {
                typed: vec![
                    input::Typed::Text("hi".into()),
                    input::Typed::Key("key.keyboard.enter".into()),
                ],
                ..Input::default()
            },
        ),
        wire::VERSION,
    );
    assert!(!reply.panicked);
}

#[test]
fn a_frame_sends_sound_commands_and_clamped_player_motion() {
    const ACTIONS: __host::Exports = __host::Exports {
        init: || Ok(Registration::new().on_frame()),
        tick: |_| {},
        frame: |_| {
            world::run_commands(&[]);
            world::run_commands(&["say hi".into(), "give @s stone".into()]);
            world::play_sound("minecraft:click", Some((1.0, 2.0, 3.0)), 99.0, f32::NAN);
            world::play_sound("minecraft:click", None, -1.0, 9.0);
            world::push_player(100.0, f32::NAN, -9.0);
            world::push_player(100.0, -0.25, 0.0);
            assert!(world::carry_player(-100.0, 0.0, 0.0, -100.0));
            world::carry_player(0.0, 0.0, 0.0, f32::NAN);
            assert!(!world::carry_player(f32::NAN, 0.0, 0.0, 0.0));
            world::set_flying_speed(Some(999.0));
        },
        command: |_, _| Ok(None),
        chat: |_| {},
        player_chat: |_| {},
        plugin_message: |_, _| {},
        chat_info: |_| {},
        disconnect: |_| {},
        server_plugin_message: |_, _, _| {},
        incoming_chat: |_| {},
        server_player_joined: |_, _| {},
        server_player_left: |_, _| {},
    };
    __host::with(|s| {
        s.out.clear();
        s.flying_speed = None;
        s.snapshot.carried = true;
    });
    let reply = call_with(
        &ACTIONS,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert_eq!(reply.flying_speed, Some(__host::FLYING_SPEED_MAX));
    assert_eq!(
        reply.out,
        vec![
            __host::Output::Commands {
                commands: vec!["say hi".into(), "give @s stone".into()],
            },
            __host::Output::Sound {
                event: "minecraft:click".into(),
                at: Some([1.0, 2.0, 3.0]),
                volume: 16.0,
                pitch: 1.0,
            },
            __host::Output::Sound {
                event: "minecraft:click".into(),
                at: None,
                volume: 0.0,
                pitch: 4.0,
            },
            __host::Output::Push {
                velocity: [4.0, -0.25, 0.0],
            },
            __host::Output::Carry {
                delta: [0.0, 0.0, 0.0],
                turn: 0.0,
            },
        ]
    );
    const NO_SPEED: __host::Exports = __host::Exports {
        frame: |_| world::set_flying_speed(None),
        ..ACTIONS
    };
    let cleared = call_with(
        &NO_SPEED,
        &request(Call::Frame(0.2), Input::default()),
        wire::VERSION,
    );
    assert!(!cleared.panicked);
    assert_eq!(cleared.flying_speed, None);
}

#[test]
fn a_frame_sends_block_edits_and_column_reads() {
    const BLOCKS: __host::Exports = __host::Exports {
        init: || Ok(Registration::new().on_frame()),
        tick: |_| {},
        frame: |_| {
            let edit = world::BlockEdit {
                palette: vec!["minecraft:stone".into()],
                filters: vec![],
                runs: vec![world::BlockRun {
                    x: 1,
                    y: 2,
                    z: 3,
                    height: 2,
                    surface: Some(world::Heightmap::MotionBlocking),
                    block: 0,
                    only: None,
                }],
            };
            world::edit_blocks(&edit);
            let mut bad = edit.clone();
            bad.runs[0].block = 1;
            world::edit_blocks(&bad);
            world::surface_height(7, &[(1, 2)], world::Heightmap::MotionBlocking);
            world::read_columns(9, &[(3, 4)], world::Heightmap::OceanFloor, 2, 5);
            assert_eq!(
                world::poll_surface_heights(),
                [world::SurfaceHeights {
                    tag: 7,
                    heights: vec![Some(64), None],
                }]
            );
            assert!(world::poll_surface_heights().is_empty());
            assert_eq!(
                world::poll_columns(),
                [world::ColumnBlocks {
                    tag: 9,
                    palette: vec!["minecraft:stone".into()],
                    bases: vec![Some(40)],
                    blocks: vec![0, 1],
                    tints: vec![0x112233],
                }]
            );
            assert!(world::poll_columns().is_empty());
        },
        command: |_, _| Ok(None),
        chat: |_| {},
        player_chat: |_| {},
        plugin_message: |_, _| {},
        chat_info: |_| {},
        disconnect: |_| {},
        server_plugin_message: |_, _, _| {},
        incoming_chat: |_| {},
        server_player_joined: |_, _| {},
        server_player_left: |_, _| {},
    };
    __host::with(|s| {
        s.out.clear();
        s.surface.clear();
        s.columns.clear();
    });
    let reply = call_with(
        &BLOCKS,
        &request(
            Call::Frame(0.1),
            Input {
                surface: vec![world::SurfaceHeights {
                    tag: 7,
                    heights: vec![Some(64), None],
                }],
                columns: vec![world::ColumnBlocks {
                    tag: 9,
                    palette: vec!["minecraft:stone".into()],
                    bases: vec![Some(40)],
                    blocks: vec![0, 1],
                    tints: vec![0x112233],
                }],
                ..Input::default()
            },
        ),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert_eq!(
        reply.out,
        vec![
            __host::Output::Edit {
                edit: world::BlockEdit {
                    palette: vec!["minecraft:stone".into()],
                    filters: vec![],
                    runs: vec![world::BlockRun {
                        x: 1,
                        y: 2,
                        z: 3,
                        height: 2,
                        surface: Some(world::Heightmap::MotionBlocking),
                        block: 0,
                        only: None,
                    }],
                },
            },
            __host::Output::Surface {
                tag: 7,
                columns: vec![(1, 2)],
                heightmap: world::Heightmap::MotionBlocking,
            },
            __host::Output::Columns {
                tag: 9,
                columns: vec![(3, 4)],
                heightmap: world::Heightmap::OceanFloor,
                below: 2,
                above: 5,
            },
        ]
    );
    __host::with(|s| {
        assert!(s.surface.is_empty());
        assert!(s.columns.is_empty());
    });
}

#[test]
fn a_frame_reads_the_view_hit_up_to_the_asked_distance() {
    thread_local! {
        static SEEN: RefCell<Vec<Option<world::Hit>>> = const { RefCell::new(Vec::new()) };
    }
    const RAYCAST: __host::Exports = __host::Exports {
        frame: |_| {
            SEEN.with(|seen| seen.borrow_mut().push(world::raycast(5.0)));
            SEEN.with(|seen| seen.borrow_mut().push(world::raycast(1.0)));
        },
        ..EXPORTS
    };
    let hit = world::Hit {
        block_x: 1,
        block_y: 64,
        block_z: -3,
        x: 1.5,
        y: 64.5,
        z: -2.5,
        block: "minecraft:stone".into(),
    };
    SEEN.with(|seen| seen.borrow_mut().clear());
    __host::with(|s| s.snapshot.view_hit = Some((3.0, hit.clone())));
    let near = call_with(
        &RAYCAST,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(!near.panicked);
    assert_eq!(
        SEEN.with(|seen| seen.borrow().clone()),
        [Some(hit.clone()), None]
    );
    __host::with(|s| s.snapshot.view_hit = None);
    let none = call_with(
        &RAYCAST,
        &request(Call::Frame(0.2), Input::default()),
        wire::VERSION,
    );
    assert!(!none.panicked);
    assert_eq!(SEEN.with(|seen| seen.borrow()[2..].to_vec()), [None, None]);
}

#[test]
fn a_frame_can_clear_its_hud_panel_and_add_a_local_chat_line() {
    const SET: __host::Exports = __host::Exports {
        init: || Ok(Registration::new()),
        tick: |_| {},
        frame: |_| {
            hud::set_panel(
                hud::Corner::BottomRight,
                &[hud::Line {
                    text: "on".into(),
                    color: 0xff_ff_ff,
                }],
            );
        },
        command: |_, _| Ok(None),
        chat: |_| {},
        player_chat: |_| {},
        plugin_message: |_, _| {},
        chat_info: |_| {},
        disconnect: |_| {},
        server_plugin_message: |_, _, _| {},
        incoming_chat: |_| {},
        server_player_joined: |_, _| {},
        server_player_left: |_, _| {},
    };
    const CLEAR: __host::Exports = __host::Exports {
        frame: |_| {
            chat::client("local note");
            hud::clear();
        },
        ..SET
    };
    __host::with(|s| {
        s.panel = None;
        s.out.clear();
        s.name = "Demo".into();
    });
    let set = call_with(
        &SET,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(!set.panicked);
    let (corner, lines) = set.panel.expect("panel before clear");
    assert_eq!(corner, hud::Corner::BottomRight);
    assert_eq!(
        lines,
        [hud::Line {
            text: "on".into(),
            color: 0xff_ff_ff,
        }]
    );
    let clear = call_with(
        &CLEAR,
        &request(Call::Frame(0.2), Input::default()),
        wire::VERSION,
    );
    assert!(!clear.panicked);
    assert_eq!(clear.panel, None);
    assert_eq!(
        clear.out,
        [__host::Output::Chat {
            name: "Demo".into(),
            text: "local note".into(),
        }]
    );
}

#[test]
fn storage_round_trips_keys_and_refuses_paths_outside_its_dir() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT: AtomicUsize = AtomicUsize::new(0);
    const STORAGE: __host::Exports = __host::Exports {
        init: || Ok(Registration::new()),
        tick: |_| {},
        frame: |_| {},
        command: |_, _| Ok(None),
        chat: |_| {},
        player_chat: |_| {},
        plugin_message: |_, _| {},
        chat_info: |_| {},
        disconnect: |_| {},
        server_plugin_message: |_, _, _| {},
        incoming_chat: |_| {},
        server_player_joined: |_, _| {},
        server_player_left: |_, _| {},
    };
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("horizon-sdk-storage-{}-{n}", std::process::id()));
    let outside = format!("horizon-sdk-outside-{}-{n}", std::process::id());
    let _ = std::fs::remove_dir_all(&dir);
    let init = call_with(
        &STORAGE,
        &request(
            Call::Init {
                id: "store".into(),
                name: "Store".into(),
                data_dir: dir.to_string_lossy().into_owned(),
            },
            Input::default(),
        ),
        wire::VERSION,
    );
    assert!(!init.panicked);
    assert_eq!(horizon_mod_sdk::storage::set("a.b-c_d", b"first"), Ok(()));
    assert_eq!(horizon_mod_sdk::storage::set("a.b-c_d", b"second"), Ok(()));
    assert_eq!(
        horizon_mod_sdk::storage::get("a.b-c_d"),
        Some(b"second".to_vec())
    );
    assert!(horizon_mod_sdk::storage::set("A", b"bad").is_err());
    assert!(horizon_mod_sdk::storage::set(".", b"bad").is_err());
    assert!(horizon_mod_sdk::storage::set("..", b"bad").is_err());
    assert!(horizon_mod_sdk::storage::set(&format!("../{outside}"), b"bad").is_err());
    assert!(horizon_mod_sdk::storage::get("../escape").is_none());
    assert!(
        !dir.parent()
            .expect("temp dir parent")
            .join(&outside)
            .exists()
    );
    horizon_mod_sdk::storage::delete("a.b-c_d");
    assert_eq!(horizon_mod_sdk::storage::get("a.b-c_d"), None);
    horizon_mod_sdk::storage::delete("../escape");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn screen_open_refresh_and_close_are_reported_once() {
    use horizon_mod_sdk::{input, ui};

    const OPEN: __host::Exports = __host::Exports {
        frame: |_| {
            ui::show(&[ui::Draw::Text((
                "Open".into(),
                ui::Point { x: 1.0, y: 2.0 },
                0xff_ff_ff,
                false,
            ))]);
        },
        ..EXPORTS
    };
    const REFRESH: __host::Exports = __host::Exports {
        frame: |_| {
            ui::show(&[ui::Draw::Fill((ui::Rect::default(), 0x11_22_33))]);
        },
        ..EXPORTS
    };
    const CLOSE: __host::Exports = __host::Exports {
        frame: |_| ui::close(),
        ..EXPORTS
    };
    __host::with(|s| {
        s.screen = None;
        s.out.clear();
        s.typed = vec![input::Typed::Text("stale".into())];
    });
    let opened = call_with(
        &OPEN,
        &request(Call::Frame(0.1), Input::default()),
        wire::VERSION,
    );
    assert!(!opened.panicked);
    assert_eq!(opened.out, [__host::Output::Screen { open: true }]);
    assert_eq!(
        opened.screen,
        Some(vec![ui::Draw::Text((
            "Open".into(),
            ui::Point { x: 1.0, y: 2.0 },
            0xff_ff_ff,
            false,
        ))])
    );
    let refreshed = call_with(
        &REFRESH,
        &request(Call::Frame(0.2), Input::default()),
        wire::VERSION,
    );
    assert!(!refreshed.panicked);
    assert!(refreshed.out.is_empty());
    assert_eq!(
        refreshed.screen,
        Some(vec![ui::Draw::Fill((ui::Rect::default(), 0x11_22_33))])
    );
    let closed = call_with(
        &CLOSE,
        &request(Call::Frame(0.3), Input::default()),
        wire::VERSION,
    );
    assert!(!closed.panicked);
    assert_eq!(closed.out, [__host::Output::Screen { open: false }]);
    assert_eq!(closed.screen, None);
    __host::with(|s| assert!(s.typed.is_empty()));
    let again = call_with(
        &CLOSE,
        &request(Call::Frame(0.4), Input::default()),
        wire::VERSION,
    );
    assert!(!again.panicked);
    assert!(again.out.is_empty());
}

#[test]
fn a_frame_sends_log_levels_and_stops_at_the_wire_limit() {
    let reply = call_with(
        &LOG_EXPORTS,
        &request(Call::Frame(0.25), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert_eq!(reply.logs.len(), 256);
    assert_eq!(
        reply.logs[..4],
        [
            (4, "debug".to_owned()),
            (3, "info".to_owned()),
            (2, "warn".to_owned()),
            (1, "error".to_owned())
        ]
    );
    assert_eq!(reply.logs[255].1, "line 251");
}

#[test]
fn a_mod_reads_the_clipboard_from_the_snapshot() {
    let copied = call_with(
        &CLIPBOARD_READ_EXPORTS,
        &request(
            Call::Frame(0.1),
            Input {
                snapshot: Some(__host::Snapshot {
                    clipboard: "copied".into(),
                    ..__host::Snapshot::default()
                }),
                ..Input::default()
            },
        ),
        wire::VERSION,
    );
    assert!(!copied.panicked);
    assert!(copied.out.contains(&__host::Output::Chat {
        name: String::new(),
        text: "[copied]".into(),
    }));

    let empty = call_with(
        &CLIPBOARD_READ_EXPORTS,
        &request(
            Call::Frame(0.2),
            Input {
                snapshot: Some(__host::Snapshot::default()),
                ..Input::default()
            },
        ),
        wire::VERSION,
    );
    assert!(!empty.panicked);
    assert!(empty.out.contains(&__host::Output::Chat {
        name: String::new(),
        text: "[]".into(),
    }));
}

extern "C" fn live_clipboard_atlas(
    ctx: *mut c_void,
    kind: u32,
    req: *const u8,
    len: usize,
    reply: wire::ReplyFn,
    reply_ctx: *mut c_void,
) {
    if kind == wire::CLIPBOARD_READ {
        let out = postcard::to_allocvec(&"copied outside the game").unwrap();
        reply(reply_ctx, out.as_ptr(), out.len());
    } else {
        atlas(ctx, kind, req, len, reply, reply_ctx);
    }
}

#[test]
fn a_frame_reads_the_live_clipboard_instead_of_the_snapshot() {
    let reply = call_with_atlas(
        &CLIPBOARD_READ_EXPORTS,
        &request(
            Call::Frame(0.3),
            Input {
                snapshot: Some(__host::Snapshot {
                    clipboard: "last tick".into(),
                    ..__host::Snapshot::default()
                }),
                ..Input::default()
            },
        ),
        wire::VERSION,
        live_clipboard_atlas,
    );
    assert!(!reply.panicked);
    assert!(reply.out.contains(&__host::Output::Chat {
        name: String::new(),
        text: "[copied outside the game]".into(),
    }));
}

const SERVER_PLAYER_EVENTS_EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {},
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |player, name| note(format!("joined:{player:032x}|{name}")),
    server_player_left: |player, name| note(format!("left:{player:032x}|{name}")),
};

#[test]
fn a_hosted_servers_player_events_reach_the_opted_in_mod() {
    CALLS.with(|c| c.borrow_mut().clear());
    let player = 0x0011_2233_4455_6677_8899_aabb_ccdd_eeff;
    let joined = call_with(
        &SERVER_PLAYER_EVENTS_EXPORTS,
        &request(
            Call::ServerPlayerJoined {
                player,
                name: "Bob".into(),
            },
            Input::default(),
        ),
        wire::VERSION,
    );
    assert!(!joined.panicked);
    let left = call_with(
        &SERVER_PLAYER_EVENTS_EXPORTS,
        &request(
            Call::ServerPlayerLeft {
                player,
                name: "Bob".into(),
            },
            Input::default(),
        ),
        wire::VERSION,
    );
    assert!(!left.panicked);
    CALLS.with(|c| {
        assert_eq!(
            c.borrow().as_slice(),
            [
                "joined:00112233445566778899aabbccddeeff|Bob",
                "left:00112233445566778899aabbccddeeff|Bob",
            ]
        );
    });
}

#[test]
fn a_frame_publishes_shader_pack_values_as_an_appended_output() {
    const SHADER_PARAMS_EXPORTS: __host::Exports = __host::Exports {
        init: || Ok(Registration::new().on_frame()),
        tick: |_| {},
        frame: |_| {
            let mut params = [[0.5; 4]; 8];
            params[1][2] = f32::NAN;
            params[7][3] = f32::INFINITY;
            render::shader_pack_params(params);
        },
        command: |_, _| Ok(None),
        chat: |_| {},
        player_chat: |_| {},
        plugin_message: |_, _| {},
        chat_info: |_| {},
        disconnect: |_| {},
        server_plugin_message: |_, _, _| {},
        incoming_chat: |_| {},
        server_player_joined: |_, _| {},
        server_player_left: |_, _| {},
    };
    let reply = call_with(
        &SHADER_PARAMS_EXPORTS,
        &request(Call::Frame(0.25), Input::default()),
        wire::VERSION,
    );
    assert_eq!(reply.out.len(), 1);
    let __host::Output::ShaderPackParams(got) = &reply.out[0] else {
        panic!("expected shader pack params");
    };
    assert_eq!(got[0], [0.5; 4]);
    assert!(got[1][2].is_nan());
    assert_eq!(got[7][3], 0.0);
}

#[test]
fn a_server_mod_shows_and_removes_one_players_boss_bar() {
    const BOSS_BAR_EXPORTS: __host::Exports = __host::Exports {
        tick: |_| {
            let bar = net::BossBarSettings {
                title: "Warden".into(),
                progress: 0.5,
                color: "green".into(),
                overlay: "notched_10".into(),
                darken: true,
                music: false,
                fog: false,
            };
            assert!(net::set_boss_bar(0x1234, 0x55, Some(bar.clone())));
            assert!(!net::set_boss_bar(
                0x1234,
                0x55,
                Some(net::BossBarSettings {
                    color: "cyan".into(),
                    ..bar
                })
            ));
            assert!(net::set_boss_bar(0x1234, 0x55, None));
        },
        ..SERVER_PLUGIN_EXPORTS
    };
    let reply = call_with(
        &BOSS_BAR_EXPORTS,
        &request(Call::Tick(2), Input::default()),
        wire::VERSION,
    );
    assert!(!reply.panicked);
    assert_eq!(reply.out.len(), 2);
    assert_eq!(
        reply.out[0],
        __host::Output::ServerBossBar(
            0x1234,
            0x55,
            Some(net::BossBarSettings {
                title: "Warden".into(),
                progress: 0.5,
                color: "green".into(),
                overlay: "notched_10".into(),
                darken: true,
                music: false,
                fog: false,
            })
        )
    );
    assert_eq!(
        reply.out[1],
        __host::Output::ServerBossBar(0x1234, 0x55, None)
    );
}
