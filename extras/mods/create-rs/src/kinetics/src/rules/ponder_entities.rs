//! The entities a Ponder scene shows besides blocks: parrots (`CreateSceneBuilder.SpecialInstructions.createBirb`, the
//! Ponder library's `ParrotElement` and its `ParrotPose`s), minecarts (`createCart`, `MinecartElement`), mobs made by
//! `world.createEntity` (the Deployer's sheep, the Blaze Burner's blaze) and thrown item entities. No game types.
//!
//! The scene player replays a storyboard's rows in order to any tick (`frame(tick)` is a pure function of the tick), so each
//! element here is a small timeline the player fills from the rows and asks one question of: where and how is it now.
//!
//! What the library does, as far as it can be read from how Create calls it (the Ponder library is class files only):
//!
//! - `moveParrot`/`moveCart` (`AnimateParrotInstruction`, `AnimateMinecartInstruction`) move the element's offset by a vector
//!   over `ticks`, in a straight line at a steady rate; one that starts while another runs starts from where the first
//!   has got to ([`Track::add`]). `rotateParrot` turns it the same way, in degrees.
//! - `createBirb`/`createCart` fade the element in (`CreateParrotInstruction(10, DOWN, ..)`): it slides in from the
//!   direction over 10 ticks. `hideElement` fades it out over 15 ticks the same way ([`Fade`]); with no direction it just
//!   goes. A discarded entity (`modifyEntity(link, Entity::discard)`) goes at once.
//! - A parrot's pose runs every tick. `FacePointOfInterestPose` turns the parrot's yaw and pitch toward the scene's point of
//!   interest (`movePointOfInterest`); the library eases it, the rate of which is a guess here ([`CHASE`]). A parrot starts
//!   facing yaw 180 (its element does `setYRot(yRotO = 180)`). `FaceCursorPose` follows the mouse: the player has no cursor
//!   in the scene, so it faces the camera. `DancePose` is the vanilla party parrot, which needs a jukebox that a scene
//!   entity can't have: it sways its head instead. `FlappyPose` keeps it in the air with its wings going.

/// A point or a vector, in blocks.
pub type V3 = [f32; 3];

/// How a parrot's head eases toward its target each tick (`FacePointOfInterestPose`). Reconstructed, not read from the
/// library: the turn is smooth and finishes within about ten ticks.
pub const CHASE: f32 = 0.3;
/// The height of a parrot's eyes above its feet, in blocks (`Parrot.getEyeHeight`).
pub const EYE_HEIGHT: f32 = 0.55;
/// Ticks an element takes to slide in (`CreateParrotInstruction(10, ..)`).
pub const FADE_IN: f32 = 10.0;
/// Ticks `hideElement` takes (`FadeOutOfSceneInstruction(15, ..)`).
pub const FADE_OUT: f32 = 15.0;
/// The yaw a parrot is made with.
pub const START_YAW: f32 = 180.0;
/// A parrot (or any entity) farther than this below or above the scene is out of sight: the scenes park carts at
/// `y = -100` with `moveCart(.., 0)` to get rid of them.
pub const OUT_OF_SIGHT: f32 = 48.0;

/// The `minecraft:scale` a scene's conductor parrot is made with. The train hat's layer
/// (`machines/train_hat.rs`) sees an entity's id and scale only, and a made-for-drawing entity has no id it can look up,
/// so the scale marks it: a real parrot's is exactly 1.
pub const CONDUCTOR_SCALE: f64 = 1.003;

/// Whether `scale` (an entity's `minecraft:scale`) is the conductor marker.
pub fn is_conductor_scale(scale: f32) -> bool {
    (f64::from(scale) - CONDUCTOR_SCALE).abs() < 0.001
}

/// `ParrotPose` as a storyboard names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    FacePointOfInterest,
    FaceCursor,
    Dance,
    Flap,
}

impl Pose {
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "poi" => Self::FacePointOfInterest,
            "cursor" => Self::FaceCursor,
            "dance" => Self::Dance,
            "flap" => Self::Flap,
            _ => return None,
        })
    }
}

/// A straight-line animation in progress: from where it was to `to`, over `duration` ticks from `start`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Track {
    from: V3,
    to: V3,
    start: f32,
    duration: f32,
}

impl Track {
    pub fn at(self, tick: f32) -> V3 {
        let progress = if self.duration > 0.0 {
            ((tick - self.start) / self.duration).clamp(0.0, 1.0)
        } else if tick >= self.start {
            1.0
        } else {
            0.0
        };
        std::array::from_fn(|i| (self.to[i] - self.from[i]).mul_add(progress, self.from[i]))
    }

