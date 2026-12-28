//! Session state and the frame loop. `Game` is the authoritative sim:
//! seeded, deterministic, and free of anything drawable. Clients see it
//! through `ui_model()`; tests may use `probe`.

pub mod events;
pub mod farm;
pub mod map;
pub mod model;
pub mod npcs;
pub mod probe;
pub mod quest;
pub mod ranch;
pub mod setup;
pub mod shops;
pub mod story;
pub mod weather;

#[cfg(test)]
pub mod tests;

pub use map::{Crop, CropKind, Exit, Ground, Map, StructKind, Structure};
pub use model::{CropView, CritterView, GroundItemView, NpcView, PlayerView, RequestView, StructView, UiModel};
pub use npcs::{ItemKind, Npc};
pub use weather::{Season, Weather};
pub use events::{ChoiceKind, PendingChoice};

use crate::engine::Rng;

/// Sim frames per real second at 1x.
pub const FPS: u32 = 60;
/// Sim frames in one game day. Tunable - a real Stardew day is ~14 min;
/// the slice keeps it short so recordings show day rolls.
pub const DAY_FRAMES: u64 = FPS as u64 * 120;
/// World pixels per map tile.
pub const TILE: i32 = 16;
/// Player speed in tiles per second.
pub const WALK_SPEED: f32 = 5.5;
/// Holding run nearly doubles it.
pub const RUN_SPEED: f32 = 9.0;
/// Riding the horse pet beats even a sprint - the design's fast way
/// to cross the valley.
pub const MOUNT_SPEED: f32 = 14.0;
/// A running cartwheel lasts this many frames (~0.45s) and rolls roughly
/// every few seconds of sustained sprint - pure flourish, no speed bonus.
pub const CARTWHEEL_FRAMES: u8 = 27;
/// Per-frame odds a running step starts a cartwheel.
pub const CARTWHEEL_ODDS: f32 = 1.0 / (FPS as f32 * 5.0);
/// The energy meter tops out here; sleep fills it (the design's spouse
/// kiss adds a bonus once marriage lands).
pub const MAX_ENERGY: u8 = 100;
/// Running drains a point about once a second of sprint.
pub const RUN_DRAIN_FRAMES: u64 = 60;

/// Which way a sprite faces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Up,
    Right,
    Down,
    Left,
}

/// The player's chosen look - opaque indices into the client's option
/// tables (skin tone, hair, hat, shirt, pants, shoes). The sim only
/// stores it; `Command::Customize` sets it from the picker.
#[derive(Debug, Clone, Copy)]
pub struct Look {
    /// 0 = girl (the picker's default), 1 = boy
    pub gender: u8,
    pub skin: u8,
    /// Hair colour index (rainbow is the last entry - multi-strand)
    pub hair: u8,
    /// Hair length: short / medium / long
    pub hair_len: u8,
    /// Curl type: straight / wavy / curls / coils
    pub hair_tex: u8,
    pub hat: u8,
    /// Top style: tee / dress / overalls / tank / skirt
    pub top: u8,
    pub top_color: u8,
    /// none / stripes / dots / hearts
    pub top_pattern: u8,
    /// Bottom style: jeans / shorts / skirt / trousers
    pub bottom: u8,
    pub bottom_color: u8,
    /// Socks: none / white / stripes / polka
    pub socks: u8,
    /// Shoe style: boots / sneakers / sandals / uggs / crocs / slippers
    pub shoe_style: u8,
    /// Shoe colour index into the client's shoe palette
    pub shoe_color: u8,
    pub eyes: u8,
    /// 0 none, 1 parrot, 2 dog, 3 cat, 4 horse - the pet follows you around
    pub pet: u8,
    pub pet_kind: u8,
    /// Game text style: 0 print, 1 bubble, 2 marker - the handwriting
    /// picker the designer asked for
    pub font: u8,
}

impl Default for Look {
    /// The designer's default: a girl in a dress.
    fn default() -> Self {
        Self {
            gender: 0, skin: 1, hair: 0, hair_len: 0, hair_tex: 0, hat: 0,
            top: 1, top_color: 0, top_pattern: 0,
            bottom: 0, bottom_color: 0, socks: 0,
            shoe_style: 0, shoe_color: 0,
            eyes: 0, pet: 0, pet_kind: 0, font: 0,
        }
    }
}

