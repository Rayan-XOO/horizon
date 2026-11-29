//! Geometry the frame builds on the CPU each time it draws: the breaking cracks (`cracks`), the sun,
//! moon and stars (`celestial_geometry`), the first-person hand and arm (`hand_geometry`,
//! `first_person_arm`) and the rain and snow around the camera (`weather_geometry`).
use super::*;

fn tint_hand_layer(base: u32, tint: u32) -> u32 {
    let channel =
        |shift: u32| (((base >> shift) & 255u32) * ((tint >> shift) & 255u32) / 255u32) << shift;
    channel(24) | channel(16) | channel(8) | channel(0)
}

fn find_hand_model_part<'a>(
    part: &'a horizon_client::mobs::Part,
    name: &str,
) -> Option<&'a horizon_client::mobs::Part> {
    if part.name == name {
        return Some(part);
    }
    part.children
        .iter()
        .find_map(|child| find_hand_model_part(child, name))
}

fn hand_layer_part<'a>(
    player_model: Option<&'a horizon_client::mobs::Part>,
    arm: Option<&'a horizon_client::mobs::Part>,
    layer: &horizon_client::sdk_visuals::HandLayerSpec,
) -> Option<&'a horizon_client::mobs::Part> {
    match layer.part {
        horizon_client::sdk_visuals::HandLayerPart::Arm => arm,
        horizon_client::sdk_visuals::HandLayerPart::Sleeve => player_model.and_then(|model| {
            find_hand_model_part(
                model,
                if layer.left {
                    "left_sleeve"
                } else {
                    "right_sleeve"
                },
            )
        }),
    }
}