    /// `amount` more, from wherever the track has got to at `tick`.
    pub fn add(&mut self, amount: V3, tick: f32, duration: f32) {
        let from = self.at(tick);
        *self = Self { from, to: std::array::from_fn(|i| from[i] + amount[i]), start: tick, duration };
    }
}

/// An element sliding in or out: `direction` is the way the section is shown or hidden toward (`Direction`'s vector).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fade {
    pub start: f32,
    pub direction: Option<V3>,
    pub incoming: bool,
}

impl Fade {
    /// How far the element is displaced at `tick`, or `None` once it has left.
    pub fn offset(self, tick: f32) -> Option<V3> {
        let length = if self.incoming { FADE_IN } else { FADE_OUT };
        let progress = ((tick - self.start) / length).clamp(0.0, 1.0);
        if !self.incoming && progress >= 1.0 {
            return None;
        }
        let distance = if self.incoming { -0.5 * (1.0 - progress).powi(2) } else { 0.5 * progress.powi(2) };
        Some(self.direction.unwrap_or([0.0; 3]).map(|axis| axis * distance))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Parrot,
    Cart,
    /// A living entity `world.createEntity` made (its type is the player's to keep).
    Mob,
}

/// One element of a scene.
#[derive(Clone, Debug)]
pub struct Element {
    pub kind: Kind,
    /// Where it was put (`createBirb`'s location, a cart's, a mob's feet).
    pub base: V3,
    /// The tick it was created at.
    pub appear: f32,
    /// Its yaw when made (a cart's `angle`, a mob's `setYRot`, 180 for a parrot).
    pub yaw: f32,
    pub offset: Track,
    /// `rotateParrot`'s turn, degrees about each axis; only yaw is drawn.
    pub turn: Track,
    pub fade_in: Option<Fade>,
    pub fade_out: Option<Fade>,
    /// The tick `modifyEntity(.., Entity::discard)` removed it.
    pub gone: Option<f32>,
    pub poses: Vec<(f32, Pose)>,
    pub conductor: Vec<(f32, bool)>,
}

impl Element {
    pub fn new(kind: Kind, base: V3, appear: f32, yaw: f32, pose: Pose, direction: Option<V3>) -> Self {
        Self {
            kind,
            base,
            appear,
            yaw,
            offset: Track::default(),
            turn: Track::default(),
            fade_in: Some(Fade { start: appear, direction, incoming: true }),
            fade_out: None,
            gone: None,
            poses: vec![(appear, pose)],
            conductor: Vec::new(),
        }
    }

    pub fn parrot(base: V3, appear: f32, pose: Pose) -> Self {
        Self::new(Kind::Parrot, base, appear, START_YAW, pose, Some([0.0, -1.0, 0.0]))
    }

    pub fn cart(base: V3, appear: f32, angle: f32) -> Self {
        Self::new(Kind::Cart, base, appear, angle, Pose::Flap, Some([0.0, -1.0, 0.0]))
    }

    /// A mob in place from the first tick (a scene makes it where it stands).
    pub fn mob(base: V3, appear: f32, yaw: f32) -> Self {
        let mut element = Self::new(Kind::Mob, base, appear, yaw, Pose::Flap, None);
        element.fade_in = None;
        element
    }

    pub fn hide(&mut self, tick: f32, direction: Option<V3>) {
        if self.fade_out.is_none() {
            self.fade_out = Some(Fade { start: tick, direction, incoming: false });
        }
    }

    pub fn discard(&mut self, tick: f32) {
        self.gone.get_or_insert(tick);
    }

    pub fn conducts(&self, tick: f32) -> bool {
        self.conductor.iter().rev().find(|(at, _)| *at <= tick).is_some_and(|&(_, on)| on)
    }

    pub fn pose(&self, tick: f32) -> Pose {
        self.poses.iter().rev().find(|(at, _)| *at <= tick).map_or(Pose::FacePointOfInterest, |&(_, pose)| pose)
    }

