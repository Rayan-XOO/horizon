//! Wire v1 and v2 put a positional snapshot before the rest of the input.
//! Match the library's snapshot layout so it can read the following fields.
use crate::{__host, game, input, ui, wire, world};
use serde::Serialize;

const HUD_LAYER_VISIBLE: u8 = 33;
const ENTITY_LAYER: u8 = 34;
const ARM_PART_POSE: u8 = 35;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Layout {
    Original,
    AfterHand,
    Network,
    NetworkClipboard,
    Combined,
    NetworkBeforeHand,
    V2 {
        snapshot: V2Snapshot,
        network_before_hand: bool,
    },
}

#[derive(Serialize)]
struct Snapshot<'a> {
    player: &'a Option<game::Player>,
    clock: Option<game::Clock>,
    held: &'a Option<input::HeldItem>,
    view_hit: &'a Option<(f32, world::Hit)>,
    carried: bool,
    flying: bool,
}

impl<'a> From<&'a __host::Snapshot> for Snapshot<'a> {
    fn from(s: &'a __host::Snapshot) -> Self {
        Self {
            player: &s.player,
            clock: s.clock,
            held: &s.held,
            view_hit: &s.view_hit,
            carried: s.carried,
            flying: s.flying,
        }
    }
}

#[derive(Serialize)]
struct NetworkSnapshot<'a> {
    base: Snapshot<'a>,
    server: crate::Server,
    latency: Option<u32>,
    mod_net: bool,
}

impl<'a> From<&'a __host::Snapshot> for NetworkSnapshot<'a> {
    fn from(s: &'a __host::Snapshot) -> Self {
        Self {
            base: Snapshot::from(s),
            server: s.server,
            latency: s.latency,
            mod_net: s.mod_net,
        }
    }
}

fn clipboard_snapshot(s: &__host::Snapshot) -> (NetworkSnapshot<'_>, &str) {
    (s.into(), &s.clipboard)
}

fn tab_list(s: &__host::Snapshot) -> (&str, &str) {
    (&s.tab_header, &s.tab_footer)
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum V2Snapshot {
    Clipboard,
    TabList,
    ServerBrand,
    Current,
}

impl V2Snapshot {
    fn encode(self, req: &wire::Request) -> postcard::Result<Vec<u8>> {
        let snapshot = req.input.snapshot.as_ref();
        match self {
            Self::Clipboard => Self::request(req, snapshot.map(clipboard_snapshot)),
            Self::TabList => {
                Self::request(req, snapshot.map(|s| (clipboard_snapshot(s), tab_list(s))))
            }
            Self::ServerBrand => Self::request(
                req,
                snapshot.map(|s| (clipboard_snapshot(s), tab_list(s), &s.server_brand)),
            ),
            Self::Current => postcard::to_allocvec(req),
        }
    }

    fn request<S: Serialize>(
        req: &wire::Request,
        snapshot: Option<S>,
    ) -> postcard::Result<Vec<u8>> {
        let input = &req.input;
        postcard::to_allocvec(&(
            &req.call,
            input.legacy_input(snapshot),
            input.hand_post_have,
            &input.player_state,
            &input.held_keys,
        ))
    }
}

#[derive(Serialize)]
struct Input<'a, S> {
    snapshot: Option<S>,
    events: &'a [input::Event],
    typed: &'a [input::Typed],
    cursor: Option<Option<ui::Point>>,
    surface: &'a [world::SurfaceHeights],
    columns: &'a [world::ColumnBlocks],
    screen_closed: bool,
    post_have: (u64, u64),
}

impl<'a> wire::Input {
    fn legacy_input<S>(&'a self, snapshot: Option<S>) -> Input<'a, S> {
        Input {
            snapshot,
            events: &self.events,
            typed: &self.typed,
            cursor: self.cursor,
            surface: &self.surface,
            columns: &self.columns,
            screen_closed: self.screen_closed,
            post_have: self.post_have,
        }
    }
}

impl Layout {
    pub(crate) fn encode(self, req: &wire::Request) -> postcard::Result<Vec<u8>> {
        let input = &req.input;
        let snapshot = input.snapshot.as_ref();
        let short = || input.legacy_input(snapshot.map(Snapshot::from));
        let clipboard = || input.legacy_input(snapshot.map(clipboard_snapshot));
        match self {
            Self::Original => postcard::to_allocvec(&(&req.call, short())),
            Self::AfterHand => postcard::to_allocvec(&(&req.call, short(), input.hand_post_have)),
            Self::Network => {
                let network = input.legacy_input(snapshot.map(NetworkSnapshot::from));
                postcard::to_allocvec(&(&req.call, network))
            }
            Self::NetworkClipboard => postcard::to_allocvec(&(&req.call, clipboard())),
            Self::Combined | Self::NetworkBeforeHand => {
                postcard::to_allocvec(&(&req.call, clipboard(), input.hand_post_have))
            }
            Self::V2 { snapshot, .. } => snapshot.encode(req),
        }
    }