impl Game<'_> {
    /// The cracks to draw and their stage sprite's atlas origin: our own mining and the
    /// other players' (`renderBlockDestroyAnimation`: within 32 blocks of the camera, the
    /// furthest progress on each block).
    pub(super) fn cracks(&self, camera: glam::DVec3) -> Vec<([i32; 3], [f32; 2])> {
        let names = crack_stage_names(&self.gui.atlas.sprites, self.settings.improved_transparency);
        let mut stages: Vec<([i32; 3], u32)> = Vec::new();
        let mut add = |pos: [i32; 3], stage: u32| match stages.iter_mut().find(|c| c.0 == pos) {
            Some(c) => c.1 = c.1.max(stage),
            None => stages.push((pos, stage)),
        };
        if let Some(m) = &self.mining
            && m.progress > 0.0
        {
            add(m.pos, ((m.progress * 10.0) as u32).min(9));
        }
        let now = self.world.game_time;
        for (pos, stage, at) in self.destroying.values() {
            if now.saturating_sub(*at) <= 400 {
                add(*pos, u32::from(*stage));
            }
        }
        stages
            .into_iter()
            .filter(|(pos, _)| {
                let d = glam::DVec3::new(f64::from(pos[0]), f64::from(pos[1]), f64::from(pos[2]))
                    + 0.5
                    - camera;
                d.length_squared() <= 1024.0
            })
            .filter_map(|(pos, stage)| {
                let name = names.get(stage as usize)?;
                let r = self.gui.atlas.sprites.get(*name)?;
                Some((pos, [r.u0, r.v0]))
            })
            .collect()
    }
    /// SkyRenderer.renderSunMoonAndStars: bodies on a frame rotated Y -90 then X by angle.
    /// Returns the sun and moon quads, and the stars' frame and brightness
    /// (the renderer keeps their geometry, built once). The bodies fade with
    /// the rain (`rainBrightness = 1 - rainLevel`, their colour's alpha).
    pub(super) fn celestial_geometry(
        &self,
        sky: &horizon_client::environment::Sky,
        rain: f32,
    ) -> (Vec<Vertex>, Option<(glam::Mat4, f32)>) {
        let body_color =
            0x00FF_FFFF | (((1.0 - rain).clamp(0.0, 1.0) * 255.0).round() as u32) << 24;
        let mut out = Vec::new();
        let atlas = &self.gui.atlas;
        let frame = |angle: f32| {
            glam::Mat4::from_rotation_y((-90.0f32).to_radians())
                * glam::Mat4::from_rotation_x(angle.to_radians())
        };
        let mut body = |name: &str, angle: f32, size: f32, moon: bool| {
            let Some(r) = atlas.sprites.get(name).copied() else {
                return;
            };
            // How brightly HDR output lets the body shine (mesher::hdr_tier):
            // the moon at the low tier, not the sun's.
            let tier = if moon {
                horizon_client::mesher::LOW
            } else {
                horizon_client::mesher::VERY_BRIGHT
            };
            let m = frame(angle);
            let corners = [(-size, -size), (size, -size), (size, size), (-size, size)];
            // buildCelestialQuad (sun) vs buildMoonPhases: the moon's UVs run
            // the other way round.
            let uv = if moon {
                [[r.u1, r.v1], [r.u0, r.v1], [r.u0, r.v0], [r.u1, r.v0]]
            } else {
                [[r.u0, r.v0], [r.u1, r.v0], [r.u1, r.v1], [r.u0, r.v1]]
            };
            for ((x, z), uv) in corners.iter().zip(uv) {
                let p = m.transform_point3(glam::Vec3::new(*x, 100.0, *z));
                out.push(Vertex {
                    normal: [0; 4],
                    pos: p.to_array(),
                    uv,
                    layer: 2 | u32::from(tier) << 16,
                    color: body_color,
                    light: 0,

                    glint_uv: [0.0, 0.0],
                });
            }
        };
        body("environment/celestial/sun", sky.sun_angle, 30.0, false);
        let phases = [
            "full_moon",
            "waning_gibbous",
            "third_quarter",
            "waning_crescent",
            "new_moon",
            "waxing_crescent",
            "first_quarter",
            "waxing_gibbous",
        ];
        let phase = phases[(self.view_day_time() / 24000).rem_euclid(8) as usize];
        body(
            &format!("environment/celestial/moon/{phase}"),
            sky.moon_angle,
            20.0,
            true,
        );
        // SkyRenderer.renderStars: the static star buffer on the same frame.
        let stars =
            (sky.star_brightness > 0.0).then(|| (frame(sky.star_angle), sky.star_brightness));
        (out, stars)
    }
    /// `renderPlayerHand` (`AvatarRenderer.renderHand`): the player's own
    /// `left` or right arm with its skin at pose `m`, in its rest pose
    /// turned 0.1 radians outwards.
    pub(super) fn first_person_arm(
        &self,
        hand: horizon_client::first_person::Hand,
        left: bool,
        m: glam::Mat4,
        light: u32,
        out: &mut Vec<Vertex>,
    ) {
        let slim = self.player_model.as_ref().is_some_and(|m| m.slim);
        let Some(arm) = self.res.player_arm(slim, left).as_ref() else {
            return;
        };
        // The player's own skin, as the inventory's model shows it.
        let sprites = &self.gui.atlas.sprites;
        // The profile screen's skin (Android) first: the model's skin can still be the
        // default one while a world loads, and the arm stayed Steve's.
        let Some(r) = self
            .local_skin
            .location()
            .and_then(|skin| sprites.get(skin))
            .or_else(|| {
                self.player_model
                    .as_ref()
                    .and_then(|m| m.skin.as_deref())
                    .and_then(|skin| sprites.get(skin))
            })
            .or_else(|| sprites.get("entity/player/wide/steve"))
            .copied()
        else {
            return;
        };
        let z_rot = if left { -0.1 } else { 0.1 };
        let pose = |p: &horizon_client::mobs::Part| {
            let mut pose = p.pose;
            pose[3] = 0.0;
            pose[4] = 0.0;
            pose[5] = if p.name == arm.name { z_rot } else { 0.0 };
            let extra = self.sdk_arm_part_pose(hand, &p.name);
            pose[0] += extra[0];
            pose[1] += extra[1];
            pose[2] += extra[2];
            pose[3] += extra[3].to_radians();
            pose[4] += extra[4].to_radians();
            pose[5] += extra[5].to_radians();
            pose[6] *= extra[6];
            pose[7] *= extra[7];
            pose[8] *= extra[8];
            pose
        };
        horizon_client::mobs::render_model(arm, m, &pose, [r.u0, r.v0, r.u1, r.v1], light, 0, out);
    }

    fn sdk_hand_layers(
        &self,
        hand: Hand,
        i: usize,
        m: glam::Mat4,
        light: u32,
        out: &mut Vec<Vertex>,
    ) {
        let layers = horizon_client::sdk_visuals::hand_layers(i);
        if layers.is_empty() {
            return;
        }
        let slim = self.player_model.as_ref().is_some_and(|m| m.slim);
        let player_model = self.res.player_type().as_ref().map(|kind| &*kind.model);
        for layer in layers {
            let Some(part) = hand_layer_part(
                player_model,
                self.res.player_arm(slim, layer.left).as_ref(),
                &layer,
            ) else {
                continue;
            };
            let Some(r) = self.gui.atlas.sprites.get(&*layer.texture).copied() else {
                continue;
            };
            let z_rot = if layer.left { -0.1 } else { 0.1 };
            let pose = |p: &horizon_client::mobs::Part| {
                let mut pose = p.pose;
                pose[3] = 0.0;
                pose[4] = 0.0;
                pose[5] = if p.name == part.name { z_rot } else { 0.0 };
                let extra = self.sdk_arm_part_pose(hand, &p.name);
                pose[0] += extra[0];
                pose[1] += extra[1];
                pose[2] += extra[2];
                pose[3] += extra[3].to_radians();
                pose[4] += extra[4].to_radians();
                pose[5] += extra[5].to_radians();
                pose[6] *= extra[6];
                pose[7] *= extra[7];
                pose[8] *= extra[8];
                pose
            };
            let light = if layer.full_bright {
                horizon_client::mobs::render::FULL_BRIGHT
            } else {
                light
            };
            let start = out.len();
            horizon_client::mobs::render_model(
                part,
                m,
                &pose,
                [r.u0, r.v0, r.u1, r.v1],
                light,
                0,
                out,
            );
            for vertex in &mut out[start..] {
                vertex.color = tint_hand_layer(vertex.color, layer.color);
                if layer.full_bright {
                    vertex.normal = [0; 4];
                }
            }
        }
    }

    /// Draw the SDK's extra first-person item models with the same pose as
    /// the held item. A full-bright layer uses the unlit item pipeline.
    fn submit_sdk_held_item_layers(
        &self,
        hand: Hand,
        source: &horizon_client::items::ItemStack,
        owner: &horizon_assets::item_model::OwnerState,
        context: horizon_assets::item_model::DisplayContext,
        seed: i32,
        cit_hand: horizon_client::cit::Hand,
        pose: glam::Mat4,
        light: u32,
        out: &mut Vec<Vertex>,
    ) {
        for layer in self.sdk_held_item_layers(hand) {
            let view = super::sdk_mods::hand_visual::with_item(source, layer.item);
            let state = self.resolve_item_in_hand(&view, context, Some(owner), seed, cit_hand);
            let layer_pose = if layer.pose == [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0] {
                pose
            } else {
                pose * native_hooks::hand_pose_matrix(layer.pose)
            };
            let light = if layer.full_bright {
                horizon_client::mobs::render::FULL_BRIGHT
            } else {
                light
            };
            let start = out.len();
            if layer.full_bright {
                self.submit_item_unlit(&state, layer_pose, light, out);
            } else {
                self.submit_item_world(&state, layer_pose, light, out);
            }
            if let Some(color) = layer.color {
                let tint = horizon_client::sdk_visuals::tint_color(color);
                for vertex in &mut out[start..] {
                    vertex.color = tint_hand_layer(vertex.color, tint);
                }
            }
        }
    }

    /// FirstPersonHandsAndItemsRenderer: the right arm or the held items of
    /// both hands in view space, converted to camera-relative world space,
    /// and where the arm and each item start, with the `currentRenderedItemId`
    /// a shader pack reads for them.
    pub(super) fn hand_geometry(&mut self, alpha: f64) -> (Vec<Vertex>, Vec<(u32, i32)>) {
        let mut out = Vec::new();
        let mut runs = Vec::new();
        // F1 hides both; a native HUD mode may keep the hands visible. The
        // replay player's hands remain visible in first person; freecam has
        // no player-view hand.
        if !fov::studio_draws_hand(
            self.studio.flying(),
            self.ui.hands_drawn(
                self.spectator(),
                self.sleeping.is_some(),
                self.camera_type.first_person(),
                self.player
                    .as_ref()
                    .is_some_and(|p| !p.health.dead_or_dying()),
                self.screen == Screen::Dead,
            ),
        ) {
            return (out, runs);
        }
        let a = alpha as f32;
        // FirstPersonHandsAndItemsRenderer: the swing goes to the hand that
        // swings; each hand has its inverse arm height (the swap scale is 1
        // for every item but spears).
        let (mut heights, attacks) = self.first_person_hand_animation(a);
        // The hand sway: both hands turn by a tenth of the bobs' lag.
        let to_world = self.sway.to_world(a, &self.view);
        let eye = self.eye_position().unwrap_or_default();
        let light = self.world.light(
            eye[0].floor() as i32,
            eye[1].floor() as i32,
            eye[2].floor() as i32,
        );
        let packed = (u32::from(light >> 4) * 16) | ((u32::from(light & 15) * 16) << 8);
        let shown = self.hands_shown();
        let used_hand = self.used_hand();
        let spinning = self
            .player
            .as_ref()
            .is_some_and(|p| p.auto_spin_attack_ticks > 0);
        let items = self.visible_hand_items();
        let off_hand_empty = items[1].is_none();
        // Combat feel Legacy: a sword is held up while use is held, as 1.8.9's block looked.
        // Only the picture changes: the clicks and what they send stay 26.3's.
        let legacy_block = self.pvp_legacy_look()
            && self.right
            && self.screen == Screen::Playing
            && items[0]
                .as_ref()
                .is_some_and(|s| s.item.ends_with("_sword"))
            && match used_hand {
                None => true,
                Some(Hand::Off) => items[1]
                    .as_ref()
                    .is_some_and(|s| &*s.item == "minecraft:shield"),
                Some(Hand::Main) => false,
            };
        for (i, (hand, item)) in Hand::BOTH.into_iter().zip(items).enumerate() {
            if !shown[i] {
                continue;
            }
            let scale = item.as_ref().map_or(1.0, |stack| {
                self.pack
                    .item_renderer
                    .models
                    .swap_animation_scale(&horizon_client::item_render::stack_view(stack))
            });
            let mut attack = attacks[i];
            self.sdk_swing_progress(hand, &mut attack);
            self.sdk_equip_progress(hand, &mut heights[i]);
            let inverse_height =
                horizon_client::first_person::equip_displacement(heights[i], scale);
            let mut canceled = false;
            self.native_render_hand(
                hand,
                item.as_ref(),
                a,
                attack,
                inverse_height,
                &mut canceled,
            );
            if canceled {
                continue;
            }
            let (mut x, mut y, mut z, mut pitch, mut yaw, mut roll, mut pose_scale) =
                (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0);
            self.native_render_hand_pose(
                hand,
                item.as_ref(),
                a,
                attack,
                inverse_height,
                &mut x,
                &mut y,
                &mut z,
                &mut pitch,
                &mut yaw,
                &mut roll,
                &mut pose_scale,
            );
            // No mod moved the hand (always so without one): no matrices to build.
            let pose = [x, y, z, pitch, yaw, roll, pose_scale];
            let to_world = pose_view(to_world, pose);
            let mut arm_pose = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0];
            self.sdk_render_arm_pose(hand, &mut arm_pose);
            let to_arm = pose_view(to_world, arm_pose);
            // The main hand on its arm, the off hand on the other one.
            let left = self.settings.main_hand_left != (hand == Hand::Off);
            // A Legacy sword held up hides the off hand's shield.
            if hand == Hand::Off && legacy_block {
                self.sdk_hand_layers(hand, i, to_arm, packed, &mut out);
                continue;
            }
            let Some(stack) = item else {
                if !horizon_client::sdk_visuals::arm_visible(i) {
                    self.sdk_hand_layers(hand, i, to_arm, packed, &mut out);
                    continue;
                }
                // renderArmWithItem: only the main hand's empty arm shows,
                // on the main arm (the left one with the main hand set to
                // left), and not while the player is invisible.
                if hand == Hand::Off || self.own_invisible() {
                    continue;
                }
                // renderPlayerArm
                let m = to_arm
                    * horizon_client::first_person::player_arm_pose(left, inverse_height, attack);
                runs.push((out.len() as u32, 0));
                self.first_person_arm(hand, left, m, packed, &mut out);
                self.sdk_hand_layers(hand, i, m, packed, &mut out);
                continue;
            };
            let viewed = self.sdk_held_item_view(hand, &stack);
            let drawn = viewed.as_ref().unwrap_or(&stack);
            let item_id = self.rendered_item_id(&drawn.item);
            if let Some(id) = maps::map_id(&stack) {
                use horizon_client::first_person::{MapHold, map_arm_poses, one_handed_map_pose};
                let hold = MapHold::of(hand, off_hand_empty);
                // renderOneHandedMap and renderTwoHandedMap: the arms under
                // the map, unless the player is invisible.
                if !self.own_invisible() && horizon_client::sdk_visuals::arm_visible(i) {
                    runs.push((out.len() as u32, 0));
                    for (arm, pose) in map_arm_poses(hold, left, self.pitch, inverse_height, attack)
                    {
                        self.first_person_arm(hand, arm, to_arm * pose, packed, &mut out);
                    }
                }
                if horizon_client::sdk_visuals::item_visible(i) {
                    runs.push((out.len() as u32, item_id));
                    match hold {
                        MapHold::TwoHanded => self.two_handed_map_geometry(
                            to_world,
                            attack,
                            inverse_height,
                            id,
                            packed,
                            &mut out,
                        ),
                        MapHold::OneHanded => self.held_map(
                            to_world * one_handed_map_pose(left, inverse_height, attack),
                            id,
                            packed,
                            &mut out,
                        ),
                    }
                }
                self.sdk_hand_layers(hand, i, to_arm, packed, &mut out);
                continue;
            }
            let mut owner = self.player_owner(Some(&stack));
            // The other hand may hold an equal stack: only the used
            // hand's item is in use, only the main hand's selected.
            owner.using_this_item &= used_hand == Some(hand);
            if hand == Hand::Off {
                owner.is_selected = false;
                owner.is_carried = false;
            }
            // The hand renderer's copy of the main hand stack.
            owner.fishing_cast_with_this_item =
                self.main_hand_rod() && self.cast_rod() == Some(&stack);
            let using = owner.using_this_item && owner.use_item_remaining_ticks > 0;
            let ticks_used =
                owner.use_duration as f32 - (owner.use_item_remaining_ticks as f32 - a + 1.0);
            use horizon_client::first_person::ItemPose;
            // ItemUseAnimation.SPEAR.
            let spear = using
                .then(|| horizon_client::spear::Kinetic::of(&stack.item))
                .flatten()
                .map(|kinetic| ItemPose::Spear {
                    kinetic,
                    time_held: ticks_used,
                    ticks_since_hit: self.kinetic_hit_ticks(a),
                });
            let pose = match &*stack.item {
                _ if let Some(pose) = spear => pose,
                "minecraft:bow" if using => ItemPose::Bow { ticks_used },
                "minecraft:crossbow" => {
                    let charged = stack.data().is_some_and(|d| !d.charged.is_empty());
                    ItemPose::Crossbow {
                        ticks_used: (using && !charged).then_some(ticks_used),
                        charge_duration: owner.crossbow_charge_duration as f32,
                        // Only the main hand turns a charged crossbow aside.
                        charged: charged && hand == Hand::Main,
                    }
                }
                "minecraft:trident" if using => ItemPose::Trident { ticks_used },
                // ItemUseAnimation.BRUSH: applyBrushTransform.
                "minecraft:brush" if using => ItemPose::Brush {
                    remaining: owner.use_item_remaining_ticks as f32,
                    partial: a,
                },
                _ if using => {
                    let view = horizon_client::item_render::stack_view(&stack);
                    let mut animation = self
                        .pack
                        .item_renderer
                        .models
                        .components_view(&view)
                        .get("minecraft:consumable")
                        .map_or(horizon_world::consumable::UseAnimation::None, |c| {
                            horizon_client::first_person::consumable_animation(c)
                        });
                    self.native_use_animation(&stack, &mut animation);
                    self.sdk_use_animation(hand, &mut animation);
                    item_use::use_pose(
                        animation,
                        owner.use_item_remaining_ticks as f32,
                        owner.use_duration as f32,
                        a,
                    )
                }
                _ if spinning => ItemPose::SpinAttack,
                // ItemInHandRenderer: a STAB swing of this hand jabs.
                _ if self
                    .swing
                    .current
                    .is_some_and(|c| c.hand == hand && c.animation.kind == 2) =>
                {
                    ItemPose::Stab
                }
                _ => ItemPose::Swing,
            };
            let mut m = to_world
                * horizon_client::first_person::item_pose(left, inverse_height, attack, pose);
            // PvP & HUD's shield size (100% is vanilla's), toward the hand holding it.
            let shield_size = self.pvp_shield_size();
            if shield_size != 100 && &*stack.item == "minecraft:shield" {
                m *= glam::Mat4::from_scale(glam::Vec3::splat(f32::from(shield_size) / 100.0));
            }
            // Seeded by the player id plus the context ordinal.
            let (context, seed) = if left {
                (
                    horizon_assets::item_model::DisplayContext::FirstPersonLeftHand,
                    3,
                )
            } else {
                (
                    horizon_assets::item_model::DisplayContext::FirstPersonRightHand,
                    4,
                )
            };
            let cit_hand = if hand == Hand::Off {
                horizon_client::cit::Hand::Off
            } else {
                horizon_client::cit::Hand::Main
            };
            let mut state = self.resolve_item_in_hand(drawn, context, Some(&owner), seed, cit_hand);
            // Combat feel Legacy: 1.8.9's pose for a flat item drawn with vanilla's display.
            if self.pvp_legacy_look()
                && !state.layers.is_empty()
                && state
                    .layers
                    .iter()
                    .all(|l| horizon_client::first_person::is_modern_flat_display(&l.matrix, left))
                && let Some(legacy) = horizon_client::first_person::legacy_item_pose(
                    left,
                    inverse_height,
                    attack,
                    pose,
                    hand == Hand::Main && legacy_block,
                )
            {
                m = to_world * legacy;
            }
            let mut item_pose = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0];
            self.sdk_render_item_pose(hand, &mut item_pose);
            if item_pose != [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0] {
                m *= native_hooks::hand_pose_matrix(item_pose);
            }
            let glint = self.sdk_item_glint(hand);
            for (i, layer) in state.layers.iter_mut().enumerate() {
                let pose = self.sdk_item_part_pose(hand, i as u32);
                if pose != [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0] {
                    layer.matrix *= native_hooks::part_pose_matrix(pose);
                }
                layer.foil = held_item_foil(layer.foil, glint);
            }
            let item_light = block_entity_render::vertex_light(self.world.light(
                eye[0].floor() as i32,
                eye[1].floor() as i32,
                eye[2].floor() as i32,
            ));
            if !horizon_client::sdk_visuals::item_visible(i) {
                self.submit_sdk_held_item_layers(
                    hand, drawn, &owner, context, seed, cit_hand, m, item_light, &mut out,
                );
                self.sdk_hand_layers(hand, i, to_arm, packed, &mut out);
                continue;
            }
            runs.push((out.len() as u32, item_id));
            let item_start = out.len();
            self.submit_item_world(&state, m, item_light, &mut out);
            if let Some(tint) = self.sdk_item_tint(hand) {
                let tint = horizon_client::sdk_visuals::tint_color(tint);
                for vertex in &mut out[item_start..] {
                    vertex.color = tint_hand_layer(vertex.color, tint);
                }
            }
            self.submit_sdk_held_item_layers(
                hand, drawn, &owner, context, seed, cit_hand, m, item_light, &mut out,
            );
            self.sdk_hand_layers(hand, i, to_arm, packed, &mut out);
        }
        // The hand has its own submit storage, which never uses improved
        // transparency (`LevelRenderer` alone calls `setUseImprovedTransparency`):
        // a held player head stays classic.
        for vertex in &mut out {
            vertex.layer &= !horizon_client::gfx::OIT_ENTITY;
        }
        (out, runs)
    }
    /// WeatherEffectRenderer: rain and snow columns within the weather radius.
    pub(super) fn weather_geometry(
        &mut self,
        camera: glam::DVec3,
        alpha: f64,
    ) -> Vec<horizon_client::weather::Vertex> {
        use horizon_client::weather;
        let (intensity, _) = self.view_weather(alpha as f32);
        if intensity <= 0.0 {
            return Vec::new();
        }
        let atlas = &self.gui.atlas;
        let (Some(rain_tex), Some(snow_tex)) = (
            atlas.sprites.get("environment/rain").copied(),
            atlas.sprites.get("environment/snow").copied(),
        ) else {
            return Vec::new();
        };
        let (cx, cy, cz) = (
            camera.x.floor() as i32,
            camera.y.floor() as i32,
            camera.z.floor() as i32,
        );
        // The 32x32 direction table supports at most a 15-block radius.
        let radius = self.settings.weather_radius.clamp(0, 15);
        let eye = camera.to_array();
        let mut rain = Vec::new();
        let mut snow_vertices = Vec::new();
        // Saturation keeps extreme camera coordinates from overflowing the loop.
        for z in cz.saturating_sub(radius)..=cz.saturating_add(radius) {
            for x in cx.saturating_sub(radius)..=cx.saturating_add(radius) {
                let top = self.rain_height(x, z);
                let y0 = cy.saturating_sub(radius).max(top);
                let y1 = cy.saturating_add(radius).max(top);
                if y1 == y0 {
                    continue;
                }
                let Some(snow) = self.precipitation(x, cy, z) else {
                    continue;
                };
                let parameters = self.weather_parameters.get(x, z);
                let light = self.world.light(x, top.max(cy), z);
                let coords = i32::from(light & 15) << 4 | i32::from(light >> 4) << 20;
                // Only light brightening is needed here; UV phases stay zero.
                let lc = if snow {
                    let (block, sky) = (coords >> 4 & 15, coords >> 20 & 15);
                    ((block * 3 + 15) / 4) << 4 | ((sky * 3 + 15) / 4) << 20
                } else {
                    coords
                };
                let column = weather::Column {
                    x,
                    z,
                    bottom_y: y0,
                    top_y: y1,
                    u_offset: 0.0,
                    v_offset: 0.0,
                    light_coords: lc,
                };
                let r = if snow { snow_tex } else { rain_tex };
                let vertices = weather::vertices(
                    &column,
                    parameters,
                    snow,
                    eye,
                    radius,
                    intensity,
                    [r.u0, r.v0, r.u1 - r.u0, r.v1 - r.v0],
                );
                if snow {
                    snow_vertices.extend(vertices);
                } else {
                    rain.extend(vertices);
                }
            }
        }
        // Vanilla draws every rain column before the snow ones.
        rain.extend(snow_vertices);
        rain
    }
}

