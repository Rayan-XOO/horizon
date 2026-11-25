//! Wire v1 shipped a positional snapshot. SDK 0.3 added fields inside it,
//! so sending that snapshot to an older mod can misalign the rest of Input.
use crate::{__host, game, input, ui, wire, world};
use serde::Serialize;

#[derive(Clone, Copy)]
pub(crate) enum Layout {
    Original,
    AfterHand,
    Network,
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
        let short = || input.legacy_input(input.snapshot.as_ref().map(Snapshot::from));
        match self {
            Self::Original => postcard::to_allocvec(&(&req.call, short())),
            Self::AfterHand => postcard::to_allocvec(&(&req.call, short(), input.hand_post_have)),
            Self::Network => postcard::to_allocvec(&(
                &req.call,
                input.legacy_input(input.snapshot.as_ref()),
                input.hand_post_have,
            )),
        }
    }
}

/// Shortest valid Sync wins. The snapshot is present so a decoder must
/// consume its fields. Sync invokes no mod callback and runs before Init.
pub(crate) fn detect(mut accepts: impl FnMut(&[u8]) -> bool) -> Option<Layout> {
    let probe = wire::Request {
        call: wire::Call::Sync,
        input: wire::Input {
            snapshot: Some(__host::Snapshot::default()),
            ..wire::Input::default()
        },
    };
    [Layout::Original, Layout::AfterHand, Layout::Network]
        .into_iter()
        .find(|layout| layout.encode(&probe).is_ok_and(|bytes| accepts(&bytes)))
}
