//! Shader pack values asked for by SDK mods. The native `frame.mods` values
//! stay in place for slots no running mod sets this frame.

use super::{Game, ids, with_mod};
use horizon_mod_sdk::__host;

/// Take one mod's frame values before the game's own output match.
pub(super) fn apply(id: &str, out: &__host::Output) -> bool {
    if let __host::Output::ShaderPackParams(params) = out {
        with_mod(id, |m| m.shader_params = Some(*params));
        return true;
    }
    false
}

fn merge_params(mut params: [[f32; 4]; 8], asked: [[f32; 4]; 8]) -> [[f32; 4]; 8] {
    for (to, from) in params.iter_mut().zip(asked.iter()) {
        if from.iter().all(|v| v.is_finite()) {
            *to = *from;
        }
    }
    params
}

/// Apply running mods in load order so the last one with a slot wins. A slot
/// that is not finite in a mod's answer keeps the value set before it.
fn merge_loaded_params(
    ids: Vec<String>,
    mut params: [[f32; 4]; 8],
    mut read: impl FnMut(&str) -> Option<[[f32; 4]; 8]>,
) -> [[f32; 4]; 8] {
    for id in ids {
        if let Some(asked) = read(&id) {
            params = merge_params(params, asked);
        }
    }
    params
}

impl Game<'_> {
    /// Native mod values first, then each running SDK mod in load order. A
    /// slot that is not finite in a mod's answer keeps the previous value.
    pub(in crate::game) fn sdk_shader_params_now(&self, partial: f32) -> [[f32; 4]; 8] {
        let params = self.native_shader_params_now(partial);
        if !self.native_window() {
            return params;
        }
        merge_loaded_params(ids(), params, |id| {
            with_mod(id, |m| {
                if m.started == Some(true) {
                    m.shader_params
                } else {
                    None
                }
            })
            .flatten()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mods_slots_replace_native_values_and_bad_slots_keep_them() {
        let mut native = [[1.0; 4]; 8];
        native[3] = [4.0, 5.0, 6.0, 7.0];
        let mut asked = [[2.0; 4]; 8];
        asked[3] = [f32::NAN, 2.0, 3.0, 4.0];
        let merged = merge_params(native, asked);
        assert_eq!(merged[0], [2.0; 4]);
        assert_eq!(merged[3], [4.0, 5.0, 6.0, 7.0]);
        assert_eq!(merged[7], [2.0; 4]);
    }

    #[test]
    fn the_last_loaded_running_mod_sets_the_shader_slots() {
        let ids = vec!["one:first".to_owned(), "two:last".to_owned()];
        let mut first = [[1.0; 4]; 8];
        first[0] = [2.0, 2.0, 2.0, 2.0];
        let mut last = [[3.0; 4]; 8];
        last[0] = [f32::NAN, 3.0, 3.0, 3.0];

        let merged = merge_loaded_params(ids.clone(), [[0.0; 4]; 8], |id| {
            Some(if id == "one:first" { first } else { last })
        });
        assert_eq!(merged[0], [2.0, 2.0, 2.0, 2.0]);
        assert_eq!(merged[1], [3.0; 4]);
        assert_eq!(merged[7], [3.0; 4]);

        let merged = merge_loaded_params(ids.clone(), [[0.0; 4]; 8], |id| {
            if id == "one:first" { Some(first) } else { None }
        });
        assert_eq!(merged[0], [2.0, 2.0, 2.0, 2.0]);
        assert_eq!(merged[1], [1.0; 4]);

        assert_eq!(
            merge_loaded_params(ids, [[7.0; 4]; 8], |_| None),
            [[7.0; 4]; 8]
        );
    }

    #[test]
    fn only_shader_pack_outputs_are_taken() {
        let out = __host::Output::ShaderPackParams([[0.5; 4]; 8]);
        assert!(apply("missing", &out));
        assert!(!apply(
            "missing",
            &__host::Output::Carry {
                delta: [0.0; 3],
                turn: 0.0,
            }
        ));
    }
}
