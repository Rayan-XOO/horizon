//! Namespaced particle ids that prebuilt SDK mods hid this frame. A mod asks from `Mod::frame`
//! with `render::particle_visible`; the engine checks the id when a particle is made, after the
//! provider has drawn, so vanilla's random order stays the same. Particles already in the air
//! are not removed.
use crate::particles::ParticleOptions;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// Hidden ids by mod. One mod's show cannot undo another mod's hide.
static HIDDEN: Mutex<BTreeMap<String, BTreeSet<String>>> = Mutex::new(BTreeMap::new());
/// Set while at least one id is hidden, so a particle spawn with no mods does no work.
static ANY: AtomicBool = AtomicBool::new(false);
/// Ids one mod may hide in a frame.
pub const PARTICLES_PER_MOD: usize = 32;

fn refresh(hidden: &BTreeMap<String, BTreeSet<String>>) {
    ANY.store(
        hidden.values().any(|names| !names.is_empty()),
        Ordering::Relaxed,
    );
}

/// The game thread: mod `id` hides or shows `name` from the next particle spawn on.
pub fn set(id: &str, name: &str, visible: bool) {
    let Ok(mut hidden) = HIDDEN.lock() else {
        return;
    };
    let names = hidden.entry(id.to_owned()).or_default();
    if visible {
        names.remove(name);
    } else if names.len() < PARTICLES_PER_MOD {
        names.insert(name.to_owned());
    }
    refresh(&hidden);
}

/// The game thread: drop what mod `id` hid on the previous frame.
pub fn clear(id: &str) {
    if let Ok(mut hidden) = HIDDEN.lock() {
        hidden.remove(id);
        refresh(&hidden);
    }
}

/// Whether a started mod hid this particle's namespaced id this frame.
pub fn hidden_options(options: &ParticleOptions) -> bool {
    if !ANY.load(Ordering::Relaxed) {
        return false;
    }
    let name = match &options.mod_particle {
        Some(name) => name.clone(),
        None => format!("minecraft:{}", options.ty.name()),
    };
    HIDDEN
        .lock()
        .is_ok_and(|hidden| hidden.values().any(|names| names.contains(&name)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hidden_name(name: &str) -> bool {
        hidden_options(&ParticleOptions::named(name))
    }

    #[test]
    fn a_hide_from_one_mod_is_not_undone_by_anothers_show() {
        clear("hide:first");
        clear("hide:second");
        set("hide:first", "minecraft:rain", false);
        set("hide:second", "minecraft:rain", true);
        assert!(hidden_name("minecraft:rain"));
        assert!(!hidden_name("minecraft:snow"));

        clear("hide:first");
        assert!(!hidden_name("minecraft:rain"));
    }

    #[test]
    fn a_vanilla_particle_is_named_with_the_minecraft_namespace() {
        clear("hide:vanilla");
        set("hide:vanilla", "minecraft:rain", false);
        assert!(hidden_options(&ParticleOptions::simple(
            crate::particles::ParticleType::Rain
        )));
        clear("hide:vanilla");
    }

    #[test]
    fn a_mod_can_show_an_id_it_hid_earlier_in_the_frame() {
        clear("hide:show");
        set("hide:show", "minecraft:smoke", false);
        assert!(hidden_name("minecraft:smoke"));
        set("hide:show", "minecraft:smoke", true);
        assert!(!hidden_name("minecraft:smoke"));
    }

    #[test]
    fn a_mod_stops_at_thirty_two_hidden_ids_but_can_change_them() {
        clear("hide:cap");
        for i in 0..PARTICLES_PER_MOD {
            set("hide:cap", &format!("mymod:p{i}"), false);
        }
        set("hide:cap", "mymod:extra", false);
        assert!(!hidden_name("mymod:extra"));
        set("hide:cap", "mymod:p7", true);
        assert!(!hidden_name("mymod:p7"));
        set("hide:cap", "mymod:p7", false);
        assert!(hidden_name("mymod:p7"));
        clear("hide:cap");
    }
}