/// How many choices each look slot offers (the picker cycles these).
/// Order: gender, skin, hair, hair length, hair texture, hat, top,
/// top color, pattern, bottom, bottom color, socks, shoe style,
/// shoe color, eyes, pet, pet kind, font.
pub const LOOK_OPTIONS: [u8; 18] = [
    2, 4, 7, 3, 4, 4, 5, 8, 4, 4, 6, 4, 6, 6, 4, 5, 5, 3,
];

/// (slot title, option names) per slot - shared by the two pickers so
/// nobody sees raw numbers. The KIND row's names are per-species; use
/// `PET_KINDS` for slot 12.
pub const LOOK_LABELS: &[(&str, &[&str])] = &[
    ("GENDER", &["GIRL", "BOY"]),
    ("SKIN", &["PALE", "TAN", "BROWN", "DEEP"]),
    ("HAIR", &["BROWN", "BLACK", "BLOND", "RED", "GREEN", "PURPLE", "RAINBOW"]),
    ("HAIR LEN", &["SHORT", "MEDIUM", "LONG"]),
    ("HAIR CURL", &["STRAIGHT", "WAVY", "CURLS", "COILS"]),
    ("HAT", &["NONE", "STRAW", "CAP", "BEANIE"]),
    ("TOP", &["TEE", "DRESS", "OVERALLS", "TANK", "SKIRT"]),
    ("TOP COLOR", &["BLUE", "RED", "GREEN", "GOLD", "PURPLE", "WHITE", "TEAL", "ORANGE"]),
    ("PATTERN", &["NONE", "STRIPES", "DOTS", "HEARTS"]),
    ("BOTTOM", &["JEANS", "SHORTS", "SKIRT", "TROUSERS"]),
    ("BOTTOM COLOR", &["BLUE", "BROWN", "BLACK", "PURPLE", "GREEN", "ROSE"]),
    ("SOCKS", &["NONE", "WHITE", "STRIPES", "POLKA"]),
    ("SHOE STYLE", &["BOOTS", "SNEAKERS", "SANDALS", "UGGS", "CROCS", "SLIPPERS"]),
    ("SHOE COLOR", &["BROWN", "WHITE", "TAN", "RED", "GREEN", "GOLD"]),
    ("EYES", &["BROWN", "BLUE", "GREEN", "HAZEL"]),
    ("PET", &["NONE", "PARROT", "DOG", "CAT", "HORSE"]),
    ("KIND", &["1", "2", "3", "4"]),
    ("FONT", &["PRINT", "BUBBLE", "MARKER"]),
];

