//! `ServerPlayer.die`'s `exceptionallySend` fallback
//! (ServerPlayer.java:901-911): the substitute message reaches the dying
//! player only when the kill packet cannot be written to the wire. A long
//! but deliverable death message (past the fallback's 256-char strip
//! length, within the wire limits) reaches the dying player in full, and
//! the broadcast is full either way.
use crate::game::native_entity_refs::tests::with_game;
use crate::game::native_item_places::tests::open_to_lan;
use horizon_client::health::HealthEvent;
use horizon_client::lan::{Joined, Out, PlayerSender, guest::Guest};
use horizon_client::motion::{MotionEvent, PlayerMotion};
use horizon_client::text::Text;
use horizon_core::geometry::Vec3;
use horizon_protocol::packets::configuration::ClientInformation;
use horizon_protocol::packets::play::Clientbound as C;
use std::sync::{Arc, atomic::AtomicI32, mpsc};

fn bodies(rx: &mpsc::Receiver<Out>) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    for packet in rx.try_iter() {
        match packet {
            Out::Packet(body) => out.push(body),
            Out::Packets(packets) => out.extend(packets),
            Out::Disconnect(_) => panic!("unexpected disconnect"),
        }
    }
    out
}

fn decode(body: &[u8]) -> Option<C> {
    let mut reader = horizon_protocol::buf::Reader::new(body);
    let id = reader.varint().ok()?;
    C::decode(id, reader.rest()).ok()
}

fn component(tag: &horizon_core::nbt::Tag) -> serde_json::Value {
    horizon_core::json_nbt::tag_to_json(tag).unwrap()
}

/// A guest named `Victim` dies to a mob whose display name is `killer_len`
/// chars long, and what the dying guest and the broadcast each receive:
/// `(kill packet message, broadcast plain text)`.
fn death_with_killer_name(
    game: &mut crate::game::Game<'_>,
    killer_len: usize,
) -> (serde_json::Value, String) {
    let (tx, rx) = mpsc::channel();
    let mut guest = Guest::new(
        Joined {
            conn: 1,
            uuid: 123,
            name: "Victim".into(),
            properties: Vec::new(),
            info: ClientInformation::new(8),
            brand: String::new(),
            sender: PlayerSender::new(tx, Arc::default()),
            latency: Arc::new(AtomicI32::new(0)),
            address: "127.0.0.1:1".parse().unwrap(),
            expected: false,
        },
        20,
        [0.5, 70.0, 0.5],
        8,
    );
    guest.placed = true;
    guest.loaded = true;
    guest.health = 0.0;
    // A body already in the world, so `as_guest` does not treat the guest
    // as fresh and discard the combat record seeded below.
    let body = PlayerMotion::new(game.motion, Vec3::new(0.5, 70.0, 0.5)).unwrap();
    guest.motion = Some(Box::new(body));
    game.build_registries();
    // The killing blow in the guest's own combat tracker, as a turn that
    // recorded it leaves it there: a `mob_attack` hit from a mob displaying
    // a `killer_len`-char name.
    let source = game
        .health_resources
        .damage
        .id("minecraft:mob_attack")
        .unwrap();
    let mut tracker = game.guest_combat.remove(&1).unwrap_or_default();
    std::mem::swap(&mut game.combat, &mut tracker);
    game.note_named_attacker(
        "minecraft:mob_attack",
        999,
        Text::literal("K".repeat(killer_len)),
    );
    game.record_combat(&[MotionEvent::Health(HealthEvent::RecordedDamage {
        source,
        amount: 5.0,
    })]);
    std::mem::swap(&mut game.combat, &mut tracker);
    game.guest_combat.insert(1, tracker);
    game.lan.as_mut().unwrap().hub.guests.push(guest);
    game.guest_die(0, 1);

    let mut kill = None;
    let mut broadcast = String::new();
    for body in bodies(&rx) {
        match decode(&body) {
            Some(C::PlayerCombatKill(packet)) => kill = Some(packet),
            Some(C::SystemChat(packet)) => {
                broadcast = Text::from(component(&packet.content)).plain();
            }
            _ => {}
        }
    }
    let kill = kill.expect("the dying guest gets its kill packet");
    (component(&kill.message), broadcast)
}

/// A death message past 256 chars but well within the wire limits is
/// delivered to the dying player in full, exactly as broadcast.
#[test]
#[ignore = "daily"]
fn a_long_but_deliverable_death_message_reaches_the_dying_player_in_full() {
    with_game(|game| {
        open_to_lan(game);
        let (kill, broadcast) = death_with_killer_name(game, 300);
        assert_ne!(
            kill["translate"], "death.attack.even_more_magic",
            "no substitute for a deliverable message: {kill}"
        );
        let shown = Text::from(kill).plain();
        assert!(
            shown.encode_utf16().count() > 256,
            "the dying player sees the full message: {} units",
            shown.encode_utf16().count()
        );
        assert!(
            broadcast.encode_utf16().count() > 256,
            "the broadcast is full too: {} units",
            broadcast.encode_utf16().count()
        );
    });
}

/// A death message whose killer name cannot be written within the wire
/// limits (past the 65535-byte modified-UTF-8 bound) fails the kill
/// packet's encode, so the dying player gets the exceptionally-send
/// substitute: `death.attack.even_more_magic` under their display name,
/// hovered by the message stripped to 256 chars in yellow.
#[test]
#[ignore = "daily"]
fn an_unencodable_death_message_reaches_the_dying_player_as_even_more_magic() {
    with_game(|game| {
        open_to_lan(game);
        let (kill, _) = death_with_killer_name(game, 70_000);
        assert_eq!(kill["translate"], "death.attack.even_more_magic");
        let hover = &kill["hover_event"]["value"];
        assert_eq!(hover["translate"], "death.attack.message_too_long");
        let stripped = hover["with"][0]["text"].as_str().unwrap();
        let units = stripped.encode_utf16().count();
        assert!(
            (200..=256).contains(&units),
            "the hover holds the message stripped to 256: {units} units"
        );
        assert_eq!(hover["with"][0]["color"], "yellow");
        assert!(
            kill["with"][0].to_string().contains("Victim"),
            "the display name is the argument: {kill}"
        );
    });
}
