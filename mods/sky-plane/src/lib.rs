//! Sky Plane: a pink flying platform the player rides. It flies where the player looks; forward opens the throttle,
//! back closes it; modes change the top speed; holding sneak half a second jumps off. A panel shows the speed, the
//! throttle and the mode, and the speed is held back where the world ahead is not loaded yet.
use horizon_mod_sdk::{
    Mod, Registration, camera, export_mod, game, hud, input, net, render,
    render::WorldShape,
    world,
};

/// Game ticks a second.
const TPS: f32 = 20.0;
/// The most the SDK carries the player in one tick (blocks): 1000 blocks a second.
const STEP_MAX: f32 = 50.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlightMode {
    Slow,
    Normal,
    Hover,
}

impl FlightMode {
    pub fn top_speed(self) -> f32 {
        match self {
            Self::Slow => 60.0,
            Self::Normal => 1000.0,
            Self::Hover => 0.0,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Slow => "Медленный (SLOW)",
            Self::Normal => "Обычный (NORMAL)",
            Self::Hover => "Зависание (HOVER)",
        }
    }
    pub fn next(self) -> Self {
        match self {
            Self::Slow => Self::Normal,
            Self::Normal => Self::Hover,
            Self::Hover => Self::Slow,
        }
    }
}

/// The unit vector a Minecraft yaw and pitch (degrees) look along.
pub fn look_dir(yaw: f32, pitch: f32) -> [f32; 3] {
    let (y, p) = (yaw.to_radians(), pitch.to_radians());
    [-y.sin() * p.cos(), -p.sin(), y.cos() * p.cos()]
}

fn norm(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l > 1e-6 { [v[0] / l, v[1] / l, v[2] / l] } else { [0.0, 0.0, 1.0] }
}

/// The speed (blocks a second) the plane approaches this tick, from where it is now towards `target`.
pub fn approach(speed: f32, target: f32) -> f32 {
    let up = 120.0 / TPS + speed * 0.01;
    let down = 250.0 / TPS + speed * 0.02;
    if speed < target { (speed + up).min(target) } else { (speed - down).max(target) }
}

pub struct SkyPlane {
    active: bool,
    mode: FlightMode,
    throttle: f32,
    speed: f32,
    dir: [f32; 3],
    /// Blocks a second the loaded world ahead allows, when it holds the plane back.
    limited: Option<f32>,
    /// The player's feet the last two ticks, and the frame's time since the newer one.
    prev: [f64; 3],
    cur: [f64; 3],
    since_tick: f32,
    asked: [f32; 3],
    /// Ticks left of the climb off the ground when the player gets on.
    takeoff: u8,
    old_perspective: Option<camera::Perspective>,
}

impl SkyPlane {
    fn start(&mut self) {
        let Some(p) = game::get_player() else { return };
        self.active = true;
        self.mode = FlightMode::Normal;
        self.throttle = 0.0;
        self.speed = 0.0;
        self.dir = look_dir(p.yaw, p.pitch);
        self.cur = [p.x, p.y, p.z];
        self.prev = self.cur;
        self.limited = None;
        self.asked = [0.0; 3];
        self.takeoff = 15;
        self.old_perspective = camera::get().map(|c| c.perspective);
        camera::set_perspective(camera::Perspective::ThirdPersonBack);
        world::play_sound("minecraft:item.elytra.flying", None, 0.4, 1.6);
    }

    fn stop(&mut self) {
        if !self.active {
            return;
        }
        self.active = false;
        hud::clear();
        camera::set_perspective(self.old_perspective.take().unwrap_or(camera::Perspective::FirstPerson));
    }

    /// The fastest the plane may fly along `dir` from `at` with the world loaded as it is: it looks a second
    /// ahead at its present speed, and slows to what is loaded, stopping at its edge.
    fn loaded_limit(&self, at: [f64; 3]) -> Option<f32> {
        let reach = self.speed.max(48.0);
        let steps = 12;
        for i in 1..=steps {
            let d = reach * i as f32 / steps as f32;
            let x = at[0] + f64::from(self.dir[0] * d);
            let z = at[2] + f64::from(self.dir[2] * d);
            let y = (at[1] + f64::from(self.dir[1] * d)).clamp(-60.0, 300.0);
            if net::block_id(x.floor() as i32, y.floor() as i32, z.floor() as i32).is_none() {
                let ok = reach * (i - 1) as f32 / steps as f32;
                return Some(ok);
            }
        }
        None
    }

