//! Art assets: `assets/rd/<name>.png` when the retrodiffusion batch lands,
//! procedural placeholders until then so nothing is ever undrawable.
//! `Art::load` always succeeds - a missing file means "use the
//! placeholder", matching game2's fallback rule.

use dewdrop_core::engine::Buffer;
use dewdrop_core::session::{Dir, Look, TILE};

/// Named sprite sets the view asks for.
pub struct Art {
    pub house: Buffer,
    pub coop: Buffer,
    pub well: Buffer,
    pub tree: Buffer,
    pub rock: Buffer,
    pub fence: Buffer,
    pub pet_bowl: Buffer,
    pub seed_box: Buffer,
    pub bush: Buffer,
    /// The closed farm gate over an exit gap
    pub gate: Buffer,
    /// A village storefront
    pub shop: Buffer,
    /// Rin's furniture store - same bones, warmer awning
    pub furniture: Buffer,
    /// A villager's home
    pub village_house: Buffer,
    /// The requests board on the plaza
    pub notice_board: Buffer,
    /// Walk frames: 16 cells (4 dirs x 4 frames, RD order up/left/down/right)
    /// when assets/rd/player-walk.png exists, else the 2-frame procedural
    /// (idle, step) pair.
    pub player: Vec<Buffer>,
    /// Villager walk strips by name ("marigold"), same 16-cell layout -
    /// loaded from assets/rd/<name>-walk.png when the file exists.
    pub npc_strips: std::collections::HashMap<String, Vec<Buffer>>,
    /// Pre-rendered palette figures (idle, step) for villagers without a
    /// strip - built once so `npc_frame` can hand out references.
    pub npc_figs: Vec<[Buffer; 2]>,
    /// The coop hens: [stand, step]
    pub critter: [Buffer; 2],
}

/// The cell width rd_walk_strip.py writes strips at (height = strip height).
pub const WALK_CELL_W: usize = 24;

/// Cut a uniform-cell horizontal strip into per-frame buffers.
fn slice_strip(strip: &Buffer, cell_w: usize) -> Vec<Buffer> {
    let n = strip.width / cell_w;
    (0..n)
        .map(|i| {
            let mut b = Buffer::new(cell_w, strip.height);
            b.blit_from(strip, i as i32 * cell_w as i32, 0, 0, 0,
                        cell_w as i32, strip.height as i32);
            b
        })
        .collect()
}

fn load_png(path: &str) -> Option<Buffer> {
    use std::io::BufReader;
    let f = std::fs::File::open(path).ok()?;
    let mut dec = png::Decoder::new(BufReader::new(f));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
    let mut reader = dec.read_info().ok()?;
    let mut data = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut data).ok()?;
    if info.color_type != png::ColorType::Rgba {
        return None;
    }
    data.truncate(info.buffer_size());
    Some(Buffer { width: info.width as usize, height: info.height as usize, pixels: data })
}

/// decode, else generate: the fallback rule in one place
fn asset(dir: &str, name: &str, fallback: fn() -> Buffer) -> Buffer {
    load_png(&format!("{}/{}.png", dir, name)).unwrap_or_else(fallback)
}

