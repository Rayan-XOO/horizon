use crate::__host;

/// The eight `vec4<f32>` values a shader pack reads as `frame.mods` this frame.
/// Call from `Mod::frame` every frame; a frame without a call leaves the values
/// from native mods in place. Put `f32::NAN` in a slot to keep its previous
/// value; other non-finite numbers become zero. The last started mod that set
/// a slot wins, so a mod can change only part of the array.
pub fn shader_pack_params(params: [[f32; 4]; 8]) {
    let mut clean = [[0.0; 4]; 8];
    for (to, from) in clean.iter_mut().zip(params) {
        for (to, from) in to.iter_mut().zip(from) {
            *to = if from.is_nan() {
                f32::NAN
            } else if from.is_finite() {
                from
            } else {
                0.0
            };
        }
    }
    __host::with(|s| s.out.push(__host::Output::ShaderPackParams(clean)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nan_keeps_a_slot_and_infinity_becomes_zero() {
        __host::with(|s| s.out.clear());
        let mut params = [[1.0; 4]; 8];
        params[2][1] = f32::NAN;
        params[7][3] = f32::INFINITY;
        shader_pack_params(params);
        __host::with(|s| {
            assert_eq!(s.out.len(), 1);
            let __host::Output::ShaderPackParams(got) = &s.out[0] else {
                panic!("expected shader pack params");
            };
            assert_eq!(got[0], [1.0; 4]);
            assert!(got[2][1].is_nan());
            assert_eq!(got[7][3], 0.0);
            s.out.clear();
        });
    }
}
