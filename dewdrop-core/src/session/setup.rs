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
    // the overnight shipping crate, beside the seed box by the door path
    map.add(StructKind::ShipBox, 33, 9, 1, 1);
    // the mailbox by the farmhouse's west wall - Bia's letters land here
    super::quest::place_mailbox(&mut map);

    // Paths: the door path runs south to the village gate; a branch runs
    // east to the Meadows gate
    for y in 9..34 {
        map.set_ground(24, y, Ground::Path);
    }
    for x in 24..46 {
        map.set_ground(x, 10, Ground::Path);
    }

    // Perimeter fence on the dead edges only - the south edge leads to
    // the village, the east edge to the Meadows, and a west gate (rows
    // 17-19) to Mary's Farm, so those stay open
    for x in 2..46 {
        map.add(StructKind::Fence, x, 2, 1, 1);
    }
    for y in 2..34 {
        if !(17..20).contains(&y) {
            map.add(StructKind::Fence, 2, y, 1, 1);
        }
    }
    // the west gate path - kept off Grass so scatter never blocks it
    for y in 17..20 {
        for x in 2..7 {
            map.set_ground(x, y, Ground::Path);
        }
    }

    // Exits: the whole south edge walks to the village, the whole east
    // edge to the Meadows (wide exits land you at the matching edge),
    // and the farmhouse door goes inside.
    map.exits.push(Exit {
        x: 2, y: 33, w: 44, h: 1, label: "to the village",
        to: "village", ex: 24.0, ey: 2.0,
    });
    map.exits.push(Exit {
        x: 45, y: 2, w: 1, h: 32, label: "to the Meadows",
        to: "meadows", ex: 3.5, ey: 16.0,
    });
    map.exits.push(Exit {
        x: 24, y: 9, w: 1, h: 1, label: "your house",
        to: "home:farm", ex: 5.5, ey: 6.5,
    });
    // the west gate to Mary's Farm - the neighbor's place with the
    // fishing lake (answers-maps-meadows.jpg's map list)
    map.exits.push(Exit {
        x: 2, y: 17, w: 1, h: 3, label: "to Mary's Farm",
        to: "marys_farm", ex: 41.0, ey: 18.0,
    });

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

    // the fence line is the boundary: everything outside it (the tree
    // ring the scatter just filled) is scenery you can't walk on. Set
    // after the scatter so the trees still spawn out there.
    map.bounds = (2, 2, 46, 34);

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
            mounted: false,
            cartwheel: 0,
            energy: super::MAX_ENERGY,
            name: String::new(),
            // the design's farmer: straw hat, denim - the picker's default
            look: super::Look { hat: 1, ..super::Look::default() },
            // a starter satchel of gifts - Haveir's shop sells restocks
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
                // the farmer's gift: five parsnip seeds (farming pages)
                (super::npcs::ItemKind::ParsnipSeed, 5),
            ],
            held: 0,
            has_bed: false,
            seed_box: Vec::new(),
        },
        ground_items: Vec::new(),
        coop_upgraded: false,
        quest_talked: crate::engine::det::HashSet::default(),
        quest_done: false,
        barn_letter: false,
        barn_offer: false,
        barn_built: false,
        barn_storage: Vec::new(),
        frame: 0,
        tick_of_day: 0,
        day: 1,
        speed: 1,
        paused: false,
        // the starter cast - anchors authored in npcs::cast()
        npcs: super::npcs::cast(),
        talk_log: Vec::new(),
        pending_choice: None,
        // day 1 dawns clear - the first rain rolls at the next midnight
        weather: super::weather::Weather::Sunny,
        // the design's starting purse: 2,000 gold (ideas.jpg)
        gold: 2000,
        event_log: Vec::new(),
        flags: crate::engine::det::HashSet::default(),
        requests: super::shops::requests(),
        shipments: Vec::new(),
        // the village waits through the south gate with its own cast
        loc: "farm",
        worlds: {
            let mut w = crate::engine::det::HashMap::default();
            w.insert("village", (village_map(), super::npcs::village_cast(), Vec::new()));
            w.insert("beach", (beach_map(), super::npcs::beach_cast(), Vec::new()));
            w.insert("meadows", (meadows_map(), super::npcs::meadows_cast(), Vec::new()));
            w.insert("marys_farm", (
                marys_farm_map(),
                super::npcs::marys_farm_cast(),
                super::npcs::marys_farm_critters(),
            ));
            // Mary's house - Ria and Raina's room, same invite rule.
            // The back-door landing sits one row below the door exit
            // (on the lane) so leaving can't re-trigger it
            w.insert("home:mary", (interior_map("marys_farm", 21.5, 10.5, 4, false), Vec::new(), Vec::new()));
            // house interiors: your farmhouse (always open), the Wizard's
            // hut, and the six village homes (locked until a resident's
            // 3-star invite). Village home N lands back at its own door.
            // the two shops are enterable too (#55): same stock as the
            // street-facing counter, traded from inside at the counter
            w.insert("shop:haveir", (store_map("village", 15.5, 14.5, 0), Vec::new(), Vec::new()));
            w.insert("shop:rin", (store_map("village", 31.5, 14.5, 1), Vec::new(), Vec::new()));
            w.insert("home:farm", (interior_map("farm", 24.5, 10.5, 0, true), Vec::new(), Vec::new()));
            w.insert("home:wiz", (interior_map("meadows", 13.5, 19.0, 1, false), Vec::new(), Vec::new()));
            for (i, &(hx, hy)) in VILLAGE_HOUSES.iter().enumerate() {
                let key: &'static str = match i {
                    0 => "home:0", 1 => "home:1", 2 => "home:2",
                    3 => "home:3", 4 => "home:4", _ => "home:5",
                };
                // back-row houses (y=29) land beside the door on the
                // last walkable row - hy+6 would be past the bounds
                let (ex, ey) = if hy >= 28 {
                    (hx as f32 + 1.5, hy as f32 + 5.0)
                } else {
                    (hx as f32 + 3.0, hy as f32 + 6.0)
                };
                w.insert(key, (
                    interior_map("village", ex, ey, i as u8, false),
                    Vec::new(),
                    Vec::new(),
                ));
            }
            w
        },
        critters: super::npcs::farm_critters(),
        rng,
        home_anchors: crate::engine::det::HashMap::default(),
    }
}