    pub(crate) fn decode(self, bytes: &mut [u8]) -> postcard::Result<wire::Reply> {
        let render_layers = matches!(
            self,
            Self::V2 {
                snapshot: V2Snapshot::Current,
                ..
            }
        );
        if matches!(
            self,
            Self::Original
                | Self::AfterHand
                | Self::Combined
                | Self::V2 {
                    network_before_hand: false,
                    ..
                }
        ) && !render_layers
        {
            return postcard::from_bytes(bytes);
        }
        // Translate one-byte output tags in builds that ordered the outputs differently.
        let (count, rest) = reply_outputs(bytes)?;
        let mut offset = bytes.len() - rest.len();
        for _ in 0..count {
            let tag = *bytes
                .get(offset)
                .ok_or(postcard::Error::DeserializeUnexpectedEnd)?;
            bytes[offset] = match self {
                _ if render_layers && matches!(tag, HUD_LAYER_VISIBLE | ENTITY_LAYER) => {
                    render_layer_tag(&bytes[offset + 1..])
                }
                Self::NetworkBeforeHand
                | Self::V2 {
                    network_before_hand: true,
                    ..
                } => match tag {
                    11..=14 => tag + 4,
                    15..=18 => tag - 4,
                    i => i,
                },
                Self::Network | Self::NetworkClipboard => {
                    let inserted = if matches!(self, Self::NetworkClipboard) {
                        4
                    } else {
                        3
                    };
                    match tag {
                        0 => 0,
                        i if (1..=inserted).contains(&i) => i + 14,
                        i if i <= 10 + inserted => i - inserted,
                        _ => return Err(postcard::Error::DeserializeBadEnum),
                    }
                }
                _ => tag,
            };
            let (_, remaining) = postcard::take_from_bytes::<__host::Output>(&bytes[offset..])?;
            offset = bytes.len() - remaining.len();
        }
        postcard::from_bytes(bytes)
    }
}

fn render_layer_tag(payload: &[u8]) -> u8 {
    // The two lane builds assigned these tags in opposite order. A HUD layer
    // starts with a minecraft id and a bool. Read as an entity layer, that bool
    // would be a control character inside the model name.
    let is_hud = postcard::take_from_bytes::<(&str, bool)>(payload).is_ok_and(|((id, _), _)| {
        id.strip_prefix("minecraft:").is_some_and(|path| {
            !path.is_empty() && path.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
        })
    });
    if is_hud {
        HUD_LAYER_VISIBLE
    } else {
        ENTITY_LAYER
    }
}

fn reply_outputs(bytes: &[u8]) -> postcard::Result<(usize, &[u8])> {
    type ReplyPrefix = (
        Option<Result<crate::Registration, String>>,
        Option<Result<Option<String>, String>>,
    );
    let (_, rest) = postcard::take_from_bytes::<ReplyPrefix>(bytes)?;
    postcard::take_from_bytes(rest)
}

/// Shortest valid Sync wins. The snapshot is present so a decoder must
/// consume its fields. Sync invokes no mod callback and runs before Init.
pub(crate) fn detect(mut reply: impl FnMut(&[u8]) -> Vec<u8>) -> Option<Layout> {
    let mut probe = wire::Request {
        call: wire::Call::Sync,
        input: wire::Input {
            snapshot: Some(__host::Snapshot::default()),
            ..wire::Input::default()
        },
    };
    let layout = [
        Layout::Original,
        Layout::AfterHand,
        Layout::Network,
        Layout::NetworkClipboard,
        Layout::Combined,
    ]
    .into_iter()
    .find(|layout| {
        layout.encode(&probe).is_ok_and(|bytes| {
            postcard::from_bytes::<wire::Reply>(&reply(&bytes)).is_ok_and(|r| !r.panicked)
        })
    })?;
    if matches!(layout, Layout::Combined) {
        // A nonzero pass hash makes Sync clear the pass. Its tag identifies
        // builds with the same request fields that put the network replies first.
        probe.input.hand_post_have.0 = 1;
        let bytes = reply(&layout.encode(&probe).ok()?);
        if network_before_hand(&bytes) {
            return Some(Layout::NetworkBeforeHand);
        }
    }
    Some(layout)
}

fn network_before_hand(reply: &[u8]) -> bool {
    matches!(reply_outputs(reply), Ok((1, [17, ..])))
}