    /// Where its feet are at `tick`, the slide of a fade included; `None` while it isn't there.
    pub fn position(&self, tick: f32) -> Option<V3> {
        if tick < self.appear || self.gone.is_some_and(|at| tick >= at) {
            return None;
        }
        let mut slide = [0.0; 3];
        if let Some(fade) = self.fade_in {
            slide = fade.offset(tick)?;
        }
        if let Some(fade) = self.fade_out.filter(|fade| tick >= fade.start) {
            let out = fade.offset(tick)?;
            slide = std::array::from_fn(|i| slide[i] + out[i]);
        }
        let moved = self.offset.at(tick);
        let position: V3 = std::array::from_fn(|i| self.base[i] + moved[i] + slide[i]);
        (position[1].abs() < OUT_OF_SIGHT + self.base[1].abs()).then_some(position)
    }

    /// The yaw and pitch a facing pose has turned a parrot to at `tick`: it starts at [`START_YAW`], and every tick of
    /// `FacePointOfInterestPose` it eases toward the point of interest as it is then. `poi` is the scene's
    /// `movePointOfInterest` calls in order (tick, point).
    pub fn head(&self, tick: f32, poi: &[(f32, V3)]) -> (f32, f32) {
        let first = self.appear.ceil() as i64;
        let last = tick.floor() as i64;
        let (mut yaw, mut pitch) = (START_YAW, 0.0);
        let step = |at: i64, yaw: &mut f32, pitch: &mut f32| {
            let at = at as f32;
            if self.pose(at) != Pose::FacePointOfInterest {
                return;
            }
            let Some(&(_, point)) = poi.iter().rev().find(|(when, _)| *when <= at) else { return };
            let Some(feet) = self.position(at) else { return };
            let (target_yaw, target_pitch) = facing(feet, point);
            *yaw += shortest(*yaw, target_yaw) * CHASE;
            *pitch += (target_pitch - *pitch) * CHASE;
        };
        for at in first..=last.min(first + 4000) {
            step(at, &mut yaw, &mut pitch);
        }
        let fraction = tick - last as f32;
        if fraction > 0.0 && last >= first {
            let (mut next_yaw, mut next_pitch) = (yaw, pitch);
            step(last + 1, &mut next_yaw, &mut next_pitch);
            yaw += shortest(yaw, next_yaw) * fraction;
            pitch += (next_pitch - pitch) * fraction;
        }
        (yaw, pitch)
    }

    /// How the element is drawn at `tick`: `None` when it isn't in the scene.
    pub fn sample(&self, tick: f32, poi: &[(f32, V3)]) -> Option<Sample> {
        let pos = self.position(tick)?;
        let turned = self.turn.at(tick)[1];
        let pose = self.pose(tick);
        let (mut yaw, mut pitch) = (self.yaw, 0.0);
        let mut head_yaw = 0.0;
        if self.kind == Kind::Parrot {
            if pose == Pose::FacePointOfInterest {
                (yaw, pitch) = self.head(tick, poi);
            }
            if pose == Pose::Dance {
                head_yaw = 22.0 * (tick * 0.45).sin();
                pitch = 12.0 * (tick * 0.9).sin();
            }
        }
        Some(Sample {
            pos,
            yaw: yaw + turned,
            head_yaw,
            head_pitch: pitch,
            faces_viewer: self.kind == Kind::Parrot && pose == Pose::FaceCursor,
            flying: pose == Pose::Flap,
            conductor: self.kind == Kind::Parrot && self.conducts(tick),
        })
    }
}

/// What the player draws of an element at one tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub pos: V3,
    /// Body yaw in degrees (0 faces south, 90 west), the turn of `rotateParrot` included.
    pub yaw: f32,
    /// The head's turn from the body, degrees.
    pub head_yaw: f32,
    /// Positive looks down.
    pub head_pitch: f32,
    /// The parrot faces the camera: the player adds the view's yaw.
    pub faces_viewer: bool,
    pub flying: bool,
    pub conductor: bool,
}

/// The yaw (0 faces +z, 90 faces -x) and pitch (positive looks down) from `feet` toward `point`.
pub fn facing(feet: V3, point: V3) -> (f32, f32) {
    let [dx, dy, dz] = [point[0] - feet[0], point[1] - (feet[1] + EYE_HEIGHT), point[2] - feet[2]];
    let ground = dx.hypot(dz);
    let yaw = if ground < 1.0e-4 { START_YAW } else { (-dx).atan2(dz).to_degrees() };
    (yaw, -dy.atan2(ground.max(1.0e-4)).to_degrees())
}

/// The signed turn from `from` to `to` by the shorter way, degrees in -180 to 180.
pub fn shortest(from: f32, to: f32) -> f32 {
    (to - from + 180.0).rem_euclid(360.0) - 180.0
}