// `destroy_stage_0` .. `destroy_stage_9`: the sprite name by stage, so the
// lookup does not format a string per crack.
const DESTROY_STAGES: [&str; 10] = [
    "block/destroy_stage_0",
    "block/destroy_stage_1",
    "block/destroy_stage_2",
    "block/destroy_stage_3",
    "block/destroy_stage_4",
    "block/destroy_stage_5",
    "block/destroy_stage_6",
    "block/destroy_stage_7",
    "block/destroy_stage_8",
    "block/destroy_stage_9",
];
// `ModelBakery.DESTROY_STAGES_OIT`: with improved transparency the cracks are
// ordinary translucent quads (`OIT_CRUMBLING`) and use their own sprites.
const DESTROY_STAGES_OIT: [&str; 10] = [
    "block/destroy_oit_stage_0",
    "block/destroy_oit_stage_1",
    "block/destroy_oit_stage_2",
    "block/destroy_oit_stage_3",
    "block/destroy_oit_stage_4",
    "block/destroy_oit_stage_5",
    "block/destroy_oit_stage_6",
    "block/destroy_oit_stage_7",
    "block/destroy_oit_stage_8",
    "block/destroy_oit_stage_9",
];

/// The crack sprites drawn: with improved transparency vanilla's own OIT set,
/// when the pack has it (a 1.21.11 profile has only the plain set).
fn crack_stage_names(
    sprites: &std::collections::HashMap<String, horizon_client::hud::Rect>,
    improved_transparency: bool,
) -> &'static [&'static str; 10] {
    if improved_transparency && sprites.contains_key(DESTROY_STAGES_OIT[0]) {
        &DESTROY_STAGES_OIT
    } else {
        &DESTROY_STAGES
    }
}

