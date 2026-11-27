//! World generation: `Game::new_seeded` builds the farm from the
//! designer's Map 1 (`design/photos/map-1-farm.jpg`): house top-center,
//! chicken coop (human door + chicken door) lower-left, three crop plots
//! on the right, a well, the pet bowl and "supply seed" crate by the
//! house, trees on the top/left edges, scattered rocks, a fence around
//! the lot, and two path exits - south to the village, east to the
//! Meadows. The seed varies the cosmetic scatter (trees, rocks, bushes,
//! grass), never the authored layout.

use super::map::{Exit, Ground, Map, StructKind};
use super::{Dir, Game, Player};
use crate::engine::Rng;

pub const MAP_W: i32 = 48;
pub const MAP_H: i32 = 36;

pub fn new_seeded(seed: u64) -> Game {
    let mut rng = Rng::new(seed);
    let mut map = Map::new(MAP_W, MAP_H);

    // --- the authored layout (from the design sketch) ---

    // House: 9x6 at top-center; door bottom-center at (24, 8)
    map.add(StructKind::House, 20, 3, 9, 6);

    // Chicken coop: 7x5 lower-left; human door south, chicken door east
    map.add(StructKind::Coop, 6, 12, 7, 5);

    // Three 4x4 crop plots on the right (tilled soil, walkable)
    for (px, py) in [(32, 12), (38, 12), (35, 18)] {
        for y in py..py + 4 {
            for x in px..px + 4 {
                map.set_ground(x, y, Ground::Soil);
            }
        }
    }

    // Well near the plots; pet bowl and seed crate by the house door
    map.add(StructKind::Well, 41, 23, 2, 2);
    map.add(StructKind::PetBowl, 18, 9, 1, 1);
    map.add(StructKind::SeedBox, 30, 9, 1, 1);

    // Paths: the door path runs south to the village gate; a branch runs
    // east to the Meadows gate
    for y in 9..34 {
        map.set_ground(24, y, Ground::Path);
    }
    for x in 24..46 {
        map.set_ground(x, 10, Ground::Path);
    }

    // Perimeter fence with gaps where the paths leave
    for x in 2..46 {
        if !(23..=25).contains(&x) {
            map.add(StructKind::Fence, x, 33, 1, 1);
        }
        if !(8..=12).contains(&x) {
            map.add(StructKind::Fence, x, 2, 1, 1);
        }
    }
    for y in 2..34 {
        map.add(StructKind::Fence, 2, y, 1, 1);
        if !(9..=11).contains(&y) {
            map.add(StructKind::Fence, 45, y, 1, 1);
        }
    }

    // Exits: where the paths lead when more maps land. Closed gates stand
    // in them for now - solid, so the farm's edge can't be walked off.
    map.exits.push(Exit { x: 23, y: 33, w: 3, h: 1, label: "to the village" });
    map.exits.push(Exit { x: 45, y: 9, w: 1, h: 3, label: "to the Meadows" });
    for x in 23..=25 {
        map.add(StructKind::Gate, x, 33, 1, 1);
    }
    for y in 9..=11 {
        map.add(StructKind::Gate, 45, y, 1, 1);
    }

    // --- seeded scatter (cosmetic only) ---
    // trees: thick along the top band, sparser down the left edge -
    // never on structures, paths or plots
    for y in 0..2 {
        for x in 0..MAP_W {
            if rng.chance(0.7) && !map.blocked(x, y) && map.ground(x, y) == Ground::Grass {
                map.add(StructKind::Tree, x, y, 1, 1);
            }
        }
    }
    for y in 3..MAP_H {
        for x in 0..2 {
            if rng.chance(0.45) && !map.blocked(x, y) && map.ground(x, y) == Ground::Grass {
                map.add(StructKind::Tree, x, y, 1, 1);
            }
        }
    }
    // rocks + a few bushes on open grass
    for _ in 0..14 {
        let (x, y) = (rng.gen_range(3, MAP_W - 2), rng.gen_range(3, MAP_H - 3));
        if !map.blocked(x, y) && map.ground(x, y) == Ground::Grass {
            map.add(StructKind::Rock, x, y, 1, 1);
        }
    }
    for _ in 0..6 {
        let (x, y) = (rng.gen_range(3, MAP_W - 2), rng.gen_range(3, MAP_H - 3));
        if !map.blocked(x, y) && map.ground(x, y) == Ground::Grass {
            map.add(StructKind::Bush, x, y, 1, 1);
        }
    }

    Game {
        seed,
        map,
        // spawn just outside the house door, facing the farm
        player: Player {
            x: 24.0,
            y: 10.0,
            facing: Dir::Down,
            walk: (0.0, 0.0),
            target: None,
            moving: false,
            running: false,
            cartwheel: 0,
            energy: super::MAX_ENERGY,
            name: String::new(),
            // the design's farmer: straw hat, denim - the picker's default
            look: super::Look { skin: 1, hair: 2, hat: 1, shirt: 0, pants: 0, shoes: 0 },
            // a starter satchel of gifts - Haveir's store comes later
            bag: vec![
                (super::npcs::ItemKind::Flower, 5),
                (super::npcs::ItemKind::Food, 3),
                (super::npcs::ItemKind::Art, 2),
                (super::npcs::ItemKind::Weapon, 1),
                (super::npcs::ItemKind::Doll, 1),
                (super::npcs::ItemKind::Book, 1),
                (super::npcs::ItemKind::Tea, 1),
                (super::npcs::ItemKind::Soda, 1),
                (super::npcs::ItemKind::Trash, 2),
            ],
            held: 0,
        },
        frame: 0,
        tick_of_day: 0,
        day: 1,
        speed: 1,
        paused: false,
        // the starter cast - anchors authored in npcs::cast()
        npcs: super::npcs::cast(),
        talk_log: Vec::new(),
        // day 1 dawns clear - the first rain rolls at the next midnight
        weather: super::weather::Weather::Sunny,
        // the design's starting purse: 2,000 gold (ideas.jpg)
        gold: 2000,
        event_log: Vec::new(),
        flags: crate::engine::det::HashSet::default(),
        rng,
    }
}