pub(crate) fn detect_v2(mut reply: impl FnMut(&[u8]) -> Vec<u8>) -> Option<Layout> {
    let probe = wire::Request {
        call: wire::Call::Sync,
        input: wire::Input {
            snapshot: Some(__host::Snapshot::default()),
            hand_post_have: (1, 0),
            ..wire::Input::default()
        },
    };
    [
        V2Snapshot::Clipboard,
        V2Snapshot::TabList,
        V2Snapshot::ServerBrand,
        V2Snapshot::Current,
    ]
    .into_iter()
    .find_map(|snapshot| {
        let mut bytes = reply(&snapshot.encode(&probe).ok()?);
        let layout = Layout::V2 {
            snapshot,
            network_before_hand: network_before_hand(&bytes),
        };
        layout
            .decode(&mut bytes)
            .is_ok_and(|r| !r.panicked)
            .then_some(layout)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn early_network_requests_keep_the_snapshot_boundary() {
        let req = wire::Request {
            call: wire::Call::Sync,
            input: wire::Input {
                snapshot: Some(__host::Snapshot {
                    clipboard: "c".into(),
                    tab_header: "header".into(),
                    tab_footer: "footer".into(),
                    server_brand: "brand".into(),
                    hud_visible: true,
                    ..__host::Snapshot::default()
                }),
                hand_post_have: (1, 0),
                held_keys: vec!["a".into()],
                ..wire::Input::default()
            },
        };
        let v1 = [
            5, 1, // Sync, snapshot present
            0, 0, 0, 0, 0, 0, // classic snapshot
            0, 0, 0, 1, b'c', // server, latency, channel flag and clipboard
            0, 0, 0, 0, 0, 0, // events through screen_closed
            0, 0, 1, 0, // post and hand post state
        ];
        assert_eq!(Layout::Combined.encode(&req).unwrap(), v1);
        let encoded = V2Snapshot::Clipboard.encode(&req).unwrap();
        assert_eq!(encoded, [v1.as_slice(), &[0, 1, 1, b'a']].concat());
    }

    #[test]
    fn clipboard_and_screen_replies_from_early_network_mods_keep_their_meaning() {
        let mut wire_v1 = [
            0, 0, 2, // no init or command, two outputs
            4, 1, b'x', // clipboard with "x"
            5, 1, // open screen
            0, 0, 0, 0, 0, 0, 0, 0, // empty remaining reply fields
        ];
        let reply = Layout::NetworkClipboard.decode(&mut wire_v1).unwrap();
        assert_eq!(
            reply.out,
            [
                __host::Output::Clipboard { text: "x".into() },
                __host::Output::Screen { open: true },
            ]
        );
    }

    fn reply_with(output: &[u8]) -> Vec<u8> {
        let mut bytes = vec![0, 0, 1];
        bytes.extend_from_slice(output);
        bytes.extend(std::iter::repeat_n(0, 8));
        bytes
    }

    #[test]
    fn both_render_layer_orders_decode_to_the_same_commands() {
        use __host::Output;

        let layout = Layout::V2 {
            snapshot: V2Snapshot::Current,
            network_before_hand: false,
        };
        let expected = [
            Output::EntityLayer {
                entity_id: 18,
                model: "humanoid".into(),
                texture: "entity/cape".into(),
                color: None,
                full_bright: true,
            },
            Output::HudLayerVisible {
                layer: "minecraft:hotbar".into(),
                visible: false,
            },
        ];
        let mut entity = postcard::to_allocvec(&expected[0]).unwrap();
        let mut hud = postcard::to_allocvec(&expected[1]).unwrap();
        assert_eq!((entity[0], hud[0]), (ENTITY_LAYER, HUD_LAYER_VISIBLE));
        for (entity_tag, hud_tag) in [
            (ENTITY_LAYER, HUD_LAYER_VISIBLE),
            (HUD_LAYER_VISIBLE, ENTITY_LAYER),
        ] {
            entity[0] = entity_tag;
            hud[0] = hud_tag;
            let mut bytes = reply_with(&[entity.as_slice(), hud.as_slice()].concat());
            bytes[2] = 2;
            assert_eq!(layout.decode(&mut bytes).unwrap().out, expected);
        }
    }

    #[test]
    fn old_reply_tags_keep_their_meaning_in_every_legacy_layout() {
        let cases: &[(Layout, &[u8], __host::Output)] = &[
            (
                Layout::Original,
                &[1, 1],
                __host::Output::Screen { open: true },
            ),
            (
                Layout::AfterHand,
                &[1, 1],
                __host::Output::Screen { open: true },
            ),
            (
                Layout::Combined,
                &[1, 1],
                __host::Output::Screen { open: true },
            ),
            (
                Layout::Network,
                &[4, 1],
                __host::Output::Screen { open: true },
            ),
            (
                Layout::NetworkClipboard,
                &[5, 1],
                __host::Output::Screen { open: true },
            ),
            (
                Layout::NetworkBeforeHand,
                &[14, 1, b'x'],
                __host::Output::Clipboard { text: "x".into() },
            ),
            (
                Layout::V2 {
                    snapshot: V2Snapshot::Clipboard,
                    network_before_hand: true,
                },
                &[14, 1, b'x'],
                __host::Output::Clipboard { text: "x".into() },
            ),
        ];
        for (layout, tag, expected) in cases {
            let mut bytes = reply_with(tag);
            let reply = layout
                .decode(&mut bytes)
                .unwrap_or_else(|error| panic!("{layout:?} rejected its own reply tag: {error:?}"));
            assert_eq!(reply.out.len(), 1, "layout {layout:?}");
            assert_eq!(&reply.out[0], expected, "layout {layout:?}");
        }
    }

    #[test]
    fn replies_from_other_legacy_layouts_are_rejected_instead_of_misread() {
        let mut bytes = reply_with(&[18, 1, b'x']);
        assert!(Layout::Network.decode(&mut bytes).is_err());
    }
}
