use super::*;
use crate::lan::sdk_boss_bar::SdkBossBar;
use horizon_protocol::packets::play::{self, Clientbound as C};

fn bar() -> SdkBossBar {
    SdkBossBar::new("Warden", 0.5, 3, 3, true, false, false)
}

fn boss_event(rx: &std::sync::mpsc::Receiver<crate::lan::Out>) -> play::BossEvent {
    let crate::lan::Out::Packet(body) = rx.try_recv().expect("a boss bar packet") else {
        panic!("expected a packet");
    };
    let mut reader = horizon_protocol::buf::Reader::new(&body);
    let id = reader.varint().unwrap();
    let C::BossEvent(event) = C::decode(id, reader.rest()).unwrap() else {
        panic!("expected a boss event");
    };
    event
}

#[test]
fn an_sdk_bar_reaches_only_its_viewer() {
    let (mut hub, rx) = hub_with_a_guest();
    assert!(hub.sdk_boss_bar(1, 0x55, Some(bar())));
    let event = boss_event(&rx);
    assert_eq!(event.id, 0x55);
    let play::BossAction::Add {
        progress,
        color,
        overlay,
        darken,
        music,
        fog,
        ..
    } = event.action
    else {
        panic!("expected an added bar");
    };
    assert_eq!(progress, 0.5);
    assert_eq!(color, 3);
    assert_eq!(overlay, 3);
    assert!(darken);
    assert!(!music);
    assert!(!fog);
    assert!(rx.try_recv().is_err());
}

#[test]
fn an_sdk_bar_can_be_removed_and_not_sent_to_an_absent_player() {
    let (mut hub, rx) = hub_with_a_guest();
    assert!(hub.sdk_boss_bar(1, 0x55, None));
    let event = boss_event(&rx);
    assert_eq!(event.id, 0x55);
    assert_eq!(event.action, play::BossAction::Remove);
    assert!(!hub.sdk_boss_bar(0x9999, 0x55, Some(bar())));
    assert!(rx.try_recv().is_err());
}
