//! Read 774 client actions into the shared server structures, keeping native content IDs.
use super::{Native774, VERSION, ids, nids};
use crate::{
    Error, Result, State,
    buf::{Codec, LpVec3, Reader, Writer},
    packets::play,
};
use std::collections::VecDeque;

#[derive(Default)]
pub(super) struct ServerPlace {
    position: [f64; 3],
    yaw: f32,
    pitch: f32,
    pub pending: VecDeque<play::PlayerPosition>,
    /// The entity of an INTERACT_AT whose plain INTERACT follow-up is the same
    /// native client's duplicate, not a vanilla guest's own interaction.
    pub interact_at: Option<i32>,
}

impl Native774 {
    pub(super) fn serving_serverbound(&self, body: &[u8]) -> Result<Option<Vec<u8>>> {
        let state = self.reading();
        let mut r = Reader::new(body);
        let wire = r.varint()?;
        let payload = r.rest();
        if state == State::Handshake && wire == nids::handshake::serverbound::INTENTION {
            return self.intention(payload).map(Some);
        }
        if state == State::Play && wire == nids::play::serverbound::SWING {
            self.server_place.lock().unwrap().interact_at = None;
            let hand = Reader::new(payload).varint()?;
            return Ok(Some(
                if hand == 0 {
                    play::Serverbound::Punch(crate::packets::Empty)
                } else {
                    play::Serverbound::SwingHand(play::SwingHand { hand })
                }
                .encode(),
            ));
        }
        // 774 names the spectator's pick after the entity's UUID; the host reads
        // the pinned packet with a VarInt entity id. The generic id table picks
        // `SPECTATOR_ACTION` for wire 61, but its payload is not what the host reads.
        if state == State::Play && wire == nids::play::serverbound::TELEPORT_TO_ENTITY {
            let uuid = Reader::new(payload).uuid()?;
            self.server_place.lock().unwrap().interact_at = None;
            let target = self
                .uuids
                .lock()
                .unwrap()
                .iter()
                .find_map(|(&entity, &known)| (known == uuid).then_some(entity));
            return Ok(target.map(|target| {
                play::Serverbound::SpectatorAction(play::SpectatorAction {
                    target: Some(target),
                })
                .encode()
            }));
        }
        let Some(id) = VERSION.serverbound_id_up(state, wire) else {
            return Ok(None);
        };
        if state == State::Play && id != ids::play::serverbound::INTERACT {
            self.server_place.lock().unwrap().interact_at = None;
        }
        match (state, id) {
            (State::Login, ids::login::serverbound::LOGIN_ACKNOWLEDGED) => {
                self.set_reading(State::Configuration)
            }
            (State::Configuration, ids::configuration::serverbound::FINISH_CONFIGURATION) => {
                self.set_reading(State::Play)
            }
            (State::Play, ids::play::serverbound::CONFIGURATION_ACKNOWLEDGED) => {
                self.set_reading(State::Configuration)
            }
            _ => {}
        }
        use ids::play::serverbound as sb;
        let mut r = Reader::new(payload);
        let mut w = Writer::new();
        w.varint(id);
        match (state, id) {
            (State::Play, sb::ACCEPT_TELEPORTATION) => {
                let id = r.varint()?;
                let mut place = self.server_place.lock().unwrap();
                if let Some(index) = place.pending.iter().position(|p| p.teleport == id) {
                    for _ in 0..=index {
                        let p = place.pending.pop_front().unwrap();
                        for (axis, bit) in [play::relative::X, play::relative::Y, play::relative::Z]
                            .into_iter()
                            .enumerate()
                        {
                            place.position[axis] = p.position[axis]
                                + if p.relatives & bit != 0 {
                                    place.position[axis]
                                } else {
                                    0.0
                                };
                        }
                        place.yaw = p.yaw
                            + if p.relatives & play::relative::Y_ROT != 0 {
                                place.yaw
                            } else {
                                0.0
                            };
                        place.pitch = (p.pitch
                            + if p.relatives & play::relative::X_ROT != 0 {
                                place.pitch
                            } else {
                                0.0
                            })
                        .clamp(-90.0, 90.0);
                    }
                }
                play::AcceptTeleportation::write(
                    &play::AcceptTeleportation {
                        id,
                        x: place.position[0],
                        y: place.position[1],
                        z: place.position[2],
                        yaw: place.yaw,
                        pitch: place.pitch,
                    },
                    &mut w,
                );
            }
            (State::Play, sb::MOVE_PLAYER_POS | sb::MOVE_PLAYER_POS_ROT | sb::MOVE_PLAYER_ROT) => {
                let mut place = self.server_place.lock().unwrap();
                if id != sb::MOVE_PLAYER_ROT {
                    place.position = [r.f64()?, r.f64()?, r.f64()?];
                }
                if id != sb::MOVE_PLAYER_POS {
                    place.yaw = r.f32()?;
                    place.pitch = r.f32()?;
                }
                w.bytes(payload);
            }
            (State::Play, sb::PLAYER_ACTION) => {
                let action = r.varint()?;
                w.varint(if action == 0 {
                    0
                } else {
                    action.wrapping_add(1)
                });
                w.bytes(r.rest());
            }
            (State::Play, sb::INTERACT) => {
                let entity = r.varint()?;
                match r.varint()? {
                    0 => {
                        let mut place = self.server_place.lock().unwrap();
                        if place.interact_at == Some(entity) {
                            place.interact_at = None;
                            return Ok(None);
                        }
                        place.interact_at = None;
                        drop(place);
                        let hand = r.varint()?;
                        let secondary = r.bool()?;
                        w.varint(entity);
                        w.varint(hand);
                        LpVec3::write(&[0.0; 3], &mut w);
                        w.bool(secondary);
                    }
                    1 => {
                        r.bool()?;
                        self.server_place.lock().unwrap().interact_at = None;
                        return Ok(Some(
                            play::Serverbound::Attack(play::Attack { id: entity }).encode(),
                        ));
                    }
                    2 => {
                        let location = [r.f32()?, r.f32()?, r.f32()?].map(f64::from);
                        let hand = r.varint()?;
                        let secondary = r.bool()?;
                        self.server_place.lock().unwrap().interact_at = Some(entity);
                        w.varint(entity);
                        w.varint(hand);
                        LpVec3::write(&location, &mut w);
                        w.bool(secondary);
                    }
                    _ => return Err(Error::new("invalid 1.21.11 interaction action")),
                }
            }
            (State::Play, sb::SIGN_UPDATE) => {
                w.i64(r.i64()?);
                let front = r.bool()?;
                for _ in 0..4 {
                    w.string(&r.string(384)?);
                }
                w.varint(i32::from(front));
            }
            (State::Play, sb::SET_CREATIVE_MODE_SLOT | sb::CONTAINER_CLICK) => {
                let packet = {
                    let _native = VERSION.ids().map(|ids| {
                        crate::adapter::ids::renumbering(ids, crate::adapter::ids::Way::Native)
                    });
                    play::Serverbound::decode(id, payload)?
                };
                let _pinned = crate::adapter::ids::pinned();
                return Ok(Some(packet.encode()));
            }
            _ => w.bytes(payload),
        }
        Ok(Some(w.data))
    }
}