/// The crack's sprite size (and stage 0's origin) the crumbling shaders read: of the set drawn,
/// as a resource pack may replace one set and not the other (a 32x pack's `destroy_stage_*`
/// beside vanilla's 16x `destroy_oit_stage_*`, #11164).
pub(super) fn crumbling_sprite(
    sprites: &std::collections::HashMap<String, horizon_client::hud::Rect>,
    improved_transparency: bool,
) -> [f32; 4] {
    sprites
        .get(crack_stage_names(sprites, improved_transparency)[0])
        .map_or([0.0; 4], |r| [r.u0, r.v0, r.u1 - r.u0, r.v1 - r.v0])
}

/// A first-person pose in hand view space, composed after the hand's own pose.
fn pose_view(base: glam::Mat4, pose: [f32; 7]) -> glam::Mat4 {
    if pose == [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0] {
        base
    } else {
        base * native_hooks::hand_pose_matrix(pose)
    }
}

/// The held item's glint after a mod's one-frame choice: `None` keeps the item's
/// own, adding a glint keeps a special one and uses the standard sprite otherwise.
fn held_item_foil(
    foil: horizon_assets::item_model::FoilType,
    glint: Option<bool>,
) -> horizon_assets::item_model::FoilType {
    use horizon_assets::item_model::FoilType;
    match glint {
        None => foil,
        Some(false) => FoilType::None,
        Some(true) if foil == FoilType::None => FoilType::Standard,
        Some(true) => foil,
    }
}