impl Art {
    /// Load from a directory (usually "assets/rd"); missing files fall
    /// back to the procedural sprites. `seed` reserved for future
    /// per-seed art picks.
    pub fn load_fs(dir: &str, _seed: u64) -> Art {
        Art {
            house: asset(dir, "house", sprite_house),
            coop: asset(dir, "coop", sprite_coop),
            well: asset(dir, "well", sprite_well),
            tree: asset(dir, "tree", sprite_tree),
            rock: asset(dir, "rock", sprite_rock),
            fence: asset(dir, "fence", sprite_fence),
            pet_bowl: asset(dir, "pet_bowl", sprite_bowl),
            seed_box: asset(dir, "seed_box", sprite_seedbox),
            bush: asset(dir, "bush", sprite_bush),
            gate: asset(dir, "gate", sprite_gate),
            shop: asset(dir, "shop", sprite_shop),
            furniture: asset(dir, "furniture", sprite_furniture),
            village_house: asset(dir, "village_house", sprite_village_house),
            notice_board: asset(dir, "notice_board", sprite_notice_board),
            player: load_png(&format!("{}/player-walk.png", dir))
                .map(|s| slice_strip(&s, WALK_CELL_W))
                .unwrap_or_else(|| vec![sprite_player(false), sprite_player(true)]),
            npc_strips: std::fs::read_dir(dir)
                .map(|rd| {
                    rd.flatten()
                        .filter_map(|e| {
                            let n = e.file_name().to_string_lossy().to_string();
                            let name = n.strip_suffix("-walk.png")?;
                            (name != "player")
                                .then(|| load_png(&format!("{}/{}", dir, n)))
                                .flatten()
                                .map(|s| (name.to_string(), slice_strip(&s, WALK_CELL_W)))
                        })
                        .collect()
                })
                .unwrap_or_default(),
            npc_figs: NPC_LOOKS
                .iter()
                .map(|l| [sprite_npc(*l, false), sprite_npc(*l, true)])
                .collect(),
            critter: [sprite_chicken(false), sprite_chicken(true)],
        }
    }

    /// Strip cell for a facing + gait (RD order up/left/down/right).
    fn dir_frame<'a>(frames: &'a [Buffer], facing: Dir, moving: bool, tick: u64) -> &'a Buffer {
        let d = match facing {
            Dir::Up => 0,
            // RD's side cells run mirrored vs our map: block 3 faces left
            Dir::Left => 3,
            Dir::Down => 2,
            Dir::Right => 1,
        };
        &frames[d * 4 + if moving { (tick / 6) % 4 } else { 0 } as usize]
    }

    /// The frame to draw for a facing + gait. With the RD strip: 4 frames
    /// per direction in up/left/down/right order, frame 0 the stand. With
    /// the fallback pair: idle/step.
    pub fn player_frame(&self, facing: Dir, moving: bool, tick: u64) -> &Buffer {
        if self.player.len() >= 16 {
            Self::dir_frame(&self.player, facing, moving, tick)
        } else {
            &self.player[(moving && (tick / 10) % 2 == 0) as usize]
        }
    }

    /// A villager's frame: their RD strip when it exists, else a
    /// sheet-palette placeholder figure.
    pub fn npc_frame(&self, strip: &str, palette: u8, facing: Dir, moving: bool, tick: u64) -> &Buffer {
        if let Some(frames) = self.npc_strips.get(strip) {
            if frames.len() >= 16 {
                return Self::dir_frame(frames, facing, moving, tick);
            }
        }
        let fig = &self.npc_figs[palette as usize % self.npc_figs.len()];
        &fig[(moving && (tick / 10) % 2 == 0) as usize]
    }

    /// Rebuild the player's 16-cell walk strip for a chosen look - the
    /// picker's paper doll replaces whatever strip `load` found.
    pub fn set_player_look(&mut self, look: &Look) {
        self.player = (0..4)
            .flat_map(|d| {
                let dir = [Dir::Up, Dir::Left, Dir::Down, Dir::Right][d];
                (0..4).map(move |f| figure(look, dir, f))
            })
            .collect();
    }
}

// ---- the paper doll -----------------------------------------------------
// The picker's option tables; `session::LOOK_OPTIONS` holds the counts.

