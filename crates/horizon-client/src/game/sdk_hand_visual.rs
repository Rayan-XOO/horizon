use super::{EngineUseAnimation, Game, ids, with_mod};
use horizon_client::items::ItemStack;
use std::sync::Arc;

/// The choice of the last loaded, running mod. `ids` is in load order, so the
/// last mod with a choice wins; a stopped mod or one that made no choice is
/// skipped. One-frame render overrides use this so their priority matches the
/// order mods are started in.
pub(super) fn last_running_mod<T>(
    ids: Vec<String>,
    mut read: impl FnMut(&str) -> Option<T>,
) -> Option<T> {
    ids.into_iter().rev().find_map(|id| read(&id))
}

pub(super) fn hand_index(hand: horizon_mod_sdk::render::Hand) -> usize {
    match hand {
        horizon_mod_sdk::render::Hand::Main => 0,
        horizon_mod_sdk::render::Hand::Off => 1,
    }
}

pub(super) fn engine_use_animation(
    animation: horizon_mod_sdk::render::UseAnimation,
) -> EngineUseAnimation {
    match animation {
        horizon_mod_sdk::render::UseAnimation::None => EngineUseAnimation::None,
        horizon_mod_sdk::render::UseAnimation::Eat => EngineUseAnimation::Eat,
        horizon_mod_sdk::render::UseAnimation::Drink => EngineUseAnimation::Drink,
        horizon_mod_sdk::render::UseAnimation::Block => EngineUseAnimation::Block,
        horizon_mod_sdk::render::UseAnimation::Bow => EngineUseAnimation::Bow,
        horizon_mod_sdk::render::UseAnimation::Trident => EngineUseAnimation::Trident,
        horizon_mod_sdk::render::UseAnimation::Crossbow => EngineUseAnimation::Crossbow,
        horizon_mod_sdk::render::UseAnimation::Spyglass => EngineUseAnimation::Spyglass,
        horizon_mod_sdk::render::UseAnimation::TootHorn => EngineUseAnimation::TootHorn,
        horizon_mod_sdk::render::UseAnimation::Brush => EngineUseAnimation::Brush,
        horizon_mod_sdk::render::UseAnimation::Bundle => EngineUseAnimation::Bundle,
        horizon_mod_sdk::render::UseAnimation::Spear => EngineUseAnimation::Spear,
    }
}

/// The stack to resolve for a first-person view-model override. Only the item id
/// changes: count, damage, components and the stack in the inventory stay put.
pub(in crate::game) fn with_item(stack: &ItemStack, item: Arc<str>) -> ItemStack {
    let mut view = stack.clone();
    view.item = item;
    view
}