    fn fly(&mut self) {
        let Some(p) = game::get_player() else {
            self.stop();
            return;
        };
        self.prev = self.cur;
        self.cur = [p.x, p.y, p.z];
        self.since_tick = 0.0;
        let d = [0, 1, 2].map(|i| (self.cur[i] - self.prev[i]) as f32);
        let a = self.asked;
        // The ground or a ceiling took the climb or the dive: it skims along instead.
        if a[1].abs() > 0.05 && d[1].abs() < a[1].abs() * 0.3 {
            self.dir = norm([self.dir[0], 0.0, self.dir[2]]);
        }
        // A wall took the move across: the plane stops hard.
        let across_asked = (a[0] * a[0] + a[2] * a[2]).sqrt();
        let across = (d[0] * d[0] + d[2] * d[2]).sqrt();
        let blocked = across_asked > 0.1 && across < across_asked * 0.3;
        if blocked && self.speed > 60.0 {
            if self.speed > 150.0 {
                world::play_sound("minecraft:entity.generic.explode", None, 0.6, 1.4);
                render::shake(0.6, 0.4);
            }
            self.speed *= 0.1;
        }
        // Slow against a wall or a hill: it climbs over.
        if blocked {
            self.takeoff = self.takeoff.max(8);
        }
        if input::action_held("key.forward") {
            self.throttle = (self.throttle + 0.02).min(1.0);
        }
        if input::action_held("key.back") {
            self.throttle = (self.throttle - 0.03).max(0.0);
        }
        // Turns toward the look, slower at speed.
        let mut want = look_dir(p.yaw, p.pitch);
        // On the ground it will not dive into it.
        if game::motion().is_some_and(|m| m.on_ground) && want[1] < 0.0 {
            want = norm([want[0], 0.0, want[2]]);
        }
        let k = (0.35 - self.speed / 4000.0).clamp(0.1, 0.35);
        self.dir = norm([
            self.dir[0] + (want[0] - self.dir[0]) * k,
            self.dir[1] + (want[1] - self.dir[1]) * k,
            self.dir[2] + (want[2] - self.dir[2]) * k,
        ]);
        let mut target = self.throttle * self.mode.top_speed();
        self.limited = self.loaded_limit(self.cur).filter(|&l| l < target);
        if let Some(l) = self.limited {
            target = l;
        }
        self.speed = approach(self.speed, target);
        let step = (self.speed / TPS).min(STEP_MAX);
        // Hover holds the height; a slow plane sinks a little until it has speed.
        let lift = if self.takeoff > 0 {
            self.takeoff -= 1;
            0.25
        } else {
            0.0
        };
        // Climbing off the ground or over something, it does not dive back into it.
        let down = if self.takeoff > 0 { (self.dir[1] * step).max(0.0) } else { self.dir[1] * step };
        let delta = [self.dir[0] * step, down + lift, self.dir[2] * step];
        self.asked = delta;
        let held = world::carry_player(delta[0], delta[1], delta[2], 0.0);
        if !held {
            // Sneak held: the player jumped off.
            self.stop();
            return;
        }
        self.panel();
    }

    fn panel(&self) {
        let line = |text: String, color: u32| hud::Line { text, color };
        let mut lines = vec![
            line(format!("Скорость {:.0} / {:.0} бл/с", self.speed, self.mode.top_speed()), 0xFFFFFF),
            line(format!("Газ {:.0}%", self.throttle * 100.0), 0xBBBBBB),
            line(format!("Режим: {}", self.mode.label()), 0x55FF55),
        ];
        if self.limited.is_some() {
            lines.push(line("Впереди мир не загружен, скорость ограничена".into(), 0xFFAA00));
        }
        hud::set_panel(hud::Corner::TopLeft, &lines);
    }