/// (label, rgb) per slot: skin tone, hair, hat, shirt, pants, shoes.
pub const LOOK_TABLES: &[(&str, &[(&str, (u8, u8, u8))])] = &[
    ("SKIN", &[
        ("PALE", (250, 222, 190)),
        ("TAN", (228, 178, 132)),
        ("BROWN", (168, 114, 70)),
        ("DEEP", (104, 66, 44)),
    ]),
    ("HAIR", &[
        ("BROWN", (74, 48, 30)),
        ("BLACK", (26, 20, 22)),
        ("BLOND", (216, 178, 84)),
        ("RED", (178, 68, 40)),
    ]),
    ("HAT", &[
        ("NONE", (0, 0, 0)),
        ("STRAW", (222, 196, 122)),
        ("CAP", (64, 116, 196)),
        ("BEANIE", (186, 64, 74)),
    ]),
    ("SHIRT", &[
        ("DENIM", (70, 110, 170)),
        ("RED", (198, 70, 70)),
        ("GREEN", (66, 158, 90)),
        ("GOLD", (218, 188, 78)),
        ("PURPLE", (150, 84, 178)),
        ("WHITE", (238, 236, 230)),
        ("TEAL", (44, 160, 170)),
        ("ORANGE", (230, 122, 60)),
    ]),
    ("PANTS", &[
        ("JEANS", (58, 62, 86)),
        ("BROWN", (88, 64, 44)),
        ("BLACK", (48, 48, 56)),
        ("PURPLE", (120, 80, 150)),
        ("GREEN", (62, 92, 62)),
        ("SKIRT", (176, 84, 110)),
    ]),
    ("SHOES", &[
        ("BOOTS", (92, 62, 40)),
        ("SNEAKERS", (224, 222, 216)),
        ("SANDALS", (172, 128, 80)),
        ("RED", (170, 52, 52)),
        ("GREEN", (54, 112, 62)),
        ("GOLD", (238, 200, 66)),
    ]),
];

fn look_rgb(look: &Look) -> ((u8,u8,u8),(u8,u8,u8),(u8,u8,u8),(u8,u8,u8),(u8,u8,u8)) {
    let pick = |slot: usize, i: u8| {
        let t = LOOK_TABLES[slot].1;
        t[i as usize % t.len()].1
    };
    (pick(0, look.skin), pick(1, look.hair), pick(3, look.shirt),
     pick(4, look.pants), pick(5, look.shoes))
}

/// 16x24 paper-doll cell for the player - the picker's look drawn as a
/// little farmer. `frame` 0 stands, 1-3 stride; `dir` shifts the hair and
/// face so each way reads.
pub fn figure(look: &Look, dir: Dir, frame: u8) -> Buffer {
    let (skin, hair, shirt, pants, shoes) = look_rgb(look);
    let hat = look.hat as usize % LOOK_TABLES[2].1.len();
    let mut b = Buffer::new(16, 24);
    // legs: stride frames swing them apart
    let (l0, l1) = match frame % 4 {
        1 => ((4, 16, 2, 5), (10, 15, 2, 6)),
        3 => ((4, 15, 2, 6), (10, 16, 2, 5)),
        _ => ((4, 16, 2, 5), (10, 16, 2, 5)),
    };
    b.rect(l0.0, l0.1, l0.2, l0.3, pants.0, pants.1, pants.2);
    b.rect(l1.0, l1.1, l1.2, l1.3, pants.0, pants.1, pants.2);
    // shoes under each leg
    b.rect(l0.0 - 1, l0.1 + l0.3, 4, 3, shoes.0, shoes.1, shoes.2);
    b.rect(l1.0 - 1, l1.1 + l1.3, 4, 3, shoes.0, shoes.1, shoes.2);
    // torso + little arms
    b.rect(3, 9, 10, 7, shirt.0, shirt.1, shirt.2);
    let swing = if frame % 4 == 1 { 1 } else if frame % 4 == 3 { -1 } else { 0 };
    b.rect(1, 10 + swing, 2, 5, skin.0, skin.1, skin.2);
    b.rect(13, 10 - swing, 2, 5, skin.0, skin.1, skin.2);
    // head
    ellipse(&mut b, 8, 6, 5, 5, skin.0, skin.1, skin.2);
    match dir {
        Dir::Down => {
            // face: two eyes; hair across the crown
            ellipse(&mut b, 8, 4, 5, 3, hair.0, hair.1, hair.2);
            b.set(6, 6, 30, 26, 30);
            b.set(10, 6, 30, 26, 30);
        }
        Dir::Up => {
            // back of the head is all hair
            ellipse(&mut b, 8, 6, 5, 5, hair.0, hair.1, hair.2);
        }
        Dir::Left => {
            ellipse(&mut b, 9, 4, 5, 3, hair.0, hair.1, hair.2);
            b.set(4, 6, 30, 26, 30);
        }
        Dir::Right => {
            ellipse(&mut b, 7, 4, 5, 3, hair.0, hair.1, hair.2);
            b.set(11, 6, 30, 26, 30);
        }
    }
    // hat sits over the hair: straw brim / cap / beanie
    match hat {
        1 => {
            let h = LOOK_TABLES[2].1[1].1;
            b.rect(1, 2, 14, 2, h.0, h.1, h.2);
            b.rect(4, 0, 8, 3, h.0, h.1, h.2);
        }
        2 => {
            let h = LOOK_TABLES[2].1[2].1;
            b.rect(4, 0, 8, 3, h.0, h.1, h.2);
            let brim = if dir == Dir::Left { 1 } else { 10 };
            b.rect(brim, 2, 5, 2, h.0, h.1, h.2);
        }
        3 => {
            let h = LOOK_TABLES[2].1[3].1;
            b.rect(4, 0, 8, 4, h.0, h.1, h.2);
            b.set(8, 0, 240, 240, 240);
        }
        _ => {}
    }
    b
}

