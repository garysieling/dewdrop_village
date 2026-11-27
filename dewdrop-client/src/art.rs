//! Art assets: `assets/rd/<name>.png` when the retrodiffusion batch lands,
//! procedural placeholders until then so nothing is ever undrawable.
//! `Art::load` always succeeds - a missing file means "use the
//! placeholder", matching game2's fallback rule.

use dewdrop_core::engine::Buffer;
use dewdrop_core::session::{Dir, TILE};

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
        }
    }

    /// Strip cell for a facing + gait (RD order up/left/down/right).
    fn dir_frame<'a>(frames: &'a [Buffer], facing: Dir, moving: bool, tick: u64) -> &'a Buffer {
        let d = match facing {
            Dir::Up => 0,
            Dir::Left => 1,
            Dir::Down => 2,
            Dir::Right => 3,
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