/// An item entity a scene made with `createItemEntity`, its velocity changed by `setDeltaMovement` and its stack by
/// `setItem`: a straight line from where it was last set.
#[derive(Clone, Debug, PartialEq)]
pub struct Thrown<'a> {
    pub link: u32,
    pub id: &'a str,
    pub start: f32,
    pub origin: V3,
    pub velocity: V3,
    /// The tick it is discarded or runs out.
    pub end: f32,
}

impl Thrown<'_> {
    pub fn alive(&self, tick: f32) -> bool {
        tick >= self.start && tick - self.start <= self.end
    }

    pub fn at(&self, tick: f32) -> V3 {
        let live = tick - self.start;
        std::array::from_fn(|i| self.velocity[i].mul_add(live, self.origin[i]))
    }

    /// `setDeltaMovement` at `tick`: it goes on from where it is.
    pub fn push(&mut self, tick: f32, velocity: V3) {
        let at = self.at(tick);
        self.end -= tick - self.start;
        self.origin = at;
        self.start = tick;
        self.velocity = velocity;
    }
}

/// One box of a minecart's shape: texels (16 to a block) in a two-block frame whose middle, `(16, 0, 16)`, is the cart's
/// feet, the long side along x at yaw 0; the sprite is a block texture the atlas has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CartBox {
    pub from: V3,
    pub to: V3,
    pub sprite: &'static str,
    pub tint: u32,
}

const IRON: &str = "block/iron_block";
const METAL: u32 = 0xFF8C_8C98;

const fn cart_box(from: V3, to: V3, sprite: &'static str, tint: u32) -> CartBox {
    CartBox { from, to, sprite, tint }
}