/// Pet-kind names per species (index = Look::pet). Dog and cat get real
/// breed choices, per the designer's ask.
pub const PET_KINDS: &[&[&str]] = &[
    &[],
    &["GREEN", "RED", "BLUE", "RAINBOW", "YELLOW"],
    &["LAB", "SPOT", "PUG", "COLLIE", "PIT BULL"],
    &["TABBY", "BLACK", "WHITE", "GINGER", "SIAMESE"],
    &["BAY", "BLACK", "PALOMINO", "GREY", "UNICORN"],
];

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
    /// Offer the held bag item to the nearest villager in reach
    Give,
    /// Cycle which bag slot is held (skips empties)
    CycleItem,
    /// Buy at a storefront: the held item kind at Haveir's, the double
    /// bed at Rin's, an exotic at Nora's open booth
    Buy,
    /// Sell the held stack directly at a shop (Haveir's groceries,
    /// Nora's booth) - answers-selling.jpg's other way to earn
    Sell,
    /// Sprint while held (Shift / a touch Run toggle)
    Run(bool),
    /// Hop on the horse pet for a fast trail ride, or dismount (R)
    Ride,
    /// Set the farmer's name and look - the start-of-game picker
    Customize { name: String, look: Look },
    /// Answer a pending scene (the jealousy confrontation) - 0, 1 or 2
    Choice(usize),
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
    /// Shift-run is on (set by Command::Run)
    pub running: bool,
    /// Riding the horse pet - faster than sprinting, no energy drain
    pub mounted: bool,
    /// Frames left in a running cartwheel flourish, 0 = not cartwheeling
    pub cartwheel: u8,
    /// The energy meter - farm work and sprinting drain it, sleep refills
    pub energy: u8,
    /// From the start-of-game picker
    pub name: String,
    pub look: Look,
    /// The gift satchel: (item, count) slots
    pub bag: Vec<(ItemKind, u16)>,
    /// Which bag slot a Give hands over
    pub held: usize,
    /// Rin's double bed - a marriage requirement (marriage.jpg)
    pub has_bed: bool,
    /// The "supply seed" crate stash: (seed item, count) - a free
    /// deposit/withdraw point by the farmhouse
    pub seed_box: Vec<(ItemKind, u16)>,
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
    /// The farm animals on this map (the coop's hens on the farm)
    pub critters: Vec<npcs::Critter>,
    /// Which world `map`/`npcs` hold ("farm" / "village" / "beach")
    pub loc: &'static str,
    /// Every world but the current one, parked by name - the player
    /// swaps one in when they walk through an open exit.
    pub worlds:
        crate::engine::det::HashMap<&'static str, (Map, Vec<npcs::Npc>, Vec<npcs::Critter>)>,

    /// Every line spoken to the player (talk transcripts, day-prefixed)
    pub talk_log: Vec<String>,
    /// A scripted scene waiting on the player's answer (the jealousy
    /// confrontation) - set by `events`, resolved by `Command::Choice`.
    pub pending_choice: Option<PendingChoice>,
    /// Today's sky - rolled at each midnight, Sunny on day 1
    pub weather: Weather,
    /// Money from selling harvests ("earn money", ideas.jpg) - starts
    /// at the design's 2000
    pub gold: u32,
    /// Farm-day happenings ("harvested a crop (+12g)"), day-prefixed
    pub event_log: Vec<String>,
    /// Fired-once heart-event markers ("haveirs_letter", "room:2", ...)
    pub flags: crate::engine::det::HashSet<String>,
    /// Open postings on the village notice board
    pub requests: Vec<shops::Request>,
    /// The shipping crate's overnight manifest: (item, count) - sells
    /// at midnight for `shops::sell_price` (answers-selling.jpg)
    pub shipments: Vec<(ItemKind, u16)>,
    /// Items lying in the world to pick up (eggs, future forage) -
    /// each tagged with the world it was found in
    pub ground_items: Vec<ranch::GroundItem>,
    /// Bia's coop upgrade bought (1,000 gold + 400 wood, once)
    pub coop_upgraded: bool,
    /// First-day quest: villager ids already chatted with
    pub quest_talked: crate::engine::det::HashSet<u8>,
    /// The meet-everyone quest completed
    pub quest_done: bool,
    /// Bia's letter is sitting in the mailbox unread
    pub barn_letter: bool,
    /// The barn offer is live - the marked plot can be built on
    pub barn_offer: bool,
    /// The storage barn stands on the farm
    pub barn_built: bool,
    /// What the barn stores: (item, count) - deposit held stack, or
    /// withdraw everything empty-handed
    pub barn_storage: Vec<(ItemKind, u16)>,
    /// World-gen and event randomness - never OS entropy
    pub rng: Rng,
    /// Overworld spots for villagers currently inside a home interior -
    /// restored when they walk back out with the player.
    pub home_anchors: crate::engine::det::HashMap<u8, (f32, f32)>,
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
            self.roll_midnight();
        }
        self.step_player();
        ranch::collect_drops(self);
        npcs::step(self);
        npcs::step_critters(self);
        story::check(self);
        self.check_exit();
    }

    /// Everything a midnight does, whether the clock or a bed ran it:
    /// the day ticks over, weather re-rolls, crops grow or wither,
    /// shipments settle, the ranch/quest/story days pass, and the
    /// energy meter fills (a spouse's kiss tops it up later).
    fn roll_midnight(&mut self) {
        self.day += 1;
        self.roll_weather();
        let withered = self.grow_crops();
        if withered > 0 {
            self.event_log.push(format!(
                "day {} - {} crop{} withered without water",
                self.day,
                withered,
                if withered == 1 { "" } else { "s" }
            ));
        }
        shops::settle_shipments(self);
        ranch::day_roll(self);
        quest::day_roll(self);
        story::day_roll(self);
        self.player.energy = MAX_ENERGY;
    }

    /// Sleep in a bed (Stardew-style): skip to tomorrow morning - the
    /// same midnight roll the clock runs, then the hands land on 7am.
    pub fn sleep(&mut self) {
        self.roll_midnight();
        // one game hour is DAY_FRAMES / 24 ticks; wake at 7am
        self.tick_of_day = DAY_FRAMES / 24 * 7;
        self.event_log
            .push(format!("day {} - slept until morning", self.day));
    }

    /// Standing on an open exit swaps worlds: the current map + cast go
    /// into `away`, the other world comes back, and the player lands at
    /// the exit's entry point.
    fn check_exit(&mut self) {
        let (px, py) = (self.player.x as i32, self.player.y as i32);
        let Some(e) = self
            .map
            .exits
            .iter()
            .find(|e| {
                !e.to.is_empty()
                    && px >= e.x
                    && px < e.x + e.w
                    && py >= e.y
                    && py < e.y + e.h
            })
            .cloned()
        else {
            return;
        };
        // house doors: yours is always open; a villager's needs their
        // 3-star room invite, per the design's heart events
        if e.to != "home:farm"
            && e.to.starts_with("home:")
            && !self.home_invited(e.to)
        {
            let msg = format!("{} - \"It's locked. We're not that close yet.\"", e.label);
            if self.talk_log.last() != Some(&msg) {
                self.talk_log.push(msg);
            }
            return;
        }
        let Some((map, mut npcs, mut critters)) = self.worlds.remove(e.to) else {
            return;
        };
        let old_loc = self.loc;
        // a home's occupants walk in with you; when you leave they take
        // their old spots back in the overworld
        if let Some(ids) = npcs::interior_occupants(e.to) {
            for &(id, ax, ay) in ids {
                if let Some(p) = self.npcs.iter().position(|n| n.id == id) {
                    let mut n = self.npcs.remove(p);
                    self.home_anchors.insert(id, (n.ax, n.ay));
                    n.ax = ax;
                    n.ay = ay;
                    n.x = ax;
                    n.y = ay;
                    n.target = None;
                    n.path.clear();
                    npcs.push(n);
                }
            }
        }
        if let Some(ids) = npcs::interior_occupants(old_loc) {
            for &(id, _, _) in ids {
                if let Some(p) = self.npcs.iter().position(|n| n.id == id) {
                    let mut n = self.npcs.remove(p);
                    if let Some(&(ax, ay)) = self.home_anchors.get(&id) {
                        n.ax = ax;
                        n.ay = ay;
                    }
                    n.x = n.ax;
                    n.y = n.ay;
                    n.target = None;
                    n.path.clear();
                    npcs.push(n);
                }
            }
        }
        // wide exits carry your lateral position across - walking off the
        // left half of an edge lands you on the left half of the next map
        let (lx, ly) = if e.w > 4 {
            (self.player.x.clamp(2.5, map.w as f32 - 2.5), e.ey)
        } else if e.h > 4 {
            (e.ex, self.player.y.clamp(2.5, map.h as f32 - 2.5))
        } else {
            (e.ex, e.ey)
        };
        // pets follow their person across every world, landing at heel
        let mut stay = Vec::new();
        for c in std::mem::take(&mut self.critters) {
            // pets follow their person; a stray stays behind on the farm
            if c.kind != 0 && !c.stray {
                let mut c = c;
                c.x = lx + 1.0;
                c.y = ly + 0.5;
                critters.push(c);
            } else {
                stay.push(c);
            }
        }
        self.critters = stay;
        let old_map = std::mem::replace(&mut self.map, map);
        let old_npcs = std::mem::replace(&mut self.npcs, npcs);
        let old_critters = std::mem::replace(&mut self.critters, critters);
        self.loc = e.to;
        self.worlds.insert(old_loc, (old_map, old_npcs, old_critters));
        self.player.x = lx;
        self.player.y = ly;
        self.player.target = None;
        self.player.walk = (0.0, 0.0);
        self.event_log.push(format!("day {} - {}", self.day, e.label));
    }

    /// Has anyone who lives here offered their 3-star room invite?
    /// Checks the whole cast, wherever they're parked.
    fn home_invited(&self, key: &str) -> bool {
        let Some(ids) = npcs::interior_occupants(key) else {
            return false;
        };
        self.npcs
            .iter()
            .chain(self.worlds.values().flat_map(|w| w.1.iter()))
            .filter(|n| ids.iter().any(|&(id, _, _)| id == n.id))
            .any(|n| n.friendship >= 300 || n.room_ok || n.married)
    }

    /// The picker's pet: a follower critter (kind > 0), or none. Respawned
    /// on each Customize so cycling the pet rows swaps the animal live.
    fn spawn_pet(&mut self) {
        self.player.mounted = false;
        self.critters.retain(|c| c.kind == 0);
        let look = &self.player.look;
        if look.pet != 0 {
            self.critters.push(npcs::Critter::pet(
                look.pet,
                look.pet_kind,
                self.player.x - 1.0,
                self.player.y + 1.0,
            ));
        }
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
            Command::Give => npcs::give(self),
            Command::CycleItem => npcs::cycle_item(self),
            Command::Buy => shops::buy(self),
            Command::Sell => shops::sell(self),
            Command::Run(on) => self.player.running = on,
            Command::Ride => ranch::ride(self),
            Command::Customize { name, look } => {
                self.player.name = name;
                self.player.look = look;
                self.spawn_pet();
            }
            Command::Choice(pick) => events::resolve_choice(self, pick),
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
            .filter(|(i, d)| *d <= npcs::TALK_REACH && self.npcs[*i].active(self.weather))
            .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
            .map(|(i, _)| i)
        else {
            return;
        };
        let (name, said, stars_before, kissed) = {
            let n = &mut self.npcs[i];
            let stars_before = n.stars();
            n.said += 1;
            let said = n.said;
            n.facing = npcs::facing_of(px - n.x, py - n.y);
            // the design's kiss: the first chat each day with your partner
            // restores a little energy - engaged (10+ stars while dating)
            // counts, dating-only does not (answers-stars-marry.jpg)
            let kissed = (n.married || n.engaged()) && n.talk_pts_day != self.day;
            if n.talk_pts_day != self.day {
                n.talk_pts_day = self.day;
                n.friendship = (n.friendship + npcs::TALK_PTS).min(npcs::MAX_PTS);
            }
            self.player.facing = npcs::facing_of(n.x - px, n.y - py);
            (n.name, said, stars_before, kissed)
        };
        // context-keyed line: milestone, held item, rain, time of day,
        // else the sheet lines round-robin
        let mut line = {
            let n = &self.npcs[i];
            npcs::talk_line(self, n, said, stars_before)
        };
        let npc_id = self.npcs[i].id;
        // scripted reveals replace the sheet line: the Wizard slips if
        // you know the twins well, and each twin reacts once it's out
        if npc_id == 15 {
            if let Some(l) = events::wizard_secret(self) {
                line = l;
            }
        } else if npc_id == 1 || npc_id == 2 {
            if let Some(l) = events::twin_secret(self, npc_id) {
                line = l;
            }
        }
        self.talk_log
            .push(format!("day {} - {}: {}", self.day, name, line));
        if kissed {
            self.player.energy = (self.player.energy + 10).min(MAX_ENERGY);
            self.talk_log
                .push(format!("day {} - a kiss from your partner (+10 energy)", self.day));
        }
        events::check(self);
        quest::note_talk(self, npc_id);
    }

    /// Is this world point solid for the player? The map's own blockers
    /// plus Nora's cart while it's in town (it isn't a baked structure,
    /// so it only blocks during booth hours).
    fn walk_blocked(&self, x: f32, y: f32) -> bool {
        if self.map.blocked_point(x, y) {
            return true;
        }
        if shops::booth_here(self) {
            let (bx, by, bw, bh) = shops::BOOTH_RECT;
            let tx = x.floor() as i32;
            let ty = y.floor() as i32;
            if tx >= bx && tx < bx + bw && ty >= by && ty < by + bh {
                return true;
            }
        }
        false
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
        // running costs energy; an exhausted farmer can't sprint
        if self.player.energy == 0 {
            self.player.running = false;
        }
        let speed = if self.player.mounted {
            MOUNT_SPEED
        } else if self.player.running {
            RUN_SPEED
        } else {
            WALK_SPEED
        };
        if self.player.running && self.frame % RUN_DRAIN_FRAMES == 0 {
            self.player.energy = self.player.energy.saturating_sub(1);
        }
        // a running stride sometimes turns into a cartwheel
        if self.player.cartwheel > 0 {
            self.player.cartwheel -= 1;
        } else if self.player.running && !self.player.mounted && self.rng.chance(CARTWHEEL_ODDS) {
            self.player.cartwheel = CARTWHEEL_FRAMES;
        }
        let step = speed / FPS as f32;
        let (ox, oy) = (self.player.x, self.player.y);
        let nx = ox + dir.0 * step;
        let ny = oy + dir.1 * step;
        // axis-separated slide: try x then y so walls slide instead of stick
        if !self.walk_blocked(nx, oy) {
            self.player.x = nx;
        }
        if !self.walk_blocked(self.player.x, ny) {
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

    /// A married villager moves onto the farm - they live at the
    /// farmhouse now, anchored on the door path. If the proposal
    /// happened off-farm they're pulled into the farm's parked cast.
    pub fn adopt_spouse(&mut self, i: usize) {
        let n = &mut self.npcs[i];
        n.ax = 24.0;
        n.ay = 10.5;
        n.target = None;
        n.path.clear();
        if self.loc == "farm" {
            return;
        }
        let n = self.npcs.remove(i);
        if let Some((_, cast, _)) = self.worlds.get_mut("farm") {
            cast.push(n);
        }
    }

    /// What a client may draw: the public view of the seat.
    pub fn ui_model(&self) -> UiModel {
        UiModel {
            seed: self.seed,
            loc: self.loc,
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
                .filter(|n| n.active(self.weather))
                .map(|n| NpcView {
                    id: n.id,
                    name: n.name,
                    x: n.x,
                    y: n.y,
                    facing: n.facing,
                    moving: n.moving,
                    stars: n.stars() as u8,
                    dating: n.dating,
                    engaged: n.engaged(),
                    married: n.married,
                    strip: n.strip,
                    palette: n.palette,
                })
                .collect(),
            critters: self
                .critters
                .iter()
                .map(|c| CritterView {
                    x: c.x,
                    y: c.y,
                    facing: c.facing,
                    moving: c.moving,
                    kind: c.kind,
                    variant: c.variant,
                    grown: c.grown(),
                    hearts: c.hearts,
                    fed: c.fed_day == self.day,
                    name: c.name.clone(),
                    pet_fx: c.pet_fx,
                    stray: c.stray,
                })
                .collect(),
            ground_items: self
                .ground_items
                .iter()
                .filter(|d| d.loc == self.loc)
                .map(|d| model::GroundItemView {
                    x: d.x,
                    y: d.y,
                    kind: d.item,
                })
                .collect(),
            talk_log: self.talk_log.clone(),
            pending_choice: self.pending_choice.as_ref().map(|c| {
                (c.prompt.clone(), c.options.iter().map(|s| s.to_string()).collect())
            }),
            crops: {
                let mut c: Vec<CropView> = self
                    .map
                    .crops
                    .iter()
                    .map(|(&(x, y), c)| CropView {
                        x,
                        y,
                        stage: c.stage,
                        kind: c.kind,
                        watered: c.watered,
                    })
                    .collect();
                // det map iterates in insertion order - sort so the view
                // is stable regardless of plant order
                c.sort_by_key(|c| (c.x, c.y));
                c
            },
            gold: self.gold,
            event_log: self.event_log.clone(),
            booth_open: shops::booth_here(self),
            barn_site: self.barn_offer
                && !self.barn_built
                && self.loc == "farm",
            barn_offer: self.barn_offer,
            letter_waiting: self.barn_letter,
            coop_upgraded: self.coop_upgraded,
            shipments: self.shipments.clone(),
            barn_storage: self.barn_storage.clone(),
            requests: self
                .requests
                .iter()
                .map(|r| model::RequestView {
                    npc: r.npc,
                    item: r.item,
                    reward: r.reward,
                    done: r.done,
                })
                .collect(),
            locked_doors: self
                .map
                .exits
                .iter()
                .filter(|e| {
                    e.to.starts_with("home:")
                        && e.to != "home:farm"
                        && !self.home_invited(e.to)
                })
                .map(|e| e.to)
                .collect(),
            hint: self.interact_hint(),
            player: PlayerView {
                x: self.player.x,
                y: self.player.y,
                facing: self.player.facing,
                moving: self.player.moving,
                running: self.player.running,
                mounted: self.player.mounted,
                cartwheel: self.player.cartwheel,
                energy: self.player.energy,
                name: self.player.name.clone(),
                look: self.player.look,
                bag: self.player.bag.clone(),
                seed_box: self.player.seed_box.clone(),
                held: self.player.held,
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
        mix(self.flags.len() as u64);
        mix(self.player.has_bed as u64);
        for r in &self.requests {
            mix(r.done as u64);
        }
        mix(self.loc.len() as u64);
        mix(self.worlds.len() as u64);
        mix(self.critters.len() as u64);
        mix(self.player.held as u64);
        mix(self.player.running as u64);
        mix(self.player.mounted as u64);
        mix(self.player.cartwheel as u64);
        mix(self.player.energy as u64);
        for b in [
            self.player.look.gender, self.player.look.skin, self.player.look.hair,
            self.player.look.hair_len, self.player.look.hair_tex,
            self.player.look.hat, self.player.look.top, self.player.look.top_color,
            self.player.look.top_pattern, self.player.look.bottom,
            self.player.look.bottom_color, self.player.look.socks,
            self.player.look.shoe_style, self.player.look.shoe_color,
            self.player.look.eyes, self.player.look.pet, self.player.look.pet_kind,
            self.player.look.font,
        ] {
            mix(b as u64);
        }
        for &(item, count) in &self.player.bag {
            mix(item as u64);
            mix(count as u64);
        }
        for &(item, count) in &self.player.seed_box {
            mix(item as u64);
            mix(count as u64 | 0x100);
        }
        for &(item, count) in &self.shipments {
            mix(item as u64);
            mix(count as u64 | 0x200);
        }
        mix(self.coop_upgraded as u64);
        mix(self.quest_done as u64);
        mix(self.barn_letter as u64);
        mix(self.barn_offer as u64);
        mix(self.barn_built as u64);
        for &(item, count) in &self.barn_storage {
            mix(item as u64);
            mix(count as u64 | 0x600);
        }
        let mut talked: Vec<u8> = self.quest_talked.iter().copied().collect();
        talked.sort();
        for id in talked {
            mix(id as u64 | 0x700);
        }
        let mut drops: Vec<(u64, u64, u64)> = self
            .ground_items
            .iter()
            .map(|d| (d.x.to_bits() as u64, d.y.to_bits() as u64, d.item as u64))
            .collect();
        drops.sort();
        for (x, y, k) in drops {
            mix(x);
            mix(y);
            mix(k | 0x300);
        }
        // the current map's respawn table - parked maps keep theirs
        let mut regrow: Vec<(i32, i32, u64, u64)> = self
            .map
            .regrow
            .iter()
            .map(|(&t, &(d, k))| (t.0, t.1, d, k as u64))
            .collect();
        regrow.sort();
        for (x, y, d, k) in regrow {
            mix(x as u64);
            mix(y as u64);
            mix(d | 0x400);
            mix(k | 0x500);
        }
        for c in &self.critters {
            mix(c.kind as u64);
            mix(c.variant as u64);
            mix(c.age_days);
            mix(c.mood as u64);
            mix(c.petted_day);
            mix(c.stray as u64);
            mix(c.hearts as u64);
            mix(c.fed_day);
            mix(c.pet_fx as u64);
            for &b in c.name.as_bytes() {
                mix(b as u64);
            }
            mix(0x500);
        }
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
            mix(n.gifts_week);
            mix(n.gifts_used as u64);
            mix(n.dating as u64);
            mix(n.room_ok as u64);
        }
        // sorted so the digest doesn't depend on det-map insertion order
        let mut crops: Vec<(i32, i32, Crop)> = self.map.crops.iter().map(|(&t, &c)| (t.0, t.1, c)).collect();
        crops.sort_by_key(|&(x, y, _)| (x, y));
        for (x, y, c) in crops {
            mix(x as u64);
            mix(y as u64);
            mix(c.kind as u64);
            mix(c.stage as u64);
            mix(c.watered as u64);
        }
        h
    }
}