#[cfg(test)]
mod held_item_foil_tests {
    use super::held_item_foil;
    use horizon_assets::item_model::FoilType;

    #[test]
    fn a_mod_choice_only_changes_the_held_item_glint() {
        assert_eq!(held_item_foil(FoilType::None, None), FoilType::None);
        assert_eq!(held_item_foil(FoilType::Special, None), FoilType::Special);
        assert_eq!(
            held_item_foil(FoilType::Standard, Some(false)),
            FoilType::None
        );
        assert_eq!(
            held_item_foil(FoilType::Special, Some(false)),
            FoilType::None
        );
        assert_eq!(
            held_item_foil(FoilType::None, Some(true)),
            FoilType::Standard
        );
        assert_eq!(
            held_item_foil(FoilType::Special, Some(true)),
            FoilType::Special
        );
    }
}

#[cfg(test)]
mod hand_layer_tests {
    use super::{hand_layer_part, tint_hand_layer};
    use horizon_client::sdk_visuals::{HandLayerPart, HandLayerSpec};
    use std::borrow::Cow;

    fn part(name: &str) -> horizon_client::mobs::Part {
        horizon_client::mobs::Part {
            name: name.to_owned(),
            pose: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            polygons: Vec::new(),
            children: Vec::new(),
        }
    }

