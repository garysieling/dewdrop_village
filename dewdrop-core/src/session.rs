//! Session state and the frame loop. `Game` is the authoritative sim:
//! seeded, deterministic, and free of anything drawable. Clients see it
//! through `ui_model()`; tests may use `probe`.

pub mod farm;
pub mod map;
pub mod model;
pub mod npcs;
pub mod probe;
pub mod setup;
pub mod weather;

#[cfg(test)]
pub mod tests;

pub use map::{Exit, Ground, Map, StructKind, Structure};
pub use model::{CropView, NpcView, PlayerView, StructView, UiModel};
pub use npcs::Npc;
pub use weather::{Season, Weather};

use crate::engine::Rng;

/// Sim frames per real second at 1x.
pub const FPS: u32 = 60;
/// Sim frames in one game day. Tunable - a real Stardew day is ~14 min;
/// the slice keeps it short so recordings show day rolls.
pub const DAY_FRAMES: u64 = FPS as u64 * 120;
/// World pixels per map tile.
pub const TILE: i32 = 16;
/// Player speed in tiles per second.
pub const WALK_SPEED: f32 = 4.5;

/// Which way a sprite faces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Up,
    Right,
    Down,
    Left,
}

/// Everything a player can ask the sim to do. `command()` is the only way
/// a client changes the world.
#[derive(Debug, Clone)]
pub enum Command {
    /// Held-direction walk, tiles/sec direction vector (0,0 = stop)
    Walk(f32, f32),
    /// Walk to a map tile point and stop there
    MoveTo(f32, f32),
    /// A map click in screen pixels - the sim converts via the camera the
    /// client passes, so the world model stays screen-agnostic
    ClickMap { mx: i32, my: i32, cam_x: f32, cam_y: f32, zoom: f32 },
    /// Cancel a MoveTo in progress
    CancelApproach,
    /// Say hello to the nearest villager in reach
    Talk,
    /// Work the faced tile: plant empty soil, harvest a ripe crop
    Interact,
    /// Harness/debug only: force the sky (dump-frame --weather, tests).
    /// Never produced by real player input.
    SetWeather(Weather),
    TogglePause,
}

pub struct Player {
    /// Feet position in tile coords
    pub x: f32,
    pub y: f32,
    pub facing: Dir,
    /// Held-walk direction (Walk command)
    pub walk: (f32, f32),
    /// A MoveTo/ClickMap target in tile coords
    pub target: Option<(f32, f32)>,
    pub moving: bool,
}

/// The authoritative world state.
pub struct Game {
    pub seed: u64,
    pub map: Map,
    pub player: Player,
    /// Frames since world start (never resets)
    pub frame: u64,
    /// Frames into the current day
    pub tick_of_day: u64,
    pub day: u64,
    pub speed: u32,
    pub paused: bool,
    /// The village cast on this map
    pub npcs: Vec<npcs::Npc>,
    /// Every line spoken to the player (talk transcripts, day-prefixed)
    pub talk_log: Vec<String>,
    /// Today's sky - rolled at each midnight, Sunny on day 1
    pub weather: Weather,
    /// Money from selling harvests ("earn money", ideas.jpg) - starts
    /// at the design's 2000
    pub gold: u32,
    /// Farm-day happenings ("harvested a crop (+12g)"), day-prefixed
    pub event_log: Vec<String>,
    /// World-gen and event randomness - never OS entropy
    pub rng: Rng,
}

impl Game {
    /// The seeded world: the Map 1 farm. `Game::new` picks a fresh-looking
    /// default seed for interactive play.
    pub fn new_seeded(seed: u64) -> Game {
        setup::new_seeded(seed)
    }

    pub fn new() -> Game {
        Self::new_seeded(1)
    }

    /// One frame. `speed` > 1 fast-forwards the day clock; movement still
    /// runs per call.
    pub fn update(&mut self) {
        if self.paused {
            return;
        }
        self.frame += 1;
        self.tick_of_day += self.speed as u64;
        if self.tick_of_day >= DAY_FRAMES {
            self.tick_of_day -= DAY_FRAMES;
            self.day += 1;
            self.roll_weather();
            self.grow_crops();
        }
        self.step_player();
        npcs::step(self);
    }

    pub fn command(&mut self, cmd: Command) {
        match cmd {
            Command::Walk(dx, dy) => {
                self.player.target = None;
                self.player.walk = (dx, dy);
            }
            Command::MoveTo(x, y) => {
                self.player.target = Some((x, y));
            }
            Command::ClickMap { mx, my, cam_x, cam_y, zoom } => {
                let z = zoom.max(0.05);
                let wx = cam_x + mx as f32 / z;
                let wy = cam_y + my as f32 / z;
                self.player.target = Some((wx / TILE as f32, wy / TILE as f32));
            }
            Command::CancelApproach => {
                self.player.target = None;
                self.player.walk = (0.0, 0.0);
            }
            Command::Talk => self.talk(),
            Command::Interact => self.interact(),
            Command::SetWeather(w) => self.weather = w,
            Command::TogglePause => self.paused = !self.paused,
        }
    }