/// A sprite rotated by `deg` (0-360) about its centre - the cartwheel.
/// Integer-free on pixels is impossible here; one sprite per frame of a
/// rare flourish, so a float rotate is cheap enough.
pub fn rotated(src: &Buffer, deg: f32) -> Buffer {
    let mut out = Buffer::new(src.width, src.height);
    let (cx, cy) = (src.width as f32 / 2.0, src.height as f32 / 2.0);
    let a = deg.to_radians();
    let (sa, ca) = (a.sin(), a.cos());
    for y in 0..src.height as i32 {
        for x in 0..src.width as i32 {
            let (dx, dy) = (x as f32 - cx, y as f32 - cy);
            let sx = (ca * dx + sa * dy + cx) as i32;
            let sy = (-sa * dx + ca * dy + cy) as i32;
            if sx < 0 || sy < 0 || sx >= src.width as i32 || sy >= src.height as i32 {
                continue;
            }
            let si = (sy as usize * src.width + sx as usize) * 4;
            if src.pixels[si + 3] == 0 {
                continue;
            }
            let di = (y as usize * src.width + x as usize) * 4;
            out.pixels[di..di + 4].copy_from_slice(&src.pixels[si..si + 4]);
        }
    }
    out
}

/// Placeholder looks for villagers without RD strips: (shirt, hair) RGB,
/// tuned per character sheet. Index = Npc.palette.
const NPC_LOOKS: &[((u8, u8, u8), (u8, u8, u8))] = &[
    ((190, 60, 60), (60, 40, 30)),    // 0 Mary: red dress, dark wavy hair
    ((150, 60, 160), (40, 30, 80)),   // 1 Marigold: purple shirt, blue hair
    ((240, 240, 230), (30, 25, 30)),  // 2 Cleo: paint shirt, black hair
    ((240, 240, 240), (170, 130, 80)),// 3 Lena: white shirt, light-brown bun
    ((240, 190, 220), (240, 220, 120)),// 4 Olivia: flowery dress, blond
    ((80, 140, 220), (200, 170, 90)), // 5 Nora: blue dress, dirty blond
    ((235, 235, 235), (235, 205, 110)),// 6 Jackson: white shirt, blond
    ((60, 80, 140), (30, 25, 25)),    // 7 Haveir: navy shirt + jacket, black hair
    ((90, 170, 90), (150, 200, 140)), // 8 Carlee: green dress, green hair
    ((45, 50, 75), (25, 25, 30)),     // 9 Josh: dark-blue shirt, black hair
    ((230, 130, 60), (35, 30, 30)),   // 10 Adrian: orange shirt, black hair
    ((230, 200, 90), (190, 80, 50)),  // 11 Nina: yellow dress, red hair
    ((235, 210, 90), (30, 28, 30)),   // 12 Austin: yellow shirt, black hair
    ((160, 100, 180), (35, 30, 35)),  // 13 Vivian: purple dress, black hair
    ((40, 130, 140), (30, 60, 70)),   // 14 Yara: sea-teal cloak, dark hair
    ((100, 60, 150), (215, 215, 220)),// 15 Wizard: purple robe, white beard
];