    fn spec(part: HandLayerPart, left: bool) -> HandLayerSpec {
        HandLayerSpec {
            left,
            part,
            texture: Cow::Borrowed("entity/sleeve"),
            color: 0xFFFF_FFFF,
            full_bright: false,
        }
    }

    #[test]
    fn a_hand_layer_tint_multiplies_each_channel() {
        assert_eq!(tint_hand_layer(0xFFFF_FFFF, 0x80FF_8040), 0x80FF_8040);
        assert_eq!(tint_hand_layer(0x80FF_FF00, 0x40FF_0080), 0x20FF_0000);
        assert_eq!(tint_hand_layer(0x1234_5678, 0xFFFF_FFFF), 0x1234_5678);
    }

    #[test]
    fn a_sleeve_layer_uses_the_named_player_part() {
        let mut model = part("root");
        model.children.push(part("right_sleeve"));
        let arm = part("right_arm");

        let sleeve = hand_layer_part(
            Some(&model),
            Some(&arm),
            &spec(HandLayerPart::Sleeve, false),
        );
        assert_eq!(sleeve.unwrap().name, "right_sleeve");
        let arm = hand_layer_part(Some(&model), Some(&arm), &spec(HandLayerPart::Arm, false));
        assert_eq!(arm.unwrap().name, "right_arm");
        let missing = hand_layer_part(Some(&model), None, &spec(HandLayerPart::Sleeve, true));
        assert!(missing.is_none());
    }
}