/// The six village homes - shared between the map builder and the
/// interior world keys (`home:0`..`home:5`).
pub const VILLAGE_HOUSES: &[(i32, i32)] =
    &[(8, 21), (16, 21), (30, 21), (38, 21), (10, 29), (34, 29)];

/// A 12x9 room: plank floor, wall border, door gap at the bottom middle.
/// `decor` varies the furniture layout a little; `farm` adds the spot
/// where Rin's double bed appears once bought.
fn interior_map(back: &'static str, ex: f32, ey: f32, decor: u8, farm: bool) -> Map {
    let mut map = Map::new(12, 9);
    for y in 0..9 {
        for x in 0..12 {
            map.set_ground(x, y, Ground::Wood);
        }
    }
    for x in 0..12 {
        map.add(StructKind::Fence, x, 0, 1, 1);
        if !(5..=6).contains(&x) {
            map.add(StructKind::Fence, x, 8, 1, 1);
        }
    }
    for y in 1..8 {
        map.add(StructKind::Fence, 0, y, 1, 1);
        map.add(StructKind::Fence, 11, y, 1, 1);
    }
    // furniture: seed chests and decorations - no rocks or bushes
    // indoors (#54); `decor` shuffles the layout per house
    let dx = (decor % 3) as i32;
    map.add(StructKind::SeedBox, 2 + dx, 2, 1, 1);
    map.add(StructKind::SeedBox, 8 - dx, 2, 1, 1);
    // table / plant / lamp spots, kept clear of the door lane (x5-6)
    let spots: &[(i32, i32)] = match decor % 4 {
        0 => &[(2, 5), (9, 6), (4, 6)],
        1 => &[(3, 3), (8, 5), (10, 6)],
        2 => &[(2, 3), (9, 5), (5, 4)],
        _ => &[(4, 5), (7, 3), (10, 4)],
    };
    for &(sx, sy) in spots {
        map.add(StructKind::Decor, sx, sy, 1, 1);
    }
    if farm {
        // your own bed - Rin's double is bought for marriage, but the
        // flag tracks that; the room always has a bed to sleep in.
        // Lower row so it clears the seed chests on the north wall.
        map.add(StructKind::Bed, 8, 4, 3, 2);
    }
    map.exits.push(Exit {
        x: 5, y: 8, w: 2, h: 1, label: "outside",
        to: back, ex, ey,
    });
    map
}