// ---- procedural placeholders -------------------------------------------
// Each fills a Buffer with simple shapes. They stand in until the
// retrodiffusion batch (#8) replaces them, and define the sizes the real
// sprites should roughly match.

fn ellipse(b: &mut Buffer, cx: i32, cy: i32, rx: i32, ry: i32, r: u8, g: u8, v: u8) {
    for y in cy - ry..=cy + ry {
        for x in cx - rx..=cx + rx {
            let dx = (x - cx) as f32 / rx.max(1) as f32;
            let dy = (y - cy) as f32 / ry.max(1) as f32;
            if dx * dx + dy * dy <= 1.0 {
                b.set(x, y, r, g, v);
            }
        }
    }
}

/// 144x96 - the farmhouse: cream walls, brown roof, door, two windows
fn sprite_house() -> Buffer {
    let mut b = Buffer::new(9 * TILE as usize, 6 * TILE as usize);
    // roof
    b.rect(4, 4, 136, 34, 138, 70, 48);
    b.rect(12, 0, 120, 8, 150, 82, 56);
    for y in (6..38).step_by(7) {
        b.rect(4, y, 136, 2, 112, 54, 38);
    }
    // walls
    b.rect(8, 38, 128, 54, 228, 214, 178);
    // door
    b.rect(64, 56, 16, 36, 96, 60, 36);
    b.set(76, 74, 230, 200, 120);
    // windows
    for wx in [24, 104] {
        b.rect(wx, 52, 20, 18, 120, 160, 190);
        b.rect(wx, 52, 20, 2, 90, 60, 40);
        b.rect(wx, 60, 20, 2, 90, 60, 40);
        b.rect(wx + 9, 52, 2, 18, 90, 60, 40);
    }
    b
}

/// 112x80 - the coop: like a small barn, TWO doors per the sketch
/// (a human door + a little chicken door)
fn sprite_coop() -> Buffer {
    let mut b = Buffer::new(7 * TILE as usize, 5 * TILE as usize);
    b.rect(4, 6, 104, 26, 120, 64, 44);
    for y in (8..32).step_by(6) {
        b.rect(4, y, 104, 2, 96, 48, 32);
    }
    b.rect(8, 32, 96, 44, 214, 186, 140);
    // human door
    b.rect(48, 44, 14, 32, 88, 52, 30);
    // chicken door - small, low, off to the side
    b.rect(84, 62, 10, 14, 70, 40, 24);
    b.rect(84, 60, 10, 2, 110, 70, 44);
    // a window
    b.rect(20, 46, 14, 14, 120, 160, 190);
    b.rect(20, 46, 14, 2, 90, 60, 40);
    b
}

/// 32x32 - the well: stone ring, posts, tiny roof
fn sprite_well() -> Buffer {
    let mut b = Buffer::new(2 * TILE as usize, 2 * TILE as usize);
    b.rect(4, 0, 24, 10, 120, 64, 44); // roof
    b.rect(6, 10, 3, 10, 96, 60, 36); // posts
    b.rect(23, 10, 3, 10, 96, 60, 36);
    ellipse(&mut b, 16, 22, 12, 8, 138, 138, 138); // stone ring
    ellipse(&mut b, 16, 20, 8, 5, 40, 60, 90); // water
    b
}

/// 16x24 - a leafy tree on a short trunk
fn sprite_tree() -> Buffer {
    let mut b = Buffer::new(16, 24);
    b.rect(7, 14, 3, 10, 96, 60, 36);
    ellipse(&mut b, 8, 9, 8, 9, 40, 110, 44);
    ellipse(&mut b, 6, 7, 4, 4, 64, 138, 56);
    b
}

