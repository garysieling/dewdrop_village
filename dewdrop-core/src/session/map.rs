//! The world map: ground tiles + structures + exits. Ground is what you
//! walk on (grass, paths, tilled soil); structures are solid things with a
//! footprint (the house, the coop, trees, fences); exits are named map
//! edges (the path to the village, the path to the Meadows).

/// What's under a tile's feet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ground {
    Grass,
    Path,
    /// Tilled crop-plot soil
    Soil,
    /// Beach sand - walkable
    Sand,
    /// Sea water - solid, the map's natural edge
    Water,
    /// Wooden floorboards - house interiors
    Wood,
}

/// A solid thing on the map. Kinds map 1:1 to the pieces on the
/// designer's Map 1 (`design/photos/map-1-farm.jpg`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StructKind {
    House,
    /// The chicken coop - human door + small chicken door per the sketch
    Coop,
    Well,
    Tree,
    Rock,
    Fence,
    PetBowl,
    /// The "supply seed" crate by the house - the player's seed stash
    SeedBox,
    /// The shipping crate - held sellables go in, gold comes out at
    /// midnight (answers-selling.jpg)
    ShipBox,
    Bush,
    /// A closed farm gate over an exit gap - solid until the map it
    /// leads to exists
    Gate,
    /// A village storefront - Haveir's grocery
    Shop,
    /// Rin's furniture store - sells the double bed for marriage
    Furniture,
    /// A villager's home, smaller than the farmhouse
    VillageHouse,
    /// The notice board with requests (ideas.jpg)
    NoticeBoard,
    /// A bed - interior furniture; Rin's double bed is the marriage key
    Bed,
    /// The farm mailbox - Bia's barn-offer letter lands here
    Mailbox,
    /// Bia's storage barn - the first buildable (answers-player-start)
    Barn,
    /// Mary's duck pen by the fishing lake - adopt a duck for 1,500g
    /// (answers-farming-chickens.jpg)
    DuckPen,
    /// Indoor furniture: table / plant / lamp - the view picks the
    /// sprite by tile position so each room varies (#54)
    Decor,
    /// A store's trading counter inside `shop:*` worlds - `shop_at`
    /// resolves it to the stock it sells (#55)
    Counter,
}

/// A placed structure: a tile-aligned footprint. All are solid for now.
#[derive(Debug, Clone)]
pub struct Structure {
    pub kind: StructKind,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// A named map edge the paths lead to. `to` is the destination world's
/// name; `ex`/`ey` where the player lands inside it. A `Gate` structure
/// over the tiles keeps it closed until that world exists.
#[derive(Debug, Clone)]
pub struct Exit {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub label: &'static str,
    /// Destination world name, or "" for a gated stub
    pub to: &'static str,
    /// Where you arrive in the destination, tile coords
    pub ex: f32,
    pub ey: f32,
}

/// What a planted crop grows into - each has its own seed item and
/// sell price (answers-farming-chickens.jpg).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CropKind {
    Parsnip,
    Flower,
}

/// One planted crop on a soil tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Crop {
    pub kind: CropKind,
    /// 1 seedling .. 3 ripe (harvestable)
    pub stage: u8,
    /// Watered today - unwatered crops die at midnight once the
    /// watering chore lands (#19)
    pub watered: bool,
}

pub struct Map {
    pub w: i32,
    pub h: i32,
    /// row-major grounds[y * w + x]
    pub grounds: Vec<Ground>,
    pub structures: Vec<Structure>,
    pub exits: Vec<Exit>,
    /// planted crops: soil tile -> crop state
    pub crops: crate::engine::det::HashMap<(i32, i32), Crop>,
    /// Gathered tiles awaiting quiet respawn: tile -> (day it returns,
    /// what grows back) (ranch.rs) - per-map, like crops. The structure
    /// is gone until then: no stump, no "regrowing" nag.
    pub regrow: crate::engine::det::HashMap<(i32, i32), (u64, StructKind)>,
    /// The playable tile rect (x0, y0, x1, y1), exclusive - the fence
    /// line. Tiles outside still render (the tree line beyond the
    /// fence) but are solid, so dead edges never dead-end against an
    /// invisible wall. Exits sit inside it.
    pub bounds: (i32, i32, i32, i32),
}

impl Map {
    pub fn new(w: i32, h: i32) -> Map {
        Map {
            w,
            h,
            grounds: vec![Ground::Grass; (w * h) as usize],
            structures: Vec::new(),
            exits: Vec::new(),
            crops: crate::engine::det::HashMap::default(),
            regrow: crate::engine::det::HashMap::default(),
            bounds: (0, 0, w, h),
        }
    }

    pub fn ground(&self, x: i32, y: i32) -> Ground {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return Ground::Grass;
        }
        self.grounds[(y * self.w + x) as usize]
    }

    pub fn set_ground(&mut self, x: i32, y: i32, g: Ground) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.grounds[(y * self.w + x) as usize] = g;
        }
    }

    pub fn add(&mut self, kind: StructKind, x: i32, y: i32, w: i32, h: i32) {
        self.structures.push(Structure { kind, x, y, w, h });
    }

    /// Is the tile solid? Outside the playable bounds counts (the map
    /// edge stops you), as does out of bounds proper.
    pub fn blocked(&self, tx: i32, ty: i32) -> bool {
        if tx < self.bounds.0
            || ty < self.bounds.1
            || tx >= self.bounds.2
            || ty >= self.bounds.3
        {
            return true;
        }
        if self.ground(tx, ty) == Ground::Water {
            return true;
        }
        self.structures
            .iter()
            .any(|s| tx >= s.x && tx < s.x + s.w && ty >= s.y && ty < s.y + s.h)
    }

    /// Is a tile-coord point solid? Point collision - the player's feet
    /// are a point, which keeps walls feeling right under a top-down view.
    pub fn blocked_point(&self, x: f32, y: f32) -> bool {
        self.blocked(x.floor() as i32, y.floor() as i32)
    }
}
