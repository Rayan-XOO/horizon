"""Exercise the live remote_mining method with scripted world and packet sinks.

Vanilla reference: MultiPlayerGameMode.startDestroyBlock/continueDestroyBlock.
The first_person parity harness separately checks consecutive instant breaks
against the pinned client; this fixture catches drift in the multiplayer path.
"""
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[1]


@unittest.skipUnless(shutil.which("rustc"), "requires Rust")
class RemoteMiningTests(unittest.TestCase):
    def test_break_timing_and_packets(self):
        source = (ROOT / "crates/horizon-client/src/game/remote.rs").read_text()
        start = source.index("    pub(super) fn stop_remote_mining(")
        end = source.index("    /// MultiPlayerGameMode.destroyBlock", start)
        fixture = r'''
#![allow(dead_code)]
#[derive(Clone, Copy)]
struct Hit { pos: [i32; 3], face: u8 }
/// The held stack: `ItemStack.item`, which the debug-stick check reads.
struct Stack { item: &'static str }
struct Mining { pos: [i32; 3], progress: f32, per_tick: f32, ticks: u32 }
#[derive(Default)]
struct Remote { destroy_delay: u32, destroying: Option<([i32; 3], u8, f32)>, destroying_item: String, is_destroying: bool }
struct Ground { on_ground: bool }
struct Player { ground: Ground }
#[derive(Clone)]
struct Sounds { hit: String, volume: f32, pitch: f32 }
#[derive(Clone)]
struct Facts { hardness: f32, name: String, requires_tool: bool, sounds: Sounds }
struct Resources { facts: Facts, speed: f32, tool_allows_creative: bool }
impl Resources {
    fn can_destroy_block(&self, _: Option<&Stack>, creative: bool) -> bool {
        !creative || self.tool_allows_creative
    }
    fn facts(&self) -> &Self { self }
    fn items(&self) -> &Self { self }
    fn get(&self, _: u32) -> &Facts { &self.facts }
    fn is_air(&self, state: u32) -> bool { state == 0 }
    fn mining_speed(&self, _: Option<&()>, _: &str) -> f32 { self.speed }
    fn correct_for_drops(&self, _: Option<&()>, _: &str) -> bool { true }
}
#[derive(Default)]
struct World { broken: Vec<[i32; 3]> }
impl World {
    fn block(&self, x: i32, y: i32, z: i32) -> u32 {
        u32::from(!self.broken.contains(&[x, y, z]))
    }
}
#[derive(Clone, Copy)]
struct Border { contains: bool }
impl Border {
    fn contains(&self, _: f64, _: f64) -> bool { self.contains }
}
struct Audio { played: Vec<String>, captured: Vec<String> }
impl Audio {
    // Level.playSound: captured for the LAN guests.
    fn play(&mut self, name: &str, _: Option<[f64; 3]>, _: f32, _: f32) {
        self.played.push(name.to_string());
        self.captured.push(name.to_string());
    }
    // ClientLevel.playLocalSound: only the digger hears it.
    fn play_local(&mut self, name: &str, _: Option<[f64; 3]>, _: f32, _: f32) {
        self.played.push(name.to_string());
    }
}
mod play {
    #[derive(Debug, PartialEq)]
    pub struct PlayerAction {
        pub action: u8, pub pos: [i32; 3], pub direction: u8, pub sequence: i32,
    }
}
enum S { PlayerAction(play::PlayerAction) }
fn face_direction(face: u8) -> u8 { face }
// Game/block_breaking.rs: continueDestroyBlock's hit-sound cadence, keyed on
// the tick count before this one (#2277), shared with the local hand.
fn hit_sound_tick(tick_number: u32) -> bool { tick_number != 0 && tick_number.is_multiple_of(4) }
fn selected_hit_sound_tick(tick_number: u32) -> bool { hit_sound_tick(tick_number) }
fn selected_start_breaking_effects() -> bool { true }
struct Game {
    remote: Option<Remote>, mining: Option<Mining>, creative: bool,
    world: World, res: Resources, player: Option<Player>, audio: Audio,
    hit: Hit, sequence: i32, packets: Vec<play::PlayerAction>, restricted: bool,
    border: Border,
}
impl Game {
    fn main_hand_key(&self) -> String { String::new() }
    fn reset_attack_strength(&mut self) {}
    fn new(hardness: f32, speed: f32, creative: bool) -> Self {
        Self {
            remote: Some(Remote::default()), mining: None, creative,
            world: World::default(),
            res: Resources { facts: Facts { hardness, name: "block".into(),
                requires_tool: false, sounds: Sounds { hit: "hit".into(), volume: 1.0, pitch: 1.0 } }, speed, tool_allows_creative: true },
            player: Some(Player { ground: Ground { on_ground: true } }),
            audio: Audio { played: Vec::new(), captured: Vec::new() },
            hit: Hit { pos: [0, 64, 0], face: 1 }, sequence: 0, packets: vec![],
            restricted: false, border: Border { contains: true },
        }
    }
    fn pick(&self) -> Option<Hit> { Some(self.hit) }
    fn held(&self) -> Option<&Stack> { None }
    // Player.blockActionRestricted: adventure without a can_break item.
    fn remote_break_restricted(&self, _: [i32; 3]) -> bool { self.restricted }
    // Game::destroy_progress (hand.rs) for a harvestable block on the ground.
    fn destroy_progress(&self, _: [i32; 3]) -> f32 {
        self.res.speed / self.res.facts.hardness / 30.0
    }
    fn next_sequence(&mut self) -> i32 { self.sequence += 1; self.sequence }
    fn predict_break(&mut self, pos: [i32; 3], _: u32, _: i32) { self.world.broken.push(pos); }
    fn send(&mut self, S::PlayerAction(packet): S) { self.packets.push(packet); }
    fn crack_particle(&mut self, _: [i32; 3], _: u8, _: u32) {}
    // RedStoneOreBlock.attack's dust (sculk.rs): no particles in this fixture.
    fn redstone_ore_particles(&mut self, _: [i32; 3]) {}
    // ClientLevel.addBreakingBlockEffects: the hit sound once, when the dig
    // starts, as ClientLevel.playLocalSound; the server's level events play it
    // for others while the block is mined.
    fn breaking_block_effects(&mut self, _: [i32; 3], _: u8, play_sound: bool) {
        if play_sound {
            self.audio.play_local("hit", None, 1.0, 1.0);
        }
    }
    // Tutorial.onDestroyBlock (tutorial.rs): the hints play no part in mining.
    fn tutorial_destroy<T>(&mut self, _: T, _: f32) {}
METHOD
}
fn main() {
    // Zero-hardness blocks and a tool fast enough to break in one tick.
    for (hardness, speed) in [(0.0, 1.0), (0.5, 15.0), (0.5, 30.0)] {
        let mut game = Game::new(hardness, speed, false);
        for tick in 0..8 {
            game.hit.pos[0] = tick;
            game.remote_mining(tick == 0);
            assert_eq!(game.world.broken.len(), tick as usize + 1,
                "instant break must happen every held tick");
            let remote = game.remote.as_ref().unwrap();
            assert_eq!(remote.destroy_delay, 0);
            assert!(remote.destroying.is_none());
            assert!(game.mining.is_none());
            assert_eq!(game.packets[tick as usize], play::PlayerAction {
                action: 0, pos: [tick, 64, 0], direction: 1, sequence: tick + 1,
            });
        }
        assert_eq!(game.packets.len(), 8, "instant breaks only send START");
    }
    // Gradual breaking still sends STOP and waits five continuation ticks.
    let mut game = Game::new(1.0, 15.0, false);
    game.remote_mining(true);
    assert!(game.world.broken.is_empty());
    // The dig plays the hit sound once, when it starts (#2277): the server's
    // destroy progress level events play it while the block is mined.
    assert_eq!(game.audio.played, ["hit"]);
    assert!(game.audio.captured.is_empty(), "the start's own hit sound is local too");
    game.remote_mining(false);
    assert!(game.world.broken.is_empty());
    game.remote_mining(false);
    assert_eq!(game.world.broken.len(), 1);
    // This block breaks on its second ongoing tick, before the fourth one the
    // hit sound waits for, so the start's sound is the only one heard.
    assert_eq!(game.audio.played, ["hit"]);
    assert!(
        game.audio.captured.is_empty(),
        "predicted hit sounds must not be captured for the guests"
    );
    assert_eq!(game.packets.iter().map(|p| p.action).collect::<Vec<_>>(), [0, 3]);
    assert_eq!(game.remote.as_ref().unwrap().destroy_delay, 5);
    game.hit.pos[0] = 1;
    for _ in 0..5 {
        game.remote_mining(false);
        assert_eq!(game.packets.len(), 2);
    }
    game.remote_mining(false);
    assert_eq!(game.packets.len(), 3);
    assert_eq!(game.packets[2].action, 0);
    // Creative also keeps its five-tick delay, even for zero-hardness blocks.
    let mut game = Game::new(0.0, 1.0, true);
    game.remote_mining(true);
    game.hit.pos[0] = 1;
    assert_eq!(game.remote.as_ref().unwrap().destroy_delay, 5);
    for _ in 0..5 {
        game.remote_mining(false);
        assert_eq!(game.world.broken.len(), 1);
    }
    game.remote_mining(false);
    assert_eq!(game.world.broken.len(), 2);
    assert_eq!(game.remote.as_ref().unwrap().destroy_delay, 5);
    // A slow dig plays the hit sound on its fourth and eighth ongoing ticks,
    // not on the first (`ServerPlayerGameMode.tick`: `ticksSpentDestroying % 4
    // == 0`); the start's own sound is separate, so there is no double at tick 0/1.
    let mut game = Game::new(1.0, 1.0, false);
    game.remote_mining(true);
    assert_eq!(game.audio.played.len(), 1, "start plays one hit sound");
    let mut sound_ticks = Vec::new();
    for ongoing in 1..=8u32 {
        game.remote_mining(false);
        let heard = game.audio.played.len();
        if heard > sound_ticks.len() + 1 {
            sound_ticks.push(ongoing);
        }
    }
    assert_eq!(sound_ticks, [4, 8], "hit sound on the 4th and 8th ongoing ticks");
    assert!(game.audio.captured.is_empty());
    // A restricted tool must neither predict a break nor send START in Creative.
    let mut game = Game::new(1.0, 1.0, true);
    game.res.tool_allows_creative = false;
    game.remote_mining(true);
    game.remote_mining(false);
    assert!(game.world.broken.is_empty());
    assert!(game.packets.is_empty());
    // Survival still mines with the same tool. Switching to Creative aborts the crack.
    game.creative = false;
    game.remote_mining(true);
    assert_eq!(game.packets[0].action, 0);
    game.creative = true;
    game.remote_mining(false);
    assert_eq!(game.packets.iter().map(|p| p.action).collect::<Vec<_>>(), [0, 2]);
    // stopDestroyBlock keeps destroyBlockPos and the item and zeroes only the progress, so a
    // resumed dig on the same block sends no new START (#4124).
    let stopped = game.remote.as_ref().unwrap();
    assert_eq!(
        stopped.destroying.map(|(p, _, progress)| (p, progress)),
        Some((game.hit.pos, 0.0))
    );
    assert!(!stopped.is_destroying);
    assert!(game.mining.is_none());
    assert!(game.world.broken.is_empty());
    // An adventure player without can_break (#3027): startDestroyBlock
    // refuses before predicting, so nothing breaks, cracks or is sent.
    for (hardness, speed) in [(0.0, 1.0), (1.0, 15.0)] {
        let mut game = Game::new(hardness, speed, false);
        game.restricted = true;
        game.remote_mining(true);
        for _ in 0..40 {
            game.remote_mining(false);
        }
        assert!(game.world.broken.is_empty());
        assert!(game.packets.is_empty());
        assert!(game.audio.played.is_empty());
        assert!(game.mining.is_none());
        assert!(game.remote.as_ref().unwrap().destroying.is_none());
    }
    // MultiPlayerGameMode.startDestroyBlock refuses a target outside the
    // border before prediction, in Survival and in Creative.
    for creative in [false, true] {
        let mut game = Game::new(0.0, 1.0, creative);
        game.border.contains = false;
        game.remote_mining(true);
        assert!(game.world.broken.is_empty());
        assert!(game.packets.is_empty());
        assert!(game.audio.played.is_empty());
    }
}
'''.replace("METHOD", source[start:end].replace("pub(super) fn", "fn")
               .replace("crate::game::block_breaking::", ""))
        with tempfile.TemporaryDirectory(prefix="remote-mining-") as directory:
            path = Path(directory)
            (path / "main.rs").write_text(fixture)
            compiled = subprocess.run(["rustc", "--edition=2024", str(path / "main.rs"), "-o", str(path / "probe")],
                                      capture_output=True, text=True)
            self.assertEqual(compiled.returncode, 0, compiled.stdout + compiled.stderr)
            result = subprocess.run([str(path / "probe")], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_predicted_place_sound_is_not_captured(self):
        source = (ROOT / "crates/horizon-client/src/game/remote.rs").read_text()
        start = source.index("        // A block we just placed:")
        end = source.index("    /// `Entity.isVehicle` on a client", start)
        branch = source[start:end].rsplit("    }", 1)[0].rstrip()
        fixture = r'''
#![allow(dead_code)]
#[derive(Clone, Debug, PartialEq)]
struct Heard { event: String, at: Option<[f64; 3]>, volume: f32, pitch: f32 }
#[derive(Clone)]
struct Sounds { place: String, volume: f32, pitch: f32 }
struct Facts { sounds: Sounds }
impl Facts {
    fn get(&self, _: u32) -> &Facts { self }
    fn is_air(&self, state: u32) -> bool { state == 0 }
}
struct Resources { facts: Facts }
impl Resources { fn facts(&self) -> &Facts { &self.facts } }
#[derive(Default)]
struct Remote { placing: Option<([i32; 3], u64)> }
struct Audio { played: Vec<Heard>, captured: Vec<Heard> }
impl Audio {
    fn heard(event: &str, at: Option<[f64; 3]>, volume: f32, pitch: f32) -> Heard {
        Heard { event: event.to_owned(), at, volume, pitch }
    }
    // Audio::play: the host captures this for its guests.
    fn play(&mut self, event: &str, at: Option<[f64; 3]>, volume: f32, pitch: f32) {
        let heard = Self::heard(event, at, volume, pitch);
        self.played.push(heard.clone());
        self.captured.push(heard);
    }
    // Audio::play_local: ClientLevel.playLocalSound, heard only here.
    fn play_local(&mut self, event: &str, at: Option<[f64; 3]>, volume: f32, pitch: f32) {
        self.played.push(Self::heard(event, at, volume, pitch));
    }
}
struct Game { remote: Option<Remote>, res: Resources, audio: Audio }
impl Game {
    fn placed(&mut self, pos: [i32; 3], state: u32) {
BRANCH
    }
}
fn main() {
    let mut game = Game {
        remote: Some(Remote { placing: Some(([1, 2, 3], 7)) }),
        res: Resources { facts: Facts { sounds: Sounds {
            place: "minecraft:block.stone.place".into(), volume: 1.0, pitch: 1.0,
        } } },
        audio: Audio { played: Vec::new(), captured: Vec::new() },
    };
    game.placed([1, 2, 3], 5);
    assert_eq!(game.audio.played, vec![Heard {
        event: "minecraft:block.stone.place".into(),
        at: Some([1.5, 2.5, 3.5]), volume: 1.0, pitch: 0.8,
    }]);
    assert!(
        game.audio.captured.is_empty(),
        "the server already plays the place sound for the other players"
    );
    assert_eq!(game.remote.as_ref().and_then(|r| r.placing), None);
}
'''.replace("BRANCH", branch)
        with tempfile.TemporaryDirectory(prefix="place-sound-") as directory:
            path = Path(directory)
            (path / "main.rs").write_text(fixture)
            compiled = subprocess.run(["rustc", "--edition=2024", str(path / "main.rs"), "-o", str(path / "probe")],
                                      capture_output=True, text=True)
            self.assertEqual(compiled.returncode, 0, compiled.stdout + compiled.stderr)
            result = subprocess.run([str(path / "probe")], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_predicted_break_sound_is_not_captured(self):
        source = (ROOT / "crates/horizon-client/src/game/remote.rs").read_text()
        start = source.index("        // Block.playerWillDestroy's destroy event")
        end = source.index("        // The server's block update follows", start)
        branch = source[start:end].rstrip()
        fixture = r'''
#![allow(dead_code)]
#[derive(Clone, Copy)]
struct BlockStateId(u32);
#[derive(Clone, Debug, PartialEq)]
struct Heard { event: String, at: Option<[f64; 3]>, volume: f32, pitch: f32 }
#[derive(Clone)]
struct Sounds { break_sound: String, volume: f32, pitch: f32 }
struct Facts { sounds: Sounds, fire: bool }
impl Facts {
    fn get(&self, _: BlockStateId) -> &Facts { self }
    fn has_class(&self, class: &str) -> bool { class == "BaseFireBlock" && self.fire }
}
struct Resources { facts: Facts }
impl Resources { fn facts(&self) -> &Facts { &self.facts } }
struct Audio { played: Vec<Heard>, captured: Vec<Heard> }
impl Audio {
    fn heard(event: &str, at: Option<[f64; 3]>, volume: f32, pitch: f32) -> Heard {
        Heard { event: event.to_owned(), at, volume, pitch }
    }
    fn play(&mut self, event: &str, at: Option<[f64; 3]>, volume: f32, pitch: f32) {
        let heard = Self::heard(event, at, volume, pitch);
        self.played.push(heard.clone());
        self.captured.push(heard);
    }
    fn play_local(&mut self, event: &str, at: Option<[f64; 3]>, volume: f32, pitch: f32) {
        self.played.push(Self::heard(event, at, volume, pitch));
    }
}
struct Game { res: Resources, audio: Audio, particles: usize }
impl Game {
    fn predicted_break(&mut self, pos: [i32; 3], state: BlockStateId) {
BRANCH
    }
    fn destroy_particles(&mut self, _: [i32; 3], _: BlockStateId) {
        self.particles += 1;
    }
}
fn main() {
    let mut game = Game {
        res: Resources { facts: Facts { fire: false, sounds: Sounds {
            break_sound: "minecraft:block.stone.break".into(), volume: 1.0, pitch: 1.0,
        } } },
        audio: Audio { played: Vec::new(), captured: Vec::new() },
        particles: 0,
    };
    game.predicted_break([1, 2, 3], BlockStateId(5));
    assert_eq!(game.audio.played, vec![Heard {
        event: "minecraft:block.stone.break".into(),
        at: Some([1.5, 2.5, 3.5]), volume: 1.0, pitch: 0.8,
    }]);
    assert!(
        game.audio.captured.is_empty(),
        "the server already plays the destroy event for the breaker and the guests"
    );
    assert_eq!(game.particles, 1);
    game.res.facts.fire = true;
    game.audio.played.clear();
    game.predicted_break([1, 2, 3], BlockStateId(6));
    assert!(game.audio.played.is_empty(), "BaseFireBlock skips the destroy event");
    assert_eq!(game.particles, 1);
}
'''.replace("BRANCH", branch)
        with tempfile.TemporaryDirectory(prefix="break-sound-") as directory:
            path = Path(directory)
            (path / "main.rs").write_text(fixture)
            compiled = subprocess.run(["rustc", "--edition=2024", str(path / "main.rs"), "-o", str(path / "probe")],
                                      capture_output=True, text=True)
            self.assertEqual(compiled.returncode, 0, compiled.stdout + compiled.stderr)
            result = subprocess.run([str(path / "probe")], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_use_item_on_outside_border_fails_before_prediction(self):
        source = (ROOT / "crates/horizon-client/src/game/remote.rs").read_text()
        method = source.index("    fn remote_use_item_on(&mut self, hand: Hand) -> bool {")
        start = source.index("        if let Some(hit) = self.pick() {", method)
        end = source.index("            // ShelfBlock.useItemOn consumes", start)
        branch = source[start:end].rstrip()
        fixture = r'''
#![allow(dead_code)]
#[derive(Clone, Copy)]
struct Hit { pos: [i32; 3] }
#[derive(Clone, Copy)]
struct Border { contains: bool }
impl Border {
    fn contains(&self, _: f64, _: f64) -> bool { self.contains }
}
struct Game { border: Border, hit: Option<Hit> }
impl Game {
    fn pick(&self) -> Option<Hit> { self.hit }
    fn use_item_on(&mut self) -> bool {
BRANCH
        }
        false
    }
}
fn main() {
    let mut game = Game {
        border: Border { contains: false },
        hit: Some(Hit { pos: [6, 64, 0] }),
    };
    assert!(game.use_item_on(), "outside border ends the click before prediction");
    game.border.contains = true;
    assert!(!game.use_item_on(), "an inside target still reaches the use path");
}
'''.replace("BRANCH", branch)
        with tempfile.TemporaryDirectory(prefix="use-border-") as directory:
            path = Path(directory)
            (path / "main.rs").write_text(fixture)
            compiled = subprocess.run(["rustc", "--edition=2024", str(path / "main.rs"), "-o", str(path / "probe")],
                                      capture_output=True, text=True)
            self.assertEqual(compiled.returncode, 0, compiled.stdout + compiled.stderr)
            result = subprocess.run([str(path / "probe")], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)


if __name__ == "__main__":
    unittest.main()