/// 16x12 - a gray rock
fn sprite_rock() -> Buffer {
    let mut b = Buffer::new(16, 12);
    ellipse(&mut b, 8, 7, 7, 5, 120, 122, 128);
    ellipse(&mut b, 6, 5, 3, 2, 150, 152, 158);
    b
}

/// 16x16 - fence: two posts and a rail
fn sprite_fence() -> Buffer {
    let mut b = Buffer::new(16, 16);
    for x in [2, 11] {
        b.rect(x, 2, 3, 13, 122, 82, 46);
    }
    b.rect(0, 5, 16, 3, 138, 94, 54);
    b.rect(0, 10, 16, 3, 138, 94, 54);
    b
}

/// 16x10 - the pet bowl with a few kibbles
fn sprite_bowl() -> Buffer {
    let mut b = Buffer::new(16, 10);
    ellipse(&mut b, 8, 6, 7, 4, 150, 80, 60);
    ellipse(&mut b, 8, 5, 5, 2, 90, 50, 34);
    for x in [6, 9, 7] {
        b.set(x, 4, 180, 150, 90);
    }
    b
}

/// 16x12 - the "supply seed" crate
fn sprite_seedbox() -> Buffer {
    let mut b = Buffer::new(16, 12);
    b.rect(1, 1, 14, 10, 156, 116, 62);
    b.rect(1, 1, 14, 2, 122, 88, 44);
    b.rect(3, 4, 10, 1, 122, 88, 44);
    b.rect(3, 7, 10, 1, 122, 88, 44);
    b
}

/// 16x16 - a closed farm gate: posts + a cross-brace, lighter wood than
/// the fence so the exit still reads as a way out
fn sprite_gate() -> Buffer {
    let mut b = Buffer::new(16, 16);
    for x in [1, 12] {
        b.rect(x, 1, 3, 14, 150, 104, 58);
        b.rect(x, 1, 3, 2, 122, 82, 46);
    }
    b.rect(0, 4, 16, 2, 170, 120, 70);
    b.rect(0, 10, 16, 2, 170, 120, 70);
    // diagonal brace
    for k in 0..8 {
        b.rect(4 + k, 5 + k / 2, 2, 1, 170, 120, 70);
    }
    b
}

/// 128x80 - a village storefront: striped awning over big windows and a
/// door. One sprite for both shops for now.
fn sprite_shop() -> Buffer {
    let mut b = Buffer::new(8 * TILE as usize, 5 * TILE as usize);
    // walls + a taller parapet sign band
    b.rect(6, 14, 116, 62, 226, 208, 168);
    b.rect(6, 6, 116, 12, 150, 90, 60);
    client_text_like_sign(&mut b);
    // striped awning over the shopfront
    for x in (10..118).step_by(8) {
        let c = if (x / 8) % 2 == 0 { (200, 90, 70) } else { (240, 230, 210) };
        b.rect(x, 20, 8, 10, c.0, c.1, c.2);
    }
    b.rect(8, 30, 112, 3, 90, 60, 40);
    // windows either side of the door
    for wx in [14, 84] {
        b.rect(wx, 38, 30, 22, 150, 190, 210);
        b.rect(wx, 38, 30, 3, 90, 60, 40);
        b.rect(wx, 49, 30, 3, 90, 60, 40);
        b.rect(wx + 13, 38, 3, 22, 90, 60, 40);
    }
    // door
    b.rect(56, 40, 16, 36, 96, 60, 36);
    b.set(68, 58, 230, 200, 120);
    b
}

/// the "SHOP" letters on the parapet, drawn with rects
fn client_text_like_sign(b: &mut Buffer) {
    b.rect(52, 8, 24, 8, 240, 225, 180);
}

/// like sprite_shop but a warm-brown awning - Rin's furniture store
fn sprite_furniture() -> Buffer {
    let mut b = sprite_shop();
    for x in (10..118).step_by(8) {
        let c = if (x / 8) % 2 == 0 { (150, 96, 54) } else { (230, 218, 190) };
        b.rect(x, 20, 8, 10, c.0, c.1, c.2);
    }
    b
}