    fn draw(&self, seconds: f32) {
        let a = f64::from((self.since_tick + seconds) * TPS).clamp(0.0, 1.0);
        let at = [0, 1, 2].map(|i| self.prev[i] + (self.cur[i] - self.prev[i]) * a);
        // The plane of the player's picture, in whole blocks: a row of three pink wool blocks under the player
        // across the flight (the wings), one pink block ahead of it and a red one at the nose. Turned to the
        // nearest of the four directions (the world's boxes do not turn).
        let along_x = self.dir[0].abs() > self.dir[2].abs();
        let ahead = if along_x { self.dir[0].signum() } else { self.dir[2].signum() } as f64;
        // (along, across) in blocks -> world x and z
        let place = |along: f64, across: f64| if along_x { (along * ahead, across) } else { (across, along * ahead) };
        const PINK: (u32, u32, u32) = (0xFFE0829F, 0xFFF08FAF, 0xFFF4A2BD);
        const RED: (u32, u32, u32) = (0xFF93231E, 0xFFA82C26, 0xFFB73932);
        let blocks = [(0.0, -1.0, PINK), (0.0, 0.0, PINK), (0.0, 1.0, PINK), (1.0, 0.0, PINK), (2.0, 0.0, RED)];
        for (along, across, (side, top, fleck)) in blocks {
            let (cx, cz) = place(along, across);
            let (x0, z0) = (at[0] + cx - 0.5, at[2] + cz - 0.5);
            let y1 = at[1] - 0.01;
            let y0 = y1 - 1.0;
            render::world_primitive(WorldShape::FilledBox { min: [x0, y0, z0], max: [x0 + 1.0, y1, z0 + 1.0] , color: side }, false);
            render::world_primitive(
                WorldShape::FilledBox { min: [x0 - 0.002, y1 - 0.02, z0 - 0.002], max: [x0 + 1.002, y1 + 0.002, z0 + 1.002], color: top },
                false,
            );
            // Wool's lighter flecks on the top, the same for every block.
            for (fx, fz) in [(2, 3), (11, 1), (6, 9), (13, 12), (1, 13), (9, 6), (4, 15), (14, 4), (7, 0), (10, 14)] {
                let (fx, fz) = (x0 + f64::from(fx) / 16.0, z0 + f64::from(fz) / 16.0);
                render::world_primitive(
                    WorldShape::FilledBox { min: [fx, y1, fz], max: [fx + 0.0625, y1 + 0.004, fz + 0.0625], color: fleck },
                    false,
                );
            }
        }
        // A trail behind at speed.
        if self.speed > 100.0 {
            let back = [0, 1, 2].map(|i| at[i] - f64::from(self.dir[i]) * 1.5 - if i == 1 { 0.6 } else { 0.0 });
            render::particle("minecraft:cloud", back, [0.0, 0.0, 0.0]);
        }
        camera::set_third_person_distance(6.0 + self.speed / 150.0);
        camera::set_fov(70.0 + (self.speed / 25.0).min(30.0));
    }
}

impl Mod for SkyPlane {
    fn init() -> Result<(Self, Registration), String> {
        input::register_key("plane_toggle", "Самолёт: сесть / слезть", "key.keyboard.p");
        input::register_key("plane_mode", "Самолёт: режим", "key.keyboard.m");
        Ok((
            Self {
                active: false,
                mode: FlightMode::Normal,
                throttle: 0.0,
                speed: 0.0,
                dir: [0.0, 0.0, 1.0],
                limited: None,
                prev: [0.0; 3],
                cur: [0.0; 3],
                since_tick: 0.0,
                asked: [0.0; 3],
                takeoff: 0,
                old_perspective: None,
            },
            Registration::new().command("plane").on_tick().on_frame(),
        ))
    }

    fn tick(&mut self, _tick: u64) {
        for event in input::poll() {
            if let input::Event::KeyDown(name) = event {
                match name.as_str() {
                    "plane_toggle" => {
                        if self.active { self.stop() } else { self.start() }
                    }
                    "plane_mode" if self.active => self.mode = self.mode.next(),
                    _ => {}
                }
            }
        }
        if self.active {
            self.fly();
        }
    }

    fn frame(&mut self, seconds: f32) {
        if self.active {
            self.draw(0.0);
            self.since_tick += seconds;
        }
    }

    fn command(&mut self, name: &str, args: &str) -> Result<Option<String>, String> {
        if name != "plane" {
            return Err("unknown command".into());
        }
        match args.trim() {
            "" => {
                if self.active {
                    self.stop();
                    Ok(Some("Вы слезли с самолёта".into()))
                } else {
                    self.start();
                    Ok(Some("Самолёт: смотрите куда лететь, вперёд - газ, назад - тормоз, /plane mode - режим".into()))
                }
            }
            "mode" if self.active => {
                self.mode = self.mode.next();
                Ok(Some(format!("Режим: {}", self.mode.label())))
            }
            "mode" => Err("Сначала сядьте: /plane".into()),
            _ => Err("/plane - сесть или слезть, /plane mode - сменить режим".into()),
        }
    }
}

export_mod!(SkyPlane);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_where_minecraft_does() {
        let south = look_dir(0.0, 0.0);
        assert!((south[2] - 1.0).abs() < 1e-5);
        let down = look_dir(0.0, 90.0);
        assert!((down[1] + 1.0).abs() < 1e-5);
        let east = look_dir(-90.0, 0.0);
        assert!((east[0] - 1.0).abs() < 1e-5);
    }

    #[test]
    fn reaches_top_speed_and_stops() {
        let mut s = 0.0;
        let mut ticks = 0;
        while s < 1000.0 {
            s = approach(s, 1000.0);
            ticks += 1;
        }
        assert!(ticks < 20 * 15, "{ticks} ticks to full speed");
        while s > 0.0 {
            s = approach(s, 0.0);
        }
        assert_eq!(s, 0.0);
        assert_eq!(FlightMode::Hover.next(), FlightMode::Slow);
    }
}
