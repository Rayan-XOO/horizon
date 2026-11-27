use super::{EngineUseAnimation, Game, ids, with_mod};
use horizon_client::items::ItemStack;
use horizon_client::sdk_visuals::last_glint;
use std::sync::Arc;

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

pub(super) fn last_use_animation(
    asks: impl IntoIterator<Item = Option<EngineUseAnimation>>,
) -> Option<EngineUseAnimation> {
    asks.into_iter().flatten().last()
}

pub(super) fn last_override(asks: impl IntoIterator<Item = Option<Arc<str>>>) -> Option<Arc<str>> {
    asks.into_iter().flatten().last()
}

pub(super) fn last_swing_progress(asks: impl IntoIterator<Item = Option<f32>>) -> Option<f32> {
    asks.into_iter().flatten().last()
}

fn progress_override(asks: impl IntoIterator<Item = (bool, Option<f32>)>) -> Option<f32> {
    last_swing_progress(
        asks.into_iter()
            .flat_map(|(running, value)| running.then_some(value)),
    )
}

fn held_item_view(
    stack: &ItemStack,
    asks: impl IntoIterator<Item = (bool, Option<Arc<str>>)>,
) -> Option<ItemStack> {
    let id = last_override(
        asks.into_iter()
            .flat_map(|(running, id)| running.then_some(id)),
    )?;
    Some(with_item(stack, id))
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
        last_glint(ids().into_iter().rev().map(|id| {
            with_mod(&id, |m| {
                (m.started == Some(true)).then_some(m.item_glint[i])
            })
            .flatten()
            .flatten()
        }))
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
        if let Some(asked) = last_use_animation(ids().into_iter().rev().map(|id| {
            with_mod(&id, |m| {
                (m.started == Some(true)).then_some(m.use_animation[i])
            })
            .flatten()
            .flatten()
        })) {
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
        if let Some(asked) = last_swing_progress(ids().into_iter().rev().map(|id| {
            with_mod(&id, |m| {
                (m.started == Some(true)).then_some(m.swing_progress[i])
            })
            .flatten()
            .flatten()
        })) {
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
        if let Some(asked) = progress_override(ids().into_iter().rev().map(|id| {
            with_mod(&id, |m| (m.started == Some(true), m.equip_progress[i]))
                .unwrap_or((false, None))
        })) {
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
        held_item_view(
            stack,
            ids().into_iter().rev().map(|id| {
                with_mod(&id, |m| {
                    (m.started == Some(true), m.held_item_model[i].clone())
                })
                .unwrap_or((false, None))
            }),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_running_mods_swing_progress_wins() {
        assert_eq!(last_swing_progress([None, None]), None);
        assert_eq!(last_swing_progress([Some(0.25), None]), Some(0.25));
        assert_eq!(last_swing_progress([Some(0.25), Some(0.75)]), Some(0.75));
    }

    #[test]
    fn the_last_running_mods_equip_progress_wins() {
        assert_eq!(progress_override([(true, None), (true, None)]), None);
        assert_eq!(
            progress_override([(true, Some(0.2)), (true, None)]),
            Some(0.2)
        );
        assert_eq!(
            progress_override([(true, Some(0.2)), (true, Some(0.9))]),
            Some(0.9)
        );
    }

    #[test]
    fn a_stopped_mod_cannot_change_the_equip_height() {
        assert_eq!(
            progress_override([(true, Some(0.2)), (false, Some(0.9)), (true, None)]),
            Some(0.2)
        );
        assert_eq!(progress_override([(false, Some(0.9)), (true, None)]), None);
    }

    #[test]
    fn the_last_running_mods_item_model_wins() {
        assert_eq!(last_override([None, None]), None);
        assert_eq!(
            last_override([Some(Arc::from("one:first")), None]),
            Some(Arc::from("one:first"))
        );
        assert_eq!(
            last_override([Some(Arc::from("one:first")), Some(Arc::from("two:last"))]),
            Some(Arc::from("two:last"))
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
            held_item_view(
                &stack,
                [(false, Some(Arc::from("old:model"))), (true, None)]
            )
            .is_none()
        );

        let view = held_item_view(
            &stack,
            [
                (true, Some(Arc::from("one:model"))),
                (false, Some(Arc::from("two:stopped"))),
            ],
        )
        .unwrap();
        assert_eq!(&*view.item, "one:model");
        assert_eq!(view.count, 2);
        assert_eq!(view.damage, 5);
        assert_eq!(&*stack.item, "minecraft:sword");
    }
}