    /// Say hello to the nearest villager in reach. They answer with a
    /// sheet line; the first talk of each day earns TALK_PTS (the canon
    /// once-a-day rule), and both sides turn to face each other.
    fn talk(&mut self) {
        let (px, py) = (self.player.x, self.player.y);
        let Some(i) = self
            .npcs
            .iter()
            .enumerate()
            .map(|(i, n)| (i, (n.x - px).hypot(n.y - py)))
            .filter(|(_, d)| *d <= npcs::TALK_REACH)
            .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
            .map(|(i, _)| i)
        else {
            return;
        };
        let n = &mut self.npcs[i];
        let line = n.lines[(n.said as usize) % n.lines.len()];
        n.said += 1;
        n.facing = npcs::facing_of(px - n.x, py - n.y);
        if n.talk_pts_day != self.day {
            n.talk_pts_day = self.day;
            n.friendship = (n.friendship + npcs::TALK_PTS).min(npcs::MAX_PTS);
        }
        self.player.facing = npcs::facing_of(n.x - px, n.y - py);
        let name = n.name;
        self.talk_log
            .push(format!("day {} - {}: {}", self.day, name, line));
    }

    fn step_player(&mut self) {
        let mut dir = self.player.walk;
        if let Some((tx, ty)) = self.player.target {
            let (dx, dy) = (tx - self.player.x, ty - self.player.y);
            let dist = (dx * dx + dy * dy).sqrt();
            if dist < 0.15 {
                self.player.target = None;
                dir = (0.0, 0.0);
            } else {
                dir = (dx / dist, dy / dist);
            }
        }
        let len = (dir.0 * dir.0 + dir.1 * dir.1).sqrt();
        if len < 0.01 {
            self.player.moving = false;
            return;
        }
        dir = (dir.0 / len, dir.1 / len);
        self.player.facing = if dir.0.abs() > dir.1.abs() {
            if dir.0 > 0.0 { Dir::Right } else { Dir::Left }
        } else if dir.1 > 0.0 {
            Dir::Down
        } else {
            Dir::Up
        };
        let step = WALK_SPEED / FPS as f32;
        let (ox, oy) = (self.player.x, self.player.y);
        let nx = ox + dir.0 * step;
        let ny = oy + dir.1 * step;
        // axis-separated slide: try x then y so walls slide instead of stick
        if !self.map.blocked_point(nx, oy) {
            self.player.x = nx;
        }
        if !self.map.blocked_point(self.player.x, ny) {
            self.player.y = ny;
        }
        self.player.moving = true;
        if self.player.target.is_some() {
            self.player.walk = (0.0, 0.0);
            // a target we can't make progress toward gets dropped, or the
            // player grinds against a wall forever
            let moved = (self.player.x - ox).abs() + (self.player.y - oy).abs();
            if moved < step * 0.1 {
                self.player.target = None;
                self.player.moving = false;
            }
        }
    }

    /// What a client may draw: the public view of the seat.
    pub fn ui_model(&self) -> UiModel {
        UiModel {
            seed: self.seed,
            day: self.day,
            tick_of_day: self.tick_of_day,
            day_frames: DAY_FRAMES,
            season: self.season(),
            day_of_season: self.day_of_season(),
            weather: self.weather,
            map_w: self.map.w,
            map_h: self.map.h,
            grounds: self.map.grounds.clone(),
            structures: self
                .map
                .structures
                .iter()
                .map(|s| StructView {
                    kind: s.kind,
                    x: s.x,
                    y: s.y,
                    w: s.w,
                    h: s.h,
                })
                .collect(),
            exits: self.map.exits.clone(),
            npcs: self
                .npcs
                .iter()
                .map(|n| NpcView {
                    id: n.id,
                    name: n.name,
                    x: n.x,
                    y: n.y,
                    facing: n.facing,
                    moving: n.moving,
                    stars: n.stars() as u8,
                    strip: n.strip,
                    palette: n.palette,
                })
                .collect(),
            talk_log: self.talk_log.clone(),
            crops: {
                let mut c: Vec<CropView> = self
                    .map
                    .crops
                    .iter()
                    .map(|(&(x, y), &stage)| CropView { x, y, stage })
                    .collect();
                // det map iterates in insertion order - sort so the view
                // is stable regardless of plant order
                c.sort_by_key(|c| (c.x, c.y));
                c
            },
            gold: self.gold,
            event_log: self.event_log.clone(),
            player: PlayerView {
                x: self.player.x,
                y: self.player.y,
                facing: self.player.facing,
                moving: self.player.moving,
            },
            paused: self.paused,
        }
    }

    /// A stable hash of the authoritative state - the determinism test
    /// compares two runs of one seed.
    pub fn state_digest(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let mut mix = |v: u64| {
            h ^= v;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        };
        mix(self.seed);
        mix(self.frame);
        mix(self.day);
        mix(self.tick_of_day);
        mix(self.player.x.to_bits() as u64);
        mix(self.player.y.to_bits() as u64);
        mix(self.player.moving as u64);
        mix(self.weather as u64);
        mix(self.gold as u64);
        for (i, g) in self.map.grounds.iter().enumerate() {
            if i % 37 == 0 {
                mix(i as u64 ^ (*g as u64) << 8);
            }
        }
        mix(self.map.structures.len() as u64);
        for n in &self.npcs {
            mix(n.x.to_bits() as u64);
            mix(n.y.to_bits() as u64);
            mix(n.friendship as u64);
            mix(n.said as u64);
        }
        // sorted so the digest doesn't depend on det-map insertion order
        let mut crops: Vec<(i32, i32, u8)> =
            self.map.crops.iter().map(|(&t, &s)| (t.0, t.1, s)).collect();
        crops.sort();
        for (x, y, s) in crops {
            mix(x as u64);
            mix(y as u64);
            mix(s as u64);
        }
        h
    }
}
