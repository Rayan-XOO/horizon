//! PURPOSE: `general_entity_tick` for a mob whose type a mod declared from a
//! vanilla template (`data/<mod>/horizon/entity_type/<path>.json` naming
//! `"template": "minecraft:wandering_trader"`): the mod's own tick, after the
//! template's, for each such mob that ticked (#20596).
//! WHY: a Java mod's entity extends the vanilla class and overrides
//! `Entity.tick`, so `ServerLevel.tickNonPassenger`'s one `entity.tick()`
//! call runs the template's tick (`super.tick()`) and then the mod's rules.
//! The template mob already ticks in the creature pass; this adds the mod's
//! half to that pass, at that mob's place in it, with a `ServerHost`. The
//! general rows' own walk (`entities/general/tick.rs`) never sees a mob.
//! REFS: `entities/general/tick.rs` (the same dispatch and containment);
//! `borrowed_tick.rs` (the per-mob yield the call runs at); `mobs.rs`
//! (`MobTypes::load_with_models`: every mob type outside `minecraft:` is a
//! content row's template copy).
//! LOGS: the general dispatch's rollback errors. READS-BY:
//! `tick_borrowed_creatures`. ENDS-WHEN: vanilla families tick from one
//! join-order walk (#6509) that a template mob joins as any other row.

use super::Game;
use horizon_client::mobs::MobType;
use std::sync::Arc;

/// Which mob types hear `general_entity_tick` in one creature pass: nothing
/// at all when no part anywhere subscribes to it, otherwise each type
/// resolved once per pass, at its first mob that ticks. A vanilla type never
/// hears it: its own family path is #6509's.
pub(super) struct TemplateTicks {
    /// Whether any part subscribes to the hook.
    any: bool,
    /// The types resolved so far this pass, and whether each hears the tick.
    kinds: Vec<(Arc<MobType>, bool)>,
}

impl TemplateTicks {
    /// The pass's resolver: free when no part subscribes to the hook.
    pub(super) fn resolve() -> Self {
        Self {
            any: mod_api::__private::has_part_hook(mod_api::HookId::GeneralEntityTick),
            kinds: Vec::new(),
        }
    }

    /// Whether a mob of `kind` hears `general_entity_tick` after its tick: a
    /// type copied from a vanilla template with a part subscribed to it.
    pub(super) fn hears(&mut self, kind: &Arc<MobType>) -> bool {
        if !self.any || !copies_a_template(kind) {
            return false;
        }
        if let Some((_, hears)) = self.kinds.iter().find(|(k, _)| Arc::ptr_eq(k, kind)) {
            return *hears;
        }
        let hears = mod_api::__private::entity_part_hooked(
            mod_api::HookId::GeneralEntityTick,
            "general_entity_tick",
            &kind.id,
        );
        self.kinds.push((Arc::clone(kind), hears));
        hears
    }
}

/// Whether a mob type is a mod's copy of a vanilla template: the mob types
/// are vanilla's own, under `minecraft:`, and the content rows that name a
/// living `template`, under the mod's namespace, which never is `minecraft`.
fn copies_a_template(kind: &MobType) -> bool {
    !kind.id.starts_with("minecraft:")
}

impl Game<'_> {
    /// The mod's tick of template mob `id` of type `kind`, with the mob list
    /// back in the game: told only while the mob is still in the level, in
    /// the general rows' transaction and catch, so a panicking or trapping
    /// part's writes roll back and the pass goes on.
    pub(super) fn tick_template_mob(&mut self, id: u32, kind: &str) {
        let Some(epoch) = self.native_lifecycle.epoch() else {
            return;
        };
        if !self.mobs.iter().any(|m| m.id == id && !m.removed) {
            return;
        }
        self.dispatch_general_tick(kind, epoch, id);
    }
}

#[cfg(test)]
#[path = "template_tick_tests.rs"]
mod template_tick_tests;