#[cfg(test)]
mod pose_view_tests {
    use super::*;

    #[test]
    fn an_arm_pose_composes_after_the_hand_pose() {
        let base = glam::Mat4::from_translation(glam::Vec3::new(1.0, 0.0, 0.0));
        let identity = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        let hand = pose_view(base, identity);
        let arm = pose_view(hand, [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
        assert_eq!(
            hand.transform_point3(glam::Vec3::ZERO),
            glam::Vec3::new(1.0, 0.0, 0.0)
        );
        assert_eq!(
            arm.transform_point3(glam::Vec3::ZERO),
            glam::Vec3::new(2.0, 0.0, 0.0)
        );
    }
}

#[cfg(test)]
mod crumbling_sprite_tests {
    use super::*;

    #[test]
    fn the_crack_takes_the_size_of_the_set_it_draws() {
        let rect = |u0: f32, size: f32| horizon_client::hud::Rect {
            u0,
            v0: 0.0,
            u1: u0 + size,
            v1: size,
            w: 16,
            h: 16,
        };
        // A pack's 32x destroy stages beside vanilla's 16x OIT stages, in a 1024-wide atlas.
        let sprites = std::collections::HashMap::from([
            ("block/destroy_stage_0".to_owned(), rect(0.0, 32.0 / 1024.0)),
            (
                "block/destroy_oit_stage_0".to_owned(),
                rect(0.5, 16.0 / 1024.0),
            ),
        ]);
        assert_eq!(
            crumbling_sprite(&sprites, false),
            [0.0, 0.0, 32.0 / 1024.0, 32.0 / 1024.0]
        );
        assert_eq!(
            crumbling_sprite(&sprites, true),
            [0.5, 0.0, 16.0 / 1024.0, 16.0 / 1024.0]
        );
    }

    #[test]
    fn a_pack_without_the_oit_set_cracks_with_the_plain_one() {
        // A 1.21.11 profile has only `destroy_stage_*`, so improved
        // transparency asks for the plain set instead of the missing texture.
        let sprites = std::collections::HashMap::from([(
            "block/destroy_stage_0".to_owned(),
            horizon_client::hud::Rect {
                u0: 0.0,
                v0: 0.0,
                u1: 16.0 / 1024.0,
                v1: 16.0 / 1024.0,
                w: 16,
                h: 16,
            },
        )]);
        assert_eq!(crack_stage_names(&sprites, true), &DESTROY_STAGES);
        assert_eq!(
            crumbling_sprite(&sprites, true),
            [0.0, 0.0, 16.0 / 1024.0, 16.0 / 1024.0]
        );
    }
}