/// A shop interior (#55): plank floor, the trading counter along the
/// north wall, shelf decor either side, door gap at the bottom.
/// `shop_at` reads the counter as the stock this store sells; `variant`
/// shifts the decor so the two stores don't look identical inside.
fn store_map(back: &'static str, ex: f32, ey: f32, variant: u8) -> Map {
    let mut map = Map::new(12, 9);
    for y in 0..9 {
        for x in 0..12 {
            map.set_ground(x, y, Ground::Wood);
        }
    }
    for x in 0..12 {
        map.add(StructKind::Fence, x, 0, 1, 1);
        if !(5..=6).contains(&x) {
            map.add(StructKind::Fence, x, 8, 1, 1);
        }
    }
    for y in 1..8 {
        map.add(StructKind::Fence, 0, y, 1, 1);
        map.add(StructKind::Fence, 11, y, 1, 1);
    }
    map.add(StructKind::Counter, 4, 2, 4, 1);
    let spots: &[(i32, i32)] = if variant == 0 {
        &[(2, 3), (9, 3), (2, 5), (9, 5)]
    } else {
        &[(2, 4), (9, 4), (3, 6), (8, 6)]
    };
    for &(sx, sy) in spots {
        map.add(StructKind::Decor, sx, sy, 1, 1);
    }
    map.exits.push(Exit {
        x: 5, y: 8, w: 2, h: 1, label: "outside",
        to: back, ex, ey,
    });
    map
}

/// The village at the end of the south path (#14): a main street down
/// the middle, Haveir's grocery and Rin's furniture on it, houses for
/// the cast, the notice board, and the plaza the kids orbit.
fn village_map() -> Map {
    let mut map = Map::new(MAP_W, MAP_H);

    // main street runs south from the farm gate; a cross street at the
    // plaza
    for y in 1..34 {
        map.set_ground(23, y, Ground::Path);
        map.set_ground(24, y, Ground::Path);
    }
    for x in 6..42 {
        map.set_ground(x, 17, Ground::Path);
    }

    // shops face the street: Haveir's grocery west, Rin's furniture east
    map.add(StructKind::Shop, 12, 8, 8, 5);
    map.add(StructKind::Furniture, 28, 8, 8, 5);
    // villager houses along the cross street + a back row; each door
    // goes inside once a resident has invited you (3 stars)
    // house names double as door labels - the view draws them over
    // each door and the locked-door message names the household
    const HOUSE_NAMES: [&str; 6] = [
        "OLIVIA & NORA", "JACKSON", "JOSH",
        "ADRIAN & AUSTIN", "NINA", "CARLEE & VIVIAN",
    ];
    for (i, &(x, y)) in VILLAGE_HOUSES.iter().enumerate() {
        map.add(StructKind::VillageHouse, x, y, 6, 5);
        let key: &'static str = match i {
            0 => "home:0", 1 => "home:1", 2 => "home:2",
            3 => "home:3", 4 => "home:4", _ => "home:5",
        };
        map.exits.push(Exit {
            x: x + 2, y: y + 5, w: 2, h: 1, label: HOUSE_NAMES[i],
            to: key, ex: 5.5, ey: 6.5,
        });
    }
    // the two storefronts have doors onto their sales floors (#55) -
    // the counter inside trades the same stock as the facade outside
    map.exits.push(Exit {
        x: 15, y: 13, w: 2, h: 1, label: "Haveir's",
        to: "shop:haveir", ex: 5.5, ey: 6.5,
    });
    map.exits.push(Exit {
        x: 31, y: 13, w: 2, h: 1, label: "Rin's",
        to: "shop:rin", ex: 5.5, ey: 6.5,
    });
    // the notice board on the plaza's east edge (ideas.jpg's requests)
    map.add(StructKind::NoticeBoard, 26, 15, 2, 2);

    // the south edge is a fenced boundary with the back-row doors in
    // it: the last walkable row (34) runs the whole width so you can
    // reach every doorstep, and a fence on row 35 (past the bounds)
    // draws the wall. The west edge gets the same treatment on col 1.
    for x in 0..MAP_W {
        map.add(StructKind::Fence, x, 35, 1, 1);
    }
    for y in 1..35 {
        map.add(StructKind::Fence, 1, y, 1, 1);
    }

    // exits: the whole north edge walks to the farm, the whole east edge
    // to the beach (the corner tiles go to the farm - the north exit is
    // listed first)
    map.exits.push(Exit {
        x: 2, y: 1, w: 44, h: 1, label: "to the farm",
        to: "farm", ex: 24.0, ey: 31.5,
    });
    map.exits.push(Exit {
        x: 45, y: 1, w: 1, h: 34, label: "to the beach",
        to: "beach", ex: 3.5, ey: 16.0,
    });
    // the playable rect: row 0 and the outer columns are scenery,
    // row 35 is the fence line
    map.bounds = (2, 1, 46, 35);
    map
}

