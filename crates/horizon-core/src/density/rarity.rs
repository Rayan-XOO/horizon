use super::*;

/// 1.21.11's `WeirdScaledSampler.RarityValueMapper` (tunnels and caves).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RarityMapper {
    Tunnels,
    Caves,
}
impl RarityMapper {
    pub fn scale(self, value: f32) -> f64 {
        match self {
            Self::Tunnels => {
                if value < -0.5 {
                    0.75
                } else if value < 0.0 {
                    1.0
                } else if value < 0.5 {
                    1.5
                } else {
                    2.0
                }
            }
            Self::Caves => {
                if value < -0.75 {
                    0.5
                } else if value < -0.5 {
                    0.75
                } else if value < 0.5 {
                    1.0
                } else if value < 0.75 {
                    2.0
                } else {
                    3.0
                }
            }
        }
    }
    pub fn max_scale(self) -> f32 {
        match self {
            Self::Tunnels => 2.0,
            Self::Caves => 3.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct RarityNoiseSampler {
    pub input: Arc<dyn DensitySampler>,
    pub noise: Arc<dyn Noise>,
    pub mapper: RarityMapper,
}
impl DensitySampler for RarityNoiseSampler {
    fn pointwise_inputs(&self) -> Option<Vec<&Arc<dyn DensitySampler>>> {
        Some(vec![&self.input])
    }
    fn sample_value(
        &self,
        context: &mut SamplerContext,
        pos: [i32; 3],
    ) -> Result<f32, SampleError> {
        let scale = self.mapper.scale(self.input.sample_value(context, pos)?);
        let [x, y, z] = pos.map(|p| f64::from(p) / scale);
        Ok((scale * f64::from(self.noise.get3(x, y, z)).abs()) as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::noise::NanRange;

    #[derive(Debug)]
    struct CoordinateNoise;
    impl Noise for CoordinateNoise {
        fn range(&self) -> Result<[f32; 2], NanRange> {
            Ok([-100.0, 100.0])
        }
        fn get2(&self, x: f64, z: f64) -> f32 {
            self.get3(x, 0.0, z)
        }
        fn get3(&self, x: f64, y: f64, z: f64) -> f32 {
            (x * x - y + z) as f32
        }
    }

    #[test]
    fn vanilla_rarity_boundaries_scale_coordinates_and_absolute_noise() {
        // Independent results of the 1.21.11 bytecode at the exact boundaries.
        let values = [-1.0, -0.75, -0.5, 0.0, 0.5, 0.75, 1.0];
        for (mapper, expected) in [
            (RarityMapper::Tunnels, [0.75, 0.75, 1.0, 1.5, 2.0, 2.0, 2.0]),
            (RarityMapper::Caves, [0.5, 0.75, 1.0, 1.0, 2.0, 3.0, 3.0]),
        ] {
            for (input, scale) in values.into_iter().zip(expected) {
                assert_eq!(mapper.scale(input), scale);
            }
        }
        let sampler = RarityNoiseSampler {
            input: Arc::new(ConstantSampler(0.75)),
            noise: Arc::new(CoordinateNoise),
            mapper: RarityMapper::Caves,
        };
        // scale=3: noise(2,10,1)=-5, output=15. Multiplying coordinates gives a different result.
        assert_eq!(
            sampler.sample_value(&mut SamplerContext::default(), [6, 30, 3]),
            Ok(15.0)
        );
    }
}