/// 96x80 - a villager's home: a smaller cottage, whitewashed
fn sprite_village_house() -> Buffer {
    let mut b = Buffer::new(6 * TILE as usize, 5 * TILE as usize);
    b.rect(6, 6, 84, 26, 118, 70, 60); // roof
    for y in (8..32).step_by(6) {
        b.rect(6, y, 84, 2, 98, 56, 46);
    }
    b.rect(10, 32, 76, 44, 238, 230, 210); // whitewash walls
    b.rect(40, 48, 14, 28, 110, 74, 44); // door
    for wx in [16, 62] {
        b.rect(wx, 42, 14, 12, 150, 190, 210);
        b.rect(wx, 42, 14, 2, 90, 60, 40);
        b.rect(wx, 52, 14, 2, 90, 60, 40);
    }
    b
}

/// 32x32 - the plaza notice board: two posts, a board, pinned paper
fn sprite_notice_board() -> Buffer {
    let mut b = Buffer::new(2 * TILE as usize, 2 * TILE as usize);
    b.rect(4, 12, 3, 18, 96, 60, 36);
    b.rect(25, 12, 3, 18, 96, 60, 36);
    b.rect(2, 2, 28, 14, 150, 108, 64);
    b.rect(2, 2, 28, 2, 118, 84, 48);
    // pinned notes
    b.rect(6, 5, 6, 8, 238, 234, 210);
    b.rect(14, 6, 5, 7, 238, 234, 210);
    b.rect(21, 5, 6, 8, 230, 220, 190);
    b
}

/// 16x12 - a bush
fn sprite_bush() -> Buffer {
    let mut b = Buffer::new(16, 12);
    ellipse(&mut b, 8, 7, 8, 5, 52, 124, 50);
    ellipse(&mut b, 5, 5, 3, 2, 74, 148, 62);
    b
}

/// 12x18 - the player: head, shirt, pants. `step` alternates the legs.
fn sprite_player(step: bool) -> Buffer {
    let mut b = Buffer::new(12, 18);
    ellipse(&mut b, 6, 3, 4, 4, 230, 190, 150); // head
    b.rect(3, 7, 6, 6, 70, 110, 170); // shirt
    if step {
        b.rect(3, 13, 2, 5, 60, 60, 80); // legs mid-stride
        b.rect(7, 13, 2, 5, 60, 60, 80);
    } else {
        b.rect(3, 13, 6, 5, 60, 60, 80);
    }
    b
}

/// 12x18 - a villager placeholder: like sprite_player but in their
/// sheet's shirt + hair colours, hair shown as a cap over the head.
fn sprite_npc(look: ((u8, u8, u8), (u8, u8, u8)), step: bool) -> Buffer {
    let (shirt, hair) = look;
    let mut b = Buffer::new(12, 18);
    ellipse(&mut b, 6, 4, 4, 4, 230, 190, 150); // head
    ellipse(&mut b, 6, 3, 4, 3, hair.0, hair.1, hair.2); // hair
    b.rect(3, 8, 6, 6, shirt.0, shirt.1, shirt.2); // shirt
    if step {
        b.rect(3, 14, 2, 4, 60, 60, 80);
        b.rect(7, 14, 2, 4, 60, 60, 80);
    } else {
        b.rect(3, 14, 6, 4, 60, 60, 80);
    }
    b
}

/// A small hen: white body, red comb, orange beak, tiny feet.
fn sprite_chicken(step: bool) -> Buffer {
    let mut b = Buffer::new(10, 9);
    ellipse(&mut b, 5, 5, 4, 3, 245, 244, 236); // body
    ellipse(&mut b, 7, 3, 2, 2, 245, 244, 236); // head
    b.rect(6, 0, 2, 2, 220, 60, 50); // comb
    b.set(9, 4, 230, 150, 40); // beak
    b.set(8, 3, 30, 30, 30); // eye
    if step {
        b.set(3, 8, 230, 150, 40);
        b.set(6, 8, 230, 150, 40);
    } else {
        b.rect(4, 8, 3, 1, 230, 150, 40);
    }
    b
}