impl Game<'_> {
    pub(in crate::game) fn sdk_item_glint(
        &self,
        hand: horizon_client::first_person::Hand,
    ) -> Option<bool> {
        if !self.native_window() {
            return None;
        }
        let i = match hand {
            horizon_client::first_person::Hand::Main => 0,
            horizon_client::first_person::Hand::Off => 1,
        };
        last_running_mod(ids(), |id| {
            with_mod(id, |m| {
                if m.started == Some(true) {
                    m.item_glint[i]
                } else {
                    None
                }
            })
            .flatten()
        })
    }

    pub(in crate::game) fn sdk_use_animation(
        &self,
        hand: horizon_client::first_person::Hand,
        animation: &mut EngineUseAnimation,
    ) {
        if !self.native_window() {
            return;
        }
        let i = match hand {
            horizon_client::first_person::Hand::Main => 0,
            horizon_client::first_person::Hand::Off => 1,
        };
        if let Some(asked) = last_running_mod(ids(), |id| {
            with_mod(id, |m| {
                if m.started == Some(true) {
                    m.use_animation[i]
                } else {
                    None
                }
            })
            .flatten()
        }) {
            *animation = asked;
        }
    }

    pub(in crate::game) fn sdk_swing_progress(
        &self,
        hand: horizon_client::first_person::Hand,
        progress: &mut f32,
    ) {
        if !self.native_window() {
            return;
        }
        let i = match hand {
            horizon_client::first_person::Hand::Main => 0,
            horizon_client::first_person::Hand::Off => 1,
        };
        if let Some(asked) = last_running_mod(ids(), |id| {
            with_mod(id, |m| {
                if m.started == Some(true) {
                    m.swing_progress[i]
                } else {
                    None
                }
            })
            .flatten()
        }) {
            *progress = asked;
        }
    }

    pub(in crate::game) fn sdk_equip_progress(
        &self,
        hand: horizon_client::first_person::Hand,
        progress: &mut f32,
    ) {
        if !self.native_window() {
            return;
        }
        let i = match hand {
            horizon_client::first_person::Hand::Main => 0,
            horizon_client::first_person::Hand::Off => 1,
        };
        if let Some(asked) = last_running_mod(ids(), |id| {
            with_mod(id, |m| {
                if m.started == Some(true) {
                    m.equip_progress[i]
                } else {
                    None
                }
            })
            .flatten()
        }) {
            *progress = asked;
        }
    }

    /// The held stack drawn with a mod's first-person model override, if any.
    /// The last running mod that chose a model wins; `None` keeps the real stack.
    pub(in crate::game) fn sdk_held_item_view(
        &self,
        hand: horizon_client::first_person::Hand,
        stack: &ItemStack,
    ) -> Option<ItemStack> {
        if !self.native_window() {
            return None;
        }
        let i = match hand {
            horizon_client::first_person::Hand::Main => 0,
            horizon_client::first_person::Hand::Off => 1,
        };
        last_running_mod(ids(), |id| {
            with_mod(id, |m| {
                if m.started == Some(true) {
                    m.held_item_model[i].clone()
                } else {
                    None
                }
            })
            .flatten()
        })
        .map(|id| with_item(stack, id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_ids(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("mod{i}:test")).collect()
    }

    #[test]
    fn the_last_running_mods_swing_progress_wins() {
        assert_eq!(last_running_mod(test_ids(2), |_| None::<f32>), None);
        assert_eq!(
            last_running_mod(test_ids(2), |id| { (id == "mod0:test").then_some(0.25) }),
            Some(0.25)
        );
        assert_eq!(
            last_running_mod(test_ids(2), |id| {
                Some(if id == "mod0:test" { 0.25 } else { 0.75 })
            }),
            Some(0.75)
        );
    }

    #[test]
    fn the_last_running_mods_equip_progress_wins() {
        assert_eq!(last_running_mod(test_ids(2), |_| None::<f32>), None);
        assert_eq!(
            last_running_mod(test_ids(2), |id| { (id == "mod0:test").then_some(0.2) }),
            Some(0.2)
        );
        assert_eq!(
            last_running_mod(test_ids(2), |id| {
                Some(if id == "mod0:test" { 0.2 } else { 0.9 })
            }),
            Some(0.9)
        );
    }

    #[test]
    fn a_stopped_mod_cannot_change_the_equip_height() {
        assert_eq!(
            last_running_mod(test_ids(3), |id| match id {
                "mod0:test" => Some(0.2),
                "mod1:test" => None,
                _ => None,
            }),
            Some(0.2)
        );
    }

    #[test]
    fn the_last_running_mods_item_model_wins() {
        assert_eq!(last_running_mod(test_ids(2), |_| None::<Arc<str>>), None);
        assert_eq!(
            last_running_mod(test_ids(2), |id| {
                (id == "mod0:test").then(|| Arc::<str>::from("one:first"))
            }),
            Some(Arc::<str>::from("one:first"))
        );
        assert_eq!(
            last_running_mod(test_ids(2), |id| {
                Some(if id == "mod0:test" {
                    Arc::<str>::from("one:first")
                } else {
                    Arc::<str>::from("two:last")
                })
            }),
            Some(Arc::<str>::from("two:last"))
        );
    }

    #[test]
    fn a_view_model_keeps_the_held_stacks_components() {
        let stack = ItemStack {
            item: Arc::from("minecraft:sword"),
            count: 3,
            damage: 17,
            extra: None,
        };
        let view = with_item(&stack, Arc::from("mymod:view"));
        assert_eq!(&*view.item, "mymod:view");
        assert_eq!(view.count, 3);
        assert_eq!(view.damage, 17);
        assert_eq!(view.extra, None);
        assert_eq!(&*stack.item, "minecraft:sword");
    }

    #[test]
    fn a_stopped_mod_cannot_override_the_view_model() {
        let stack = ItemStack {
            item: Arc::from("minecraft:sword"),
            count: 2,
            damage: 5,
            extra: None,
        };
        assert!(
            last_running_mod(test_ids(2), |_| None::<Arc<str>>)
                .map(|id| with_item(&stack, id))
                .is_none()
        );

        let view = last_running_mod(test_ids(2), |id| match id {
            "mod0:test" => Some(Arc::from("one:model")),
            _ => None,
        })
        .map(|id| with_item(&stack, id))
        .unwrap();
        assert_eq!(&*view.item, "one:model");
        assert_eq!(view.count, 2);
        assert_eq!(view.damage, 5);
        assert_eq!(&*stack.item, "minecraft:sword");
    }
}