/// The beach (marriage.jpg): grass approach from the village gate, a
/// sand strip, then open water - and the bush cluster where Yara sells
/// the mermaid ring in the rain.
fn beach_map() -> Map {
    let mut map = Map::new(40, 36);
    // grass approach on the west, sand from x=12, open water past x=30
    // (water tiles block, so the sea is the map's own edge)
    for y in 0..36 {
        for x in 0..40 {
            map.set_ground(x, y, if x < 12 { Ground::Grass } else if x < 30 { Ground::Sand } else { Ground::Water });
        }
    }
    for y in 0..2 {
        for x in 2..30 {
            map.set_ground(x, y, Ground::Water);
        }
    }
    for y in 34..36 {
        for x in 2..30 {
            map.set_ground(x, y, Ground::Water);
        }
    }
    // the whole west edge walks back to the village; water is the rest
    // of the boundary, and the bounds keep the grass corners from
    // dead-ending against the map edge
    map.bounds = (2, 2, 40, 34);
    // Yara's bush cluster on the sand - "the bushes on the second beach"
    for &(bx, by) in &[(24, 19), (26, 19), (23, 22), (27, 22), (25, 23)] {
        map.add(StructKind::Bush, bx, by, 1, 1);
    }
    // driftwood rocks for texture
    for &(rx, ry) in &[(14, 8), (20, 30), (16, 25), (28, 12)] {
        map.add(StructKind::Rock, rx, ry, 1, 1);
    }
    map.exits.push(Exit {
        x: 2, y: 2, w: 1, h: 32, label: "to the village",
        to: "village", ex: 44.0, ey: 16.0,
    });
    map
}

/// The Meadows past the farm's east path: deep grass, thick woods, a
/// pond, an old stone ring - and the Wizard's hut, where the design's
/// family secret lives (npcs.md).
fn meadows_map() -> Map {
    let mut map = Map::new(48, 36);
    // borders: a straight shoreline to the east (the map's own sea
    // edge), thick woods on the other sides
    for y in 0..36 {
        for x in 40..48 {
            map.set_ground(x, y, Ground::Water);
        }
    }
    // the west edge walks back to the farm - no tree wall there; the
    // north/south edges get a wavy treeline, not a ruler-straight row
    for x in 2..30 {
        map.add(StructKind::Tree, x, 1 + (x * 7 + 3) % 3, 1, 1);
        map.add(StructKind::Tree, x, 34 - (x * 5 + 1) % 3, 1, 1);
    }
    // woods thickening east toward the water - dense band, then a
    // sparse scatter so the shore isn't bare grass
    for y in 4..32 {
        for x in 26..30 {
            if rng_like(x * 3, y) {
                map.add(StructKind::Tree, x, y, 1, 1);
            }
        }
        for x in 30..39 {
            if rng_like(x * 5 + 1, y) {
                map.add(StructKind::Tree, x, y, 1, 1);
            }
        }
    }
    // the pond south-east of the path
    for y in 24..28 {
        for x in 18..24 {
            map.set_ground(x, y, Ground::Water);
        }
    }
    // the old stone ring north of the path
    for &(sx, sy) in &[(10, 5), (13, 4), (16, 5), (9, 8), (17, 8), (10, 11), (13, 12), (16, 11)] {
        map.add(StructKind::Rock, sx, sy, 1, 1);
    }
    // the Wizard's hut north of the stone ring; his door goes inside
    // once he's offered his 3-star invite
    map.add(StructKind::VillageHouse, 11, 14, 5, 4);
    map.exits.push(Exit {
        x: 13, y: 18, w: 1, h: 1, label: "the Wizard's hut",
        to: "home:wiz", ex: 5.5, ey: 6.5,
    });
    // scattered bushes + rocks
    for &(bx, by) in &[(6, 22), (22, 20), (8, 30), (25, 9), (19, 31)] {
        map.add(StructKind::Bush, bx, by, 1, 1);
    }
    map.exits.push(Exit {
        x: 2, y: 2, w: 1, h: 32, label: "to the farm",
        to: "farm", ex: 44.0, ey: 10.0,
    });
    // trees and water are the boundary; the bounds stop at the
    // shoreline so the deep-water columns are pure scenery
    map.bounds = (2, 2, 40, 34);
    map
}