/// A minecart as boxes: the 20 by 16 floor and four 8 texel walls of the vanilla model (`MinecartModel`), lifted 2 texels
/// off the rail, and a chest or a furnace in the body of the two cart types Create's storyboards use besides the plain one.
/// The entity's own model is a baked layer a scene can only reach for living entities (`SceneEntity`), so this stands in.
pub fn cart_boxes(kind: &str) -> Vec<CartBox> {
    let mut boxes = vec![
        cart_box([6.0, 2.0, 8.0], [26.0, 4.0, 24.0], IRON, METAL),
        cart_box([6.0, 4.0, 8.0], [26.0, 12.0, 10.0], IRON, METAL),
        cart_box([6.0, 4.0, 22.0], [26.0, 12.0, 24.0], IRON, METAL),
        cart_box([6.0, 4.0, 10.0], [8.0, 12.0, 22.0], IRON, METAL),
        cart_box([24.0, 4.0, 10.0], [26.0, 12.0, 22.0], IRON, METAL),
    ];
    match kind {
        "chest" => boxes.push(cart_box([9.0, 4.0, 9.0], [23.0, 14.0, 23.0], "block/oak_planks", 0xFFB0_9060)),
        "furnace" => boxes.push(cart_box([9.0, 4.0, 9.0], [23.0, 16.0, 23.0], "block/furnace_side", 0xFFFF_FFFF)),
        _ => {}
    }
    boxes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1.0e-3
    }

    #[test]
    fn a_move_is_a_straight_line_and_the_next_one_starts_where_it_has_got() {
        let mut track = Track::default();
        track.add([2.0, 0.0, 0.0], 10.0, 20.0);
        assert_eq!(track.at(5.0), [0.0; 3]);
        assert!(near(track.at(20.0)[0], 1.0));
        assert!(near(track.at(40.0)[0], 2.0));
        track.add([0.0, 3.0, 0.0], 20.0, 10.0);
        let mid = track.at(25.0);
        assert!(near(mid[0], 1.0) && near(mid[1], 1.5));
        assert_eq!(track.at(99.0), [1.0, 3.0, 0.0]);
    }

    #[test]
    fn a_move_of_no_ticks_happens_at_once() {
        let mut track = Track::default();
        track.add([0.0, -100.0, 4.0], 7.0, 0.0);
        assert_eq!(track.at(7.0), [0.0, -100.0, 4.0]);
    }

    #[test]
    fn a_fade_slides_in_and_out_and_a_hidden_element_is_gone() {
        let up = Some([0.0, 1.0, 0.0]);
        let incoming = Fade { start: 0.0, direction: up, incoming: true };
        assert_eq!(incoming.offset(0.0), Some([0.0, -0.5, 0.0]));
        assert_eq!(incoming.offset(10.0), Some([0.0; 3]));
        let outgoing = Fade { start: 0.0, direction: up, incoming: false };
        assert_eq!(outgoing.offset(0.0), Some([0.0; 3]));
        assert!(outgoing.offset(14.0).is_some());
        assert_eq!(outgoing.offset(15.0), None);
        assert_eq!(Fade { start: 0.0, direction: None, incoming: false }.offset(5.0), Some([0.0; 3]));
    }

    #[test]
    fn an_element_exists_from_its_creation_until_it_is_hidden_or_discarded() {
        let mut cart = Element::cart([1.0, 2.0, 3.0], 5.0, 0.0);
        assert_eq!(cart.position(4.0), None);
        assert_eq!(cart.position(15.0), Some([1.0, 2.0, 3.0]));
        cart.hide(30.0, None);
        assert!(cart.position(44.0).is_some());
        assert_eq!(cart.position(45.0), None);
        let mut mob = Element::mob([0.0; 3], 0.0, 180.0);
        mob.discard(10.0);
        assert!(mob.position(9.0).is_some());
        assert_eq!(mob.position(10.0), None);
    }

    #[test]
    fn a_cart_parked_far_below_the_scene_is_out_of_sight() {
        let mut cart = Element::cart([2.5, 1.0, 4.5], 0.0, 0.0);
        cart.offset.add([0.0, -100.0, 4.0], 20.0, 0.0);
        assert!(cart.position(19.0).is_some());
        assert_eq!(cart.position(21.0), None);
        cart.offset.add([0.0, 100.5, 0.0], 40.0, 0.0);
        assert!(cart.position(41.0).is_some());
    }

    #[test]
    fn facing_a_point_gives_the_yaw_of_the_vanilla_convention() {
        let (yaw, pitch) = facing([0.0; 3], [0.0, EYE_HEIGHT, 5.0]);
        assert!(near(yaw, 0.0) && near(pitch, 0.0));
        let (yaw, _) = facing([0.0; 3], [-5.0, EYE_HEIGHT, 0.0]);
        assert!(near(yaw, 90.0));
        let (yaw, _) = facing([0.0; 3], [5.0, EYE_HEIGHT, 0.0]);
        assert!(near(yaw, -90.0));
        let (_, pitch) = facing([0.0; 3], [0.0, EYE_HEIGHT - 5.0, 5.0]);
        assert!(near(pitch, 45.0));
    }

    #[test]
    fn the_shorter_way_round_crosses_the_seam() {
        assert!(near(shortest(170.0, -170.0), 20.0));
        assert!(near(shortest(-170.0, 170.0), -20.0));
        assert!(near(shortest(10.0, 30.0), 20.0));
    }

    #[test]
    fn a_parrot_turns_toward_the_point_of_interest_and_settles() {
        let parrot = Element::parrot([0.0; 3], 0.0, Pose::FacePointOfInterest);
        let poi = [(0.0, [0.0, EYE_HEIGHT, 5.0])];
        let (start, _) = parrot.head(0.0, &poi);
        assert!((start - 180.0).abs() > 10.0, "first step {start}");
        let (settled, _) = parrot.head(60.0, &poi);
        assert!(near(settled.rem_euclid(360.0), 0.0) || near(settled.rem_euclid(360.0), 360.0), "settled {settled}");
        // The same moment is the same answer, and the turn is continuous between ticks.
        assert_eq!(parrot.head(7.25, &poi), parrot.head(7.25, &poi));
        let (a, _) = parrot.head(7.0, &poi);
        let (b, _) = parrot.head(7.5, &poi);
        let (c, _) = parrot.head(8.0, &poi);
        assert!(shortest(a, b).abs() <= shortest(a, c).abs() + 1.0e-3);
    }

    #[test]
    fn a_new_point_of_interest_turns_it_again() {
        let parrot = Element::parrot([0.0; 3], 0.0, Pose::FacePointOfInterest);
        let poi = [(0.0, [0.0, EYE_HEIGHT, 5.0]), (60.0, [-5.0, EYE_HEIGHT, 0.0])];
        let (before, _) = parrot.head(59.0, &poi);
        let (after, _) = parrot.head(120.0, &poi);
        assert!(near(before.rem_euclid(360.0).min(360.0 - before.rem_euclid(360.0)), 0.0));
        assert!(near(after, 90.0), "after {after}");
    }

    #[test]
    fn a_parrot_that_moved_aims_from_where_it_stands() {
        let mut parrot = Element::parrot([0.0; 3], 0.0, Pose::FacePointOfInterest);
        parrot.offset.add([10.0, 0.0, 0.0], 0.0, 1.0);
        let poi = [(0.0, [0.0, EYE_HEIGHT, 0.0])];
        let (yaw, _) = parrot.head(80.0, &poi);
        // It stands at x = 10 and the point is at x = 0: it looks toward -x, yaw 90.
        assert!(near(yaw, 90.0), "yaw {yaw}");
    }

    #[test]
    fn only_the_facing_pose_chases_and_a_pose_change_keeps_the_head() {
        let mut parrot = Element::parrot([0.0; 3], 0.0, Pose::FacePointOfInterest);
        parrot.poses.push((30.0, Pose::FaceCursor));
        let poi = [(0.0, [0.0, EYE_HEIGHT, 5.0]), (40.0, [-5.0, EYE_HEIGHT, 0.0])];
        let frozen = parrot.head(31.0, &poi);
        assert_eq!(parrot.head(100.0, &poi), frozen);
        assert!(parrot.sample(100.0, &poi).unwrap().faces_viewer);
    }

    #[test]
    fn rotate_parrot_adds_to_the_yaw() {
        let mut parrot = Element::parrot([0.0; 3], 0.0, Pose::Flap);
        parrot.turn.add([0.0, 360.0, 0.0], 10.0, 20.0);
        let before = parrot.sample(10.0, &[]).unwrap().yaw;
        let half = parrot.sample(20.0, &[]).unwrap().yaw;
        assert!(near(half - before, 180.0));
        assert!(parrot.sample(20.0, &[]).unwrap().flying);
    }

    #[test]
    fn a_dancing_parrot_sways_its_head_within_bounds() {
        let parrot = Element::parrot([0.0; 3], 0.0, Pose::Dance);
        let sway = (0..200).map(|t| parrot.sample(t as f32, &[]).unwrap().head_yaw.abs()).fold(0.0, f32::max);
        assert!(sway > 10.0 && sway <= 22.0);
    }

    #[test]
    fn the_conductor_flag_follows_the_calls() {
        let mut parrot = Element::parrot([0.0; 3], 0.0, Pose::FacePointOfInterest);
        parrot.conductor.push((10.0, true));
        parrot.conductor.push((50.0, false));
        assert!(!parrot.conducts(9.0) && parrot.conducts(10.0) && parrot.conducts(49.0) && !parrot.conducts(50.0));
        assert!(parrot.sample(20.0, &[]).unwrap().conductor);
    }

    #[test]
    fn the_conductor_scale_marks_only_the_marker() {
        assert!(is_conductor_scale(CONDUCTOR_SCALE as f32));
        assert!(!is_conductor_scale(1.0));
        assert!(!is_conductor_scale(0.5));
        assert!(!is_conductor_scale(1.01));
    }

    #[test]
    fn a_thrown_item_goes_on_from_where_it_is_when_pushed() {
        let mut item = Thrown { link: 1, id: "create:iron_ingot", start: 10.0, origin: [0.0; 3], velocity: [0.0, 1.0, 0.0], end: 40.0 };
        assert!(item.alive(10.0) && item.alive(50.0) && !item.alive(51.0) && !item.alive(9.0));
        item.push(20.0, [-0.2, 0.0, 0.0]);
        assert_eq!(item.at(20.0), [0.0, 10.0, 0.0]);
        assert!(near(item.at(30.0)[0], -2.0) && near(item.at(30.0)[1], 10.0));
        // It still ends when it would have.
        assert!(item.alive(50.0) && !item.alive(51.0));
    }

    #[test]
    fn a_minecart_is_boxes_inside_its_frame_and_the_cargo_carts_have_one_more() {
        for kind in ["minecart", "chest", "furnace"] {
            for cart in cart_boxes(kind) {
                assert!(cart.from.iter().chain(&cart.to).all(|&v| (0.0..=32.0).contains(&v)), "{kind} {cart:?}");
                assert!((0..3).all(|i| cart.from[i] < cart.to[i]));
            }
        }
        assert_eq!(cart_boxes("minecart").len(), 5);
        assert_eq!(cart_boxes("chest").len(), 6);
        // The long side runs along x.
        let floor = cart_boxes("minecart")[0];
        assert!(floor.to[0] - floor.from[0] > floor.to[2] - floor.from[2]);
    }
}
