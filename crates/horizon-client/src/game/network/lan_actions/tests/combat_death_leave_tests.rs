//! `LivingEntity.remove` leaves combat on any death: a guest who dies in a
//! fight sends `ClientboundPlayerCombatEndPacket` at respawn removal,
//! whatever route the death message took (`/kill`'s explicit cause, below
//! the world, `showDeathMessages` off), exactly once, with the fight's
//! duration. The enter packet and the leave share the seeding hit at tick
//! 10; the death is at tick 60, so the duration is 50.

use crate::game::native_entity_refs::tests::with_game;
use crate::game::native_item_places::tests::open_to_lan;
use horizon_client::{
    lan::{Joined, Out, PlayerSender, guest::Guest},
    mobs::Mob,
    motion::{MotionEvent, PlayerMotion},
};
use horizon_core::geometry::Vec3;
use horizon_protocol::packets::{configuration::ClientInformation, play::Clientbound};
use std::sync::{Arc, atomic::AtomicI32, mpsc};

const CONN: u32 = 1;
/// The fight's first hit lands at this tick; the death at `DEATH_TICK`.
const FIGHT_TICK: i64 = 10;
const DEATH_TICK: i64 = 60;

fn guest_with_rx(at: [f64; 3]) -> (Guest, mpsc::Receiver<Out>) {
    let (tx, rx) = mpsc::channel();
    let mut guest = Guest::new(
        Joined {
            conn: CONN,
            uuid: 9001,
            name: "CombatGuest".into(),
            properties: Vec::new(),
            info: ClientInformation::new(8),
            brand: String::new(),
            sender: PlayerSender::new(tx, Arc::default()),
            latency: Arc::new(AtomicI32::new(0)),
            address: "127.0.0.1:1".parse().unwrap(),
            expected: false,
        },
        CONN as i32 + 19,
        at,
        8,
    );
    guest.placed = true;
    guest.loaded = true;
    guest.load_timeout = 0;
    (guest, rx)
}

/// Every packet body the guest's connection received, decoded in order.
fn received(rx: &mpsc::Receiver<Out>) -> Vec<Clientbound> {
    let mut packets = Vec::new();
    while let Ok(out) = rx.try_recv() {
        let bodies = match out {
            Out::Packet(body) => vec![body],
            Out::Packets(bodies) => bodies,
            Out::Disconnect(_) => continue,
        };
        for body in bodies {
            let mut r = horizon_protocol::buf::Reader::new(&body);
            let Ok(id) = r.varint() else { continue };
            if let Ok(p) = Clientbound::decode(id, r.rest()) {
                packets.push(p);
            }
        }
    }
    packets
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Route {
    /// The death message is built from the combat record.
    Message,
    /// An explicit death cause (`/kill`): the message route is skipped.
    ExplicitCause,
    /// Below the world: the out-of-world message route is taken instead.
    Void,
    /// `showDeathMessages` off: no message is built at all.
    MessagesOff,
}

#[test]
#[ignore = "daily"]
fn every_death_route_sends_the_combat_end_at_respawn_once() {
    for route in [
        Route::Message,
        Route::ExplicitCause,
        Route::Void,
        Route::MessagesOff,
    ] {
        with_game(|game| {
            open_to_lan(game);
            game.build_registries();
            let at = if route == Route::Void {
                [0.5, -100.0, 0.5]
            } else {
                [0.5, 70.0, 0.5]
            };
            let (guest, rx) = guest_with_rx(at);
            game.lan.as_mut().unwrap().hub.guests.push(guest);
            // A zombie to start the fight: the seeding hit at FIGHT_TICK.
            let zombie = game
                .res
                .mob_types()
                .get("minecraft:zombie")
                .unwrap()
                .clone();
            game.mobs
                .push(Mob::new(41, zombie, Vec3::new(3.5, 70.0, 0.5), 0.0));
            game.as_guest(CONN, |g| {
                g.player = Some(PlayerMotion::new(g.motion, Vec3::new(0.5, 70.0, 0.5)).unwrap());
                g.world.game_time = FIGHT_TICK;
                let source = g
                    .health_resources
                    .damage
                    .id("minecraft:mob_attack")
                    .unwrap();
                g.note_attacker("minecraft:mob_attack", 41);
                g.record_combat(&[MotionEvent::Health(
                    horizon_client::health::HealthEvent::RecordedDamage {
                        source,
                        amount: 1.0,
                    },
                )]);
            })
            .unwrap();
            let _ = received(&rx);
            match route {
                Route::ExplicitCause => {
                    let host = game.lan.as_mut().unwrap();
                    host.play.entry(CONN).or_default().death_cause =
                        Some("death.attack.generic".into());
                }
                Route::MessagesOff => {
                    assert!(game.ui.rules.set_string("show_death_messages", "false"));
                }
                _ => {}
            }
            game.world.game_time = DEATH_TICK;
            game.lan
                .as_mut()
                .unwrap()
                .hub
                .update_guest(CONN, |g| g.health = 0.0)
                .unwrap();
            game.guest_die(0, CONN);
            assert!(
                game.lan.as_ref().unwrap().hub.guest(CONN).unwrap().dead,
                "route {route:?}: health 0 kills"
            );
            let _ = received(&rx);
            game.guest_respawn(CONN);
            let packets = received(&rx);
            let ends: Vec<i32> = packets
                .iter()
                .filter_map(|p| match p {
                    Clientbound::PlayerCombatEnd(p) => Some(p.duration),
                    _ => None,
                })
                .collect();
            assert_eq!(
                ends,
                [(DEATH_TICK - FIGHT_TICK) as i32],
                "route {route:?}: exactly one end packet with the fight's duration"
            );
            let end_at = packets
                .iter()
                .position(|p| matches!(p, Clientbound::PlayerCombatEnd(_)))
                .unwrap();
            let respawn_at = packets
                .iter()
                .position(|p| matches!(p, Clientbound::Respawn(_)))
                .expect("the respawn packet follows");
            assert!(
                end_at < respawn_at,
                "route {route:?}: the leave precedes the Respawn packet"
            );
        });
    }
}
