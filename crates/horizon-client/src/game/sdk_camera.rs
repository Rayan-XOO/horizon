use super::{MODS, with_mod};
use crate::game::{Game, perspective::CameraType};
use horizon_mod_sdk::camera::{Change, Perspective, State};

#[derive(Default)]
pub(super) struct Overrides {
    angles: Option<(f32, f32)>,
    fov: Option<f32>,
    distance: Option<f32>,
    hurt_scale: Option<f32>,
}

fn last_override<'a, T>(
    mods: impl DoubleEndedIterator<Item = (bool, bool, &'a Overrides)>,
    read: impl Fn(&Overrides) -> Option<T>,
) -> Option<T> {
    mods.rev()
        .filter(|(started, enabled, _)| *started && *enabled)
        .find_map(|(_, _, o)| read(o))
}

impl Game<'_> {
    pub(in crate::game) fn mods_read_camera(&self) -> bool {
        !horizon_client::mod_api::mods().is_empty()
            || MODS.with_borrow(|mods| {
                mods.iter().any(|m| {
                    m.started == Some(true) && m.lib.version() >= 2 && self.native_on(&m.id)
                })
            })
    }

    pub(super) fn sdk_camera_state(&self) -> Option<State> {
        let p = self.player.as_ref()?;
        let frame = self.native_camera_frame.as_ref()?;
        let perspective = match self.camera_type {
            CameraType::FirstPerson => Perspective::FirstPerson,
            CameraType::ThirdPersonBack => Perspective::ThirdPersonBack,
            CameraType::ThirdPersonFront => Perspective::ThirdPersonFront,
        };
        Some(State {
            position: frame.position,
            yaw: frame.yaw,
            pitch: frame.pitch,
            fov: frame.fov_degrees,
            perspective,
            third_person_distance: (!self.camera_type.first_person()).then(|| {
                glam::DVec3::from_array(self.view.eye)
                    .distance(glam::DVec3::from_array(frame.position)) as f32
            }),
            hurt_ticks: p.health.hurt_animation_time.max(0) as u32,
            hurt_yaw: p.health.hurt_dir,
        })
    }

    pub(super) fn sdk_camera_change(&mut self, id: &str, change: Change) {
        if !change.valid()
            || !self.native_playing()
            || self.player.is_none()
            || self.studio.flying()
        {
            return;
        }
        match change {
            Change::Perspective(perspective) => self.set_camera_type(match perspective {
                Perspective::FirstPerson => CameraType::FirstPerson,
                Perspective::ThirdPersonBack => CameraType::ThirdPersonBack,
                Perspective::ThirdPersonFront => CameraType::ThirdPersonFront,
            }),
            Change::Look { yaw, pitch } => {
                let delta = (yaw.rem_euclid(360.0) - self.yaw.rem_euclid(360.0) + 180.0)
                    .rem_euclid(360.0)
                    - 180.0;
                self.turn_player(
                    f64::from(delta) / 0.15,
                    f64::from(pitch - self.pitch) / 0.15,
                );
            }
            change => {
                with_mod(id, |m| match change {
                    Change::Angles { yaw, pitch } => {
                        m.camera.angles = Some((yaw.rem_euclid(360.0), pitch))
                    }
                    Change::Fov(fov) => m.camera.fov = Some(fov),
                    Change::Distance(distance) => m.camera.distance = Some(distance),
                    Change::HurtScale(scale) => m.camera.hurt_scale = Some(scale),
                    _ => {}
                });
            }
        }
    }

    fn sdk_camera_override<T>(&self, read: impl Fn(&Overrides) -> Option<T>) -> Option<T> {
        if !self.native_playing() {
            return None;
        }
        MODS.with_borrow(|mods| {
            last_override(
                mods.iter()
                    .map(|m| (m.started == Some(true), self.native_on(&m.id), &m.camera)),
                read,
            )
        })
    }

    pub(in crate::game) fn sdk_camera_fov(&self) -> Option<f32> {
        self.sdk_camera_override(|o| o.fov)
    }

    pub(in crate::game) fn sdk_camera_distance(&self) -> Option<f32> {
        self.sdk_camera_override(|o| o.distance)
    }

    pub(in crate::game) fn sdk_hurt_camera_scale(&self) -> Option<f32> {
        self.sdk_camera_override(|o| o.hurt_scale)
    }

    pub(in crate::game) fn sdk_camera_view(
        &self,
        view: (glam::DVec3, f32, f32),
    ) -> (glam::DVec3, f32, f32) {
        self.sdk_camera_override(|o| o.angles)
            .map_or(view, |(yaw, pitch)| (view.0, yaw, pitch))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_enabled_camera_override_wins() {
        let first = Overrides {
            fov: Some(70.0),
            ..Overrides::default()
        };
        let second = Overrides {
            fov: Some(90.0),
            ..Overrides::default()
        };
        let stopped = Overrides {
            fov: Some(110.0),
            ..Overrides::default()
        };
        let disabled = Overrides {
            fov: Some(130.0),
            ..Overrides::default()
        };
        let empty = Overrides::default();
        let mods = [
            (true, true, &first),
            (true, true, &second),
            (false, true, &stopped),
            (true, false, &disabled),
        ];
        assert_eq!(last_override(mods.iter().copied(), |o| o.fov), Some(90.0));
        assert_eq!(
            last_override(mods[..1].iter().copied(), |o| o.fov),
            Some(70.0)
        );
        assert_eq!(
            last_override([(true, true, &empty)].into_iter(), |o| o.fov),
            None
        );
    }
}