/// A cheap repeatable pattern for the village's edge trees - cosmetic
/// scatter, no rng needed (the farm map owns the real stream).
fn rng_like(x: i32, salt: i32) -> bool {
    (x * 31 + salt * 17) % 3 == 0
}

/// Mary's Farm (answers-maps-meadows.jpg): the neighbor's place past
/// the farm's west gate - her house, a fishing lake with a dock, garden
/// plots, and a couple of hens. Ria and Raina work the land; the lake
/// is the point.
fn marys_farm_map() -> Map {
    let mut map = Map::new(44, 34);

    // the fishing lake along the south edge - open water is the border
    for y in 24..32 {
        for x in 8..36 {
            map.set_ground(x, y, Ground::Water);
        }
    }
    // a dock of plank floor reaching into the lake's north shore
    for x in 20..23 {
        for y in 22..25 {
            map.set_ground(x, y, Ground::Wood);
        }
    }
    // the lane in from the east gate, past the house to the dock
    for x in 18..42 {
        map.set_ground(x, 10, Ground::Path);
    }
    for y in 10..23 {
        map.set_ground(21, y, Ground::Path);
    }
    for x in 20..24 {
        map.set_ground(x, 22, Ground::Path);
    }

    // Mary's house top-center; her door goes inside (home:mary) once
    // Ria or Raina has offered the 3-star invite
    map.add(StructKind::House, 18, 3, 8, 6);
    map.exits.push(Exit {
        x: 21, y: 9, w: 2, h: 1, label: "Mary's house",
        to: "home:mary", ex: 5.5, ey: 6.5,
    });

    // garden plots either side of the lane
    for (px, py) in [(8, 12), (28, 12)] {
        for y in py..py + 4 {
            for x in px..px + 4 {
                map.set_ground(x, y, Ground::Soil);
            }
        }
    }
    // a wood shed for Ria's supplies
    map.add(StructKind::Coop, 34, 4, 6, 4);
    // the duck pen on the grass above the lake - adopt a duck here
    // (answers-farming-chickens.jpg: 1,500 gold)
    map.add(StructKind::DuckPen, 27, 19, 4, 3);

    // the pasture: a fenced pen for Mary's herd (goats, cows, sheep,
    // chickens - #53). Posts ring x4/x17 and y4/y11 with a two-tile
    // gate on the south side opening toward the garden plots.
    for y in 4..=11 {
        map.add(StructKind::Fence, 4, y, 1, 1);
        map.add(StructKind::Fence, 17, y, 1, 1);
    }
    for x in 4..=17 {
        map.add(StructKind::Fence, x, 4, 1, 1);
        if !(10..=11).contains(&x) {
            map.add(StructKind::Fence, x, 11, 1, 1);
        }
    }

    // fences on the dead edges; the east edge is the gate back to the
    // player's farm (rows 16-20 stay open)
    for x in 2..42 {
        map.add(StructKind::Fence, x, 2, 1, 1);
        map.add(StructKind::Fence, x, 33, 1, 1);
    }
    for y in 2..33 {
        map.add(StructKind::Fence, 2, y, 1, 1);
        if !(16..21).contains(&y) {
            map.add(StructKind::Fence, 43, y, 1, 1);
        }
    }
    for y in 16..21 {
        for x in 40..44 {
            map.set_ground(x, y, Ground::Path);
        }
    }

    // a few trees and rocks for texture - never on paths, plots, dock,
    // or inside the pasture (the old (5,5) spot is now the pen's corner)
    for &(tx, ty) in &[(18, 14), (12, 20), (30, 18), (38, 12), (6, 28), (36, 26)] {
        map.add(StructKind::Tree, tx, ty, 1, 1);
    }
    for &(rx, ry) in &[(16, 14), (25, 16), (10, 20), (33, 22)] {
        map.add(StructKind::Rock, rx, ry, 1, 1);
    }
    for &(bx, by) in &[(14, 18), (31, 14), (7, 24)] {
        map.add(StructKind::Bush, bx, by, 1, 1);
    }

    // the east gate back to the player's farm
    map.exits.push(Exit {
        x: 43, y: 16, w: 1, h: 5, label: "to the farm",
        to: "farm", ex: 3.5, ey: 18.0,
    });
    // trees, water and fences are the boundary; the bounds keep the
    // open grass from dead-ending against the map edge
    map.bounds = (2, 2, 44, 33);
    map
}
