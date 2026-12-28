//! Art assets: `assets/rd/<name>.png` when the retrodiffusion batch lands,
//! procedural placeholders until then so nothing is ever undrawable.
//! `Art::load` always succeeds - a missing file means "use the
//! placeholder", matching game2's fallback rule.

use dewdrop_core::engine::Buffer;
use dewdrop_core::session::{Dir, Ground, Look, TILE};

/// Named sprite sets the view asks for.
pub struct Art {
    /// Ground tile textures, variants per `Ground` slot (see
    /// `ground_index`): `tiles[ground_index(g)]` is a list of 16x16
    /// tiles the view cycles through by jitter. Empty slot = the
    /// procedural flat colour still draws.
    pub tiles: Vec<Vec<Buffer>>,
    pub house: Buffer,
    pub coop: Buffer,
    pub well: Buffer,
    pub tree: Buffer,
    pub rock: Buffer,
    pub fence: Buffer,
    pub pet_bowl: Buffer,
    pub seed_box: Buffer,
    /// The overnight shipping crate
    pub ship_box: Buffer,
    pub bush: Buffer,
    /// The closed farm gate over an exit gap
    pub gate: Buffer,
    /// A village storefront
    pub shop: Buffer,
    /// Rin's furniture store - same bones, warmer awning
    pub furniture: Buffer,
    /// Villager homes - one themed sprite per household (#56), indexed
    /// by position in `setup::VILLAGE_HOUSES`
    pub village_houses: [Buffer; 6],
    /// A little trash can out front of each village house
    pub trash_can: Buffer,
    /// The requests board on the plaza
    pub notice_board: Buffer,
    pub bed: Buffer,
    /// Walk frames: 16 cells (4 dirs x 4 frames, RD order up/left/down/right)
    /// when assets/rd/player-walk.png exists, else the 2-frame procedural
    /// (idle, step) pair.
    pub player: Vec<Buffer>,
    /// Villager walk strips by name ("marigold"), same 16-cell layout -
    /// loaded from assets/rd/<name>-walk.png when the file exists.
    pub npc_strips: std::collections::HashMap<String, Vec<Buffer>>,
    /// Pre-rendered palette figures (idle, step) for villagers without a
    /// strip - built once so `npc_frame` can hand out references.
    /// Per look: 4 facings x [stand, step]
    pub npc_figs: Vec<[[Buffer; 2]; 4]>,
    /// The coop chickens [white stand, white step, brown stand, brown
    /// step] - `variant` picks the colourway (Mary's pasture hens too)
    pub critter: [Buffer; 4],
    /// A chick - smaller and yellower than the hen
    pub chick: [Buffer; 2],
    /// A duck (Mary's farm, #25) - white body, orange bill
    pub duck: [Buffer; 2],
    /// Mary's pasture mammals (#53) [stand, step]
    pub goat: [Buffer; 2],
    pub cow: [Buffer; 2],
    pub sheep: [Buffer; 2],
    /// A store's trading counter (#55) - wide wooden counter, top shelf
    pub counter: Buffer,
    /// Indoor decor (#54): table, potted plant, lamp - `view` picks
    /// one per `StructKind::Decor` by tile position
    pub decor: [Buffer; 3],
    /// Generated pet sprites `pets[kind][variant]` (kind 0 unused, kinds
    /// 1-4 = parrot/dog/cat/horse per `Look::pet`). Missing slots fall
    /// back to the procedural `pet_sprite`.
    pub pets: [[Option<Buffer>; 4]; 5],
    /// Generated hat overlays for the paper doll, index = `Look::hat`
    /// (0 = none). Composited by `Art::figure` over the hair.
    pub hats: [Option<Buffer>; 4],
    /// Generated farmer-look strips (#48): canonical-color 16-cell walk
    /// strips keyed by (gender, top style, top pattern, bottom style).
    /// `Art::figure` retints one to the picker's `Look` on the fly; a
    /// missing key falls back to the procedural doll.
    pub pd: std::collections::HashMap<(u8, u8, u8, u8), PdStrip>,
}

/// One generated farmer-look strip: 16 walk cells plus the mean
/// luminance of each recolourable region, measured once at load so
/// `figure` can map canonical colours onto any `Look` palette.
pub struct PdStrip {
    pub cells: Vec<Buffer>,
    /// mean luminance per `PdRegion`, summed over all 16 cells
    pub lum: [f32; 6],
}

/// Recolourable regions of a paper-doll cell, in `PdStrip::lum` and
/// `pd_recolor`'s target order: hair, top, bottom, shoes, skin, ink.
const PD_TOP: usize = 1;
const PD_SKIN: usize = 4;
const PD_INK: usize = 5;

/// Canonical colours the pd prompts generate: red top, blue bottom,
/// white shoes, brown hair, tan skin, dark ink - plus darker shade
/// anchors so generated shadow pixels still land in their region
/// instead of falling into ink. Each pixel is assigned to the nearest
/// anchor inside its body band, then retinted.
const HAIR_C: (u8, u8, u8) = (105, 70, 42);
const HAIR_DK: (u8, u8, u8) = (62, 42, 26);
const TOP_C: (u8, u8, u8) = (198, 52, 52);
const TOP_DK: (u8, u8, u8) = (125, 32, 32);
const BOTTOM_C: (u8, u8, u8) = (58, 88, 185);
const BOTTOM_DK: (u8, u8, u8) = (32, 52, 115);
const SHOES_C: (u8, u8, u8) = (238, 238, 232);
const SKIN_C: (u8, u8, u8) = (226, 186, 150);
const INK_C: (u8, u8, u8) = (48, 42, 40);

/// (region, anchor) candidates per body band: head / torso / legs / feet.
const PD_CANDIDATES: [&[(usize, (u8, u8, u8))]; 4] = [
    &[(0, HAIR_C), (0, HAIR_DK), (4, SKIN_C), (5, INK_C)],
    &[(0, HAIR_C), (0, HAIR_DK), (1, TOP_C), (1, TOP_DK), (4, SKIN_C), (5, INK_C)],
    &[(0, HAIR_C), (0, HAIR_DK), (1, TOP_C), (1, TOP_DK),
      (2, BOTTOM_C), (2, BOTTOM_DK), (4, SKIN_C), (5, INK_C)],
    &[(3, SHOES_C), (4, SKIN_C), (5, INK_C)],
];

/// y bands on the 24x30 walk cell: head / torso / legs / feet.
fn pd_band(y: usize) -> usize {
    match y {
        0..11 => 0,
        11..19 => 1,
        19..24 => 2,
        _ => 3,
    }
}

fn pd_dist2(a: (u8, u8, u8), b: (u8, u8, u8)) -> u32 {
    let d = |x: u8, y: u8| (x as i32 - y as i32).pow(2) as u32;
    d(a.0, b.0) + d(a.1, b.1) + d(a.2, b.2)
}

/// Which region a pixel belongs to: nearest canonical anchor within its
/// body band. Near-white cloth pixels count as the garment colour so
/// generated stripe/dot/heart patterns retint with the top.
fn pd_region(_x: usize, y: usize, r: u8, g: u8, b: u8) -> usize {
    let c = (r, g, b);
    let mut best = PD_INK;
    let mut bd = u32::MAX;
    for &(reg, a) in PD_CANDIDATES[pd_band(y)] {
        let dd = pd_dist2(c, a);
        if dd < bd { bd = dd; best = reg; }
    }
    // near-white cloth in the torso band is a top pattern, not skin
    if best == PD_SKIN && y >= 11 && y < 19 && r.min(g).min(b) > 200 {
        return PD_TOP;
    }
    best
}

fn pd_lum(r: u8, g: u8, b: u8) -> f32 {
    (r as f32 * 0.3 + g as f32 * 0.6 + b as f32 * 0.1) / 255.0
}

/// Measure each region's mean luminance across a strip's 16 cells.
fn pd_means(cells: &[Buffer]) -> [f32; 6] {
    let mut sum = [0f32; 6];
    let mut n = [0u32; 6];
    for cell in cells {
        for y in 0..cell.height {
            for x in 0..cell.width {
                let i = (y * cell.width + x) * 4;
                if cell.pixels[i + 3] < 128 { continue; }
                let reg = pd_region(x, y, cell.pixels[i], cell.pixels[i + 1], cell.pixels[i + 2]);
                sum[reg] += pd_lum(cell.pixels[i], cell.pixels[i + 1], cell.pixels[i + 2]);
                n[reg] += 1;
            }
        }
    }
    let mut out = [1f32; 6];
    for r in 0..6 {
        if n[r] > 0 { out[r] = sum[r] / n[r] as f32; }
    }
    out
}

/// Retint one canonical cell to the look's palette: each region's pixels
/// scale the target colour by their luminance relative to the region's
/// strip mean, so generated shading survives the colour swap. Ink
/// (outlines, eyes) keeps its canonical dark.
fn pd_recolor(cell: &Buffer, look: &Look, lum: &[f32; 6]) -> Buffer {
    let targets = [
        HAIR_RGB[look.hair as usize % HAIR_RGB.len()],
        TOP_RGB[look.top_color as usize % TOP_RGB.len()],
        BOTTOM_RGB[look.bottom_color as usize % BOTTOM_RGB.len()],
        SHOE_RGB[look.shoe_color as usize % SHOE_RGB.len()],
        SKIN_RGB[look.skin as usize % SKIN_RGB.len()],
        INK_C,
    ];
    let mut out = cell.clone();
    for y in 0..cell.height {
        for x in 0..cell.width {
            let i = (y * cell.width + x) * 4;
            if cell.pixels[i + 3] == 0 { continue; }
            let reg = pd_region(x, y, cell.pixels[i], cell.pixels[i + 1], cell.pixels[i + 2]);
            if reg == PD_INK { continue; }
            let (tr, tg, tb) = targets[reg];
            let k = (pd_lum(cell.pixels[i], cell.pixels[i + 1], cell.pixels[i + 2])
                / lum[reg].max(0.05))
                .clamp(0.35, 1.35);
            out.pixels[i] = (tr as f32 * k).min(255.0) as u8;
            out.pixels[i + 1] = (tg as f32 * k).min(255.0) as u8;
            out.pixels[i + 2] = (tb as f32 * k).min(255.0) as u8;
        }
    }
    out
}

/// The cell width rd_walk_strip.py writes strips at (height = strip height).
pub const WALK_CELL_W: usize = 24;

/// Where a generated hat sprite's top lands in the 16x24 figure cell
/// (negative = clipped by the cell edge, like a brim over the crown).
const HAT_Y: i32 = -1;

/// Hat anchor on the 24x30 generated paper-doll cell (scale 2).
const PD_HAT_Y: i32 = -4;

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

fn decode_png(data: &[u8]) -> Option<Buffer> {
    use std::io::Cursor;
    let mut dec = png::Decoder::new(Cursor::new(data));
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

fn load_png(path: &str) -> Option<Buffer> {
    decode_png(&std::fs::read(path).ok()?)
}

/// The whole assets/rd directory compiled in - the wasm page has no
/// filesystem, so `load_named` reads these bytes instead of files.
#[cfg(target_arch = "wasm32")]
const EMBEDDED: &[(&str, &[u8])] = &[
    ("adrian-walk.png", include_bytes!("../../assets/rd/adrian-walk.png")),
    ("austin-walk.png", include_bytes!("../../assets/rd/austin-walk.png")),
    ("bed.png", include_bytes!("../../assets/rd/bed.png")),
    ("bush.png", include_bytes!("../../assets/rd/bush.png")),
    ("carlee-walk.png", include_bytes!("../../assets/rd/carlee-walk.png")),
    ("cleo-walk.png", include_bytes!("../../assets/rd/cleo-walk.png")),
    ("coop.png", include_bytes!("../../assets/rd/coop.png")),
    ("fence.png", include_bytes!("../../assets/rd/fence.png")),
    ("furniture.png", include_bytes!("../../assets/rd/furniture.png")),
    ("hat-beanie.png", include_bytes!("../../assets/rd/hat-beanie.png")),
    ("hat-cap.png", include_bytes!("../../assets/rd/hat-cap.png")),
    ("hat-straw.png", include_bytes!("../../assets/rd/hat-straw.png")),
    ("haveir-walk.png", include_bytes!("../../assets/rd/haveir-walk.png")),
    ("house.png", include_bytes!("../../assets/rd/house.png")),
    ("jackson-walk.png", include_bytes!("../../assets/rd/jackson-walk.png")),
    ("jerry-walk.png", include_bytes!("../../assets/rd/jerry-walk.png")),
    ("josh-walk.png", include_bytes!("../../assets/rd/josh-walk.png")),
    ("lena-walk.png", include_bytes!("../../assets/rd/lena-walk.png")),
    ("marigold-walk.png", include_bytes!("../../assets/rd/marigold-walk.png")),
    ("mary-walk.png", include_bytes!("../../assets/rd/mary-walk.png")),
    ("nina-walk.png", include_bytes!("../../assets/rd/nina-walk.png")),
    ("nora-walk.png", include_bytes!("../../assets/rd/nora-walk.png")),
    ("notice_board.png", include_bytes!("../../assets/rd/notice_board.png")),
    ("olivia-walk.png", include_bytes!("../../assets/rd/olivia-walk.png")),
    ("pd-boy-dress-dots-jeans.png", include_bytes!("../../assets/rd/pd-boy-dress-dots-jeans.png")),
    ("pd-boy-dress-dots-shorts.png", include_bytes!("../../assets/rd/pd-boy-dress-dots-shorts.png")),
    ("pd-boy-dress-dots-skirt.png", include_bytes!("../../assets/rd/pd-boy-dress-dots-skirt.png")),
    ("pd-boy-dress-dots-trousers.png", include_bytes!("../../assets/rd/pd-boy-dress-dots-trousers.png")),
    ("pd-boy-dress-hearts-jeans.png", include_bytes!("../../assets/rd/pd-boy-dress-hearts-jeans.png")),
    ("pd-boy-dress-hearts-shorts.png", include_bytes!("../../assets/rd/pd-boy-dress-hearts-shorts.png")),
    ("pd-boy-dress-hearts-skirt.png", include_bytes!("../../assets/rd/pd-boy-dress-hearts-skirt.png")),
    ("pd-boy-dress-hearts-trousers.png", include_bytes!("../../assets/rd/pd-boy-dress-hearts-trousers.png")),
    ("pd-boy-dress-none-jeans.png", include_bytes!("../../assets/rd/pd-boy-dress-none-jeans.png")),
    ("pd-boy-dress-none-shorts.png", include_bytes!("../../assets/rd/pd-boy-dress-none-shorts.png")),
    ("pd-boy-dress-none-skirt.png", include_bytes!("../../assets/rd/pd-boy-dress-none-skirt.png")),
    ("pd-boy-dress-none-trousers.png", include_bytes!("../../assets/rd/pd-boy-dress-none-trousers.png")),
    ("pd-boy-dress-stripes-jeans.png", include_bytes!("../../assets/rd/pd-boy-dress-stripes-jeans.png")),
    ("pd-boy-dress-stripes-shorts.png", include_bytes!("../../assets/rd/pd-boy-dress-stripes-shorts.png")),
    ("pd-boy-dress-stripes-skirt.png", include_bytes!("../../assets/rd/pd-boy-dress-stripes-skirt.png")),
    ("pd-boy-dress-stripes-trousers.png", include_bytes!("../../assets/rd/pd-boy-dress-stripes-trousers.png")),
    ("pd-boy-ovr-dots-jeans.png", include_bytes!("../../assets/rd/pd-boy-ovr-dots-jeans.png")),
    ("pd-boy-ovr-hearts-jeans.png", include_bytes!("../../assets/rd/pd-boy-ovr-hearts-jeans.png")),
    ("pd-boy-ovr-none-jeans.png", include_bytes!("../../assets/rd/pd-boy-ovr-none-jeans.png")),
    ("pd-boy-ovr-stripes-jeans.png", include_bytes!("../../assets/rd/pd-boy-ovr-stripes-jeans.png")),
    ("pd-boy-tank-dots-jeans.png", include_bytes!("../../assets/rd/pd-boy-tank-dots-jeans.png")),
    ("pd-boy-tank-dots-shorts.png", include_bytes!("../../assets/rd/pd-boy-tank-dots-shorts.png")),
    ("pd-boy-tank-dots-skirt.png", include_bytes!("../../assets/rd/pd-boy-tank-dots-skirt.png")),
    ("pd-boy-tank-dots-trousers.png", include_bytes!("../../assets/rd/pd-boy-tank-dots-trousers.png")),
    ("pd-boy-tank-hearts-jeans.png", include_bytes!("../../assets/rd/pd-boy-tank-hearts-jeans.png")),
    ("pd-boy-tank-hearts-shorts.png", include_bytes!("../../assets/rd/pd-boy-tank-hearts-shorts.png")),
    ("pd-boy-tank-hearts-skirt.png", include_bytes!("../../assets/rd/pd-boy-tank-hearts-skirt.png")),
    ("pd-boy-tank-hearts-trousers.png", include_bytes!("../../assets/rd/pd-boy-tank-hearts-trousers.png")),
    ("pd-boy-tank-none-jeans.png", include_bytes!("../../assets/rd/pd-boy-tank-none-jeans.png")),
    ("pd-boy-tank-none-shorts.png", include_bytes!("../../assets/rd/pd-boy-tank-none-shorts.png")),
    ("pd-boy-tank-none-skirt.png", include_bytes!("../../assets/rd/pd-boy-tank-none-skirt.png")),
    ("pd-boy-tank-none-trousers.png", include_bytes!("../../assets/rd/pd-boy-tank-none-trousers.png")),
    ("pd-boy-tank-stripes-jeans.png", include_bytes!("../../assets/rd/pd-boy-tank-stripes-jeans.png")),
    ("pd-boy-tank-stripes-shorts.png", include_bytes!("../../assets/rd/pd-boy-tank-stripes-shorts.png")),
    ("pd-boy-tank-stripes-skirt.png", include_bytes!("../../assets/rd/pd-boy-tank-stripes-skirt.png")),
    ("pd-boy-tank-stripes-trousers.png", include_bytes!("../../assets/rd/pd-boy-tank-stripes-trousers.png")),
    ("pd-boy-tee-dots-jeans.png", include_bytes!("../../assets/rd/pd-boy-tee-dots-jeans.png")),
    ("pd-boy-tee-dots-shorts.png", include_bytes!("../../assets/rd/pd-boy-tee-dots-shorts.png")),
    ("pd-boy-tee-dots-skirt.png", include_bytes!("../../assets/rd/pd-boy-tee-dots-skirt.png")),
    ("pd-boy-tee-dots-trousers.png", include_bytes!("../../assets/rd/pd-boy-tee-dots-trousers.png")),
    ("pd-boy-tee-hearts-jeans.png", include_bytes!("../../assets/rd/pd-boy-tee-hearts-jeans.png")),
    ("pd-boy-tee-hearts-shorts.png", include_bytes!("../../assets/rd/pd-boy-tee-hearts-shorts.png")),
    ("pd-boy-tee-hearts-skirt.png", include_bytes!("../../assets/rd/pd-boy-tee-hearts-skirt.png")),
    ("pd-boy-tee-hearts-trousers.png", include_bytes!("../../assets/rd/pd-boy-tee-hearts-trousers.png")),
    ("pd-boy-tee-none-jeans.png", include_bytes!("../../assets/rd/pd-boy-tee-none-jeans.png")),
    ("pd-boy-tee-none-shorts.png", include_bytes!("../../assets/rd/pd-boy-tee-none-shorts.png")),
    ("pd-boy-tee-none-skirt.png", include_bytes!("../../assets/rd/pd-boy-tee-none-skirt.png")),
    ("pd-boy-tee-none-trousers.png", include_bytes!("../../assets/rd/pd-boy-tee-none-trousers.png")),
    ("pd-boy-tee-stripes-jeans.png", include_bytes!("../../assets/rd/pd-boy-tee-stripes-jeans.png")),
    ("pd-boy-tee-stripes-shorts.png", include_bytes!("../../assets/rd/pd-boy-tee-stripes-shorts.png")),
    ("pd-boy-tee-stripes-skirt.png", include_bytes!("../../assets/rd/pd-boy-tee-stripes-skirt.png")),
    ("pd-boy-tee-stripes-trousers.png", include_bytes!("../../assets/rd/pd-boy-tee-stripes-trousers.png")),
    ("pd-girl-dress-dots-jeans.png", include_bytes!("../../assets/rd/pd-girl-dress-dots-jeans.png")),
    ("pd-girl-dress-dots-shorts.png", include_bytes!("../../assets/rd/pd-girl-dress-dots-shorts.png")),
    ("pd-girl-dress-dots-skirt.png", include_bytes!("../../assets/rd/pd-girl-dress-dots-skirt.png")),
    ("pd-girl-dress-dots-trousers.png", include_bytes!("../../assets/rd/pd-girl-dress-dots-trousers.png")),
    ("pd-girl-dress-hearts-jeans.png", include_bytes!("../../assets/rd/pd-girl-dress-hearts-jeans.png")),
    ("pd-girl-dress-hearts-shorts.png", include_bytes!("../../assets/rd/pd-girl-dress-hearts-shorts.png")),
    ("pd-girl-dress-hearts-skirt.png", include_bytes!("../../assets/rd/pd-girl-dress-hearts-skirt.png")),
    ("pd-girl-dress-hearts-trousers.png", include_bytes!("../../assets/rd/pd-girl-dress-hearts-trousers.png")),
    ("pd-girl-dress-none-jeans.png", include_bytes!("../../assets/rd/pd-girl-dress-none-jeans.png")),
    ("pd-girl-dress-none-shorts.png", include_bytes!("../../assets/rd/pd-girl-dress-none-shorts.png")),
    ("pd-girl-dress-none-skirt.png", include_bytes!("../../assets/rd/pd-girl-dress-none-skirt.png")),
    ("pd-girl-dress-none-trousers.png", include_bytes!("../../assets/rd/pd-girl-dress-none-trousers.png")),
    ("pd-girl-dress-stripes-jeans.png", include_bytes!("../../assets/rd/pd-girl-dress-stripes-jeans.png")),
    ("pd-girl-dress-stripes-shorts.png", include_bytes!("../../assets/rd/pd-girl-dress-stripes-shorts.png")),
    ("pd-girl-dress-stripes-skirt.png", include_bytes!("../../assets/rd/pd-girl-dress-stripes-skirt.png")),
    ("pd-girl-dress-stripes-trousers.png", include_bytes!("../../assets/rd/pd-girl-dress-stripes-trousers.png")),
    ("pd-girl-ovr-dots-jeans.png", include_bytes!("../../assets/rd/pd-girl-ovr-dots-jeans.png")),
    ("pd-girl-ovr-hearts-jeans.png", include_bytes!("../../assets/rd/pd-girl-ovr-hearts-jeans.png")),
    ("pd-girl-ovr-none-jeans.png", include_bytes!("../../assets/rd/pd-girl-ovr-none-jeans.png")),
    ("pd-girl-ovr-stripes-jeans.png", include_bytes!("../../assets/rd/pd-girl-ovr-stripes-jeans.png")),
    ("pd-girl-tank-dots-jeans.png", include_bytes!("../../assets/rd/pd-girl-tank-dots-jeans.png")),
    ("pd-girl-tank-dots-shorts.png", include_bytes!("../../assets/rd/pd-girl-tank-dots-shorts.png")),
    ("pd-girl-tank-dots-skirt.png", include_bytes!("../../assets/rd/pd-girl-tank-dots-skirt.png")),
    ("pd-girl-tank-dots-trousers.png", include_bytes!("../../assets/rd/pd-girl-tank-dots-trousers.png")),
    ("pd-girl-tank-hearts-jeans.png", include_bytes!("../../assets/rd/pd-girl-tank-hearts-jeans.png")),
    ("pd-girl-tank-hearts-shorts.png", include_bytes!("../../assets/rd/pd-girl-tank-hearts-shorts.png")),
    ("pd-girl-tank-hearts-skirt.png", include_bytes!("../../assets/rd/pd-girl-tank-hearts-skirt.png")),
    ("pd-girl-tank-hearts-trousers.png", include_bytes!("../../assets/rd/pd-girl-tank-hearts-trousers.png")),
    ("pd-girl-tank-none-jeans.png", include_bytes!("../../assets/rd/pd-girl-tank-none-jeans.png")),
    ("pd-girl-tank-none-shorts.png", include_bytes!("../../assets/rd/pd-girl-tank-none-shorts.png")),
    ("pd-girl-tank-none-skirt.png", include_bytes!("../../assets/rd/pd-girl-tank-none-skirt.png")),
    ("pd-girl-tank-none-trousers.png", include_bytes!("../../assets/rd/pd-girl-tank-none-trousers.png")),
    ("pd-girl-tank-stripes-jeans.png", include_bytes!("../../assets/rd/pd-girl-tank-stripes-jeans.png")),
    ("pd-girl-tank-stripes-shorts.png", include_bytes!("../../assets/rd/pd-girl-tank-stripes-shorts.png")),
    ("pd-girl-tank-stripes-skirt.png", include_bytes!("../../assets/rd/pd-girl-tank-stripes-skirt.png")),
    ("pd-girl-tank-stripes-trousers.png", include_bytes!("../../assets/rd/pd-girl-tank-stripes-trousers.png")),
    ("pd-girl-tee-dots-jeans.png", include_bytes!("../../assets/rd/pd-girl-tee-dots-jeans.png")),
    ("pd-girl-tee-dots-shorts.png", include_bytes!("../../assets/rd/pd-girl-tee-dots-shorts.png")),
    ("pd-girl-tee-dots-skirt.png", include_bytes!("../../assets/rd/pd-girl-tee-dots-skirt.png")),
    ("pd-girl-tee-dots-trousers.png", include_bytes!("../../assets/rd/pd-girl-tee-dots-trousers.png")),
    ("pd-girl-tee-hearts-jeans.png", include_bytes!("../../assets/rd/pd-girl-tee-hearts-jeans.png")),
    ("pd-girl-tee-hearts-shorts.png", include_bytes!("../../assets/rd/pd-girl-tee-hearts-shorts.png")),
    ("pd-girl-tee-hearts-skirt.png", include_bytes!("../../assets/rd/pd-girl-tee-hearts-skirt.png")),
    ("pd-girl-tee-hearts-trousers.png", include_bytes!("../../assets/rd/pd-girl-tee-hearts-trousers.png")),
    ("pd-girl-tee-none-jeans.png", include_bytes!("../../assets/rd/pd-girl-tee-none-jeans.png")),
    ("pd-girl-tee-none-shorts.png", include_bytes!("../../assets/rd/pd-girl-tee-none-shorts.png")),
    ("pd-girl-tee-none-skirt.png", include_bytes!("../../assets/rd/pd-girl-tee-none-skirt.png")),
    ("pd-girl-tee-none-trousers.png", include_bytes!("../../assets/rd/pd-girl-tee-none-trousers.png")),
    ("pd-girl-tee-stripes-jeans.png", include_bytes!("../../assets/rd/pd-girl-tee-stripes-jeans.png")),
    ("pd-girl-tee-stripes-shorts.png", include_bytes!("../../assets/rd/pd-girl-tee-stripes-shorts.png")),
    ("pd-girl-tee-stripes-skirt.png", include_bytes!("../../assets/rd/pd-girl-tee-stripes-skirt.png")),
    ("pd-girl-tee-stripes-trousers.png", include_bytes!("../../assets/rd/pd-girl-tee-stripes-trousers.png")),
    ("pet-cat-0.png", include_bytes!("../../assets/rd/pet-cat-0.png")),
    ("pet-cat-1.png", include_bytes!("../../assets/rd/pet-cat-1.png")),
    ("pet-cat-2.png", include_bytes!("../../assets/rd/pet-cat-2.png")),
    ("pet-cat-3.png", include_bytes!("../../assets/rd/pet-cat-3.png")),
    ("pet-dog-0.png", include_bytes!("../../assets/rd/pet-dog-0.png")),
    ("pet-dog-1.png", include_bytes!("../../assets/rd/pet-dog-1.png")),
    ("pet-dog-2.png", include_bytes!("../../assets/rd/pet-dog-2.png")),
    ("pet-dog-3.png", include_bytes!("../../assets/rd/pet-dog-3.png")),
    ("pet-horse-0.png", include_bytes!("../../assets/rd/pet-horse-0.png")),
    ("pet-horse-1.png", include_bytes!("../../assets/rd/pet-horse-1.png")),
    ("pet-horse-2.png", include_bytes!("../../assets/rd/pet-horse-2.png")),
    ("pet-horse-3.png", include_bytes!("../../assets/rd/pet-horse-3.png")),
    ("pet-parrot-0.png", include_bytes!("../../assets/rd/pet-parrot-0.png")),
    ("pet-parrot-1.png", include_bytes!("../../assets/rd/pet-parrot-1.png")),
    ("pet-parrot-2.png", include_bytes!("../../assets/rd/pet-parrot-2.png")),
    ("pet-parrot-3.png", include_bytes!("../../assets/rd/pet-parrot-3.png")),
    ("pet_bowl.png", include_bytes!("../../assets/rd/pet_bowl.png")),
    ("player-walk.png", include_bytes!("../../assets/rd/player-walk.png")),
    ("raina-walk.png", include_bytes!("../../assets/rd/raina-walk.png")),
    ("ria-walk.png", include_bytes!("../../assets/rd/ria-walk.png")),
    ("rock.png", include_bytes!("../../assets/rd/rock.png")),
    ("seed_box.png", include_bytes!("../../assets/rd/seed_box.png")),
    ("shop.png", include_bytes!("../../assets/rd/shop.png")),
    ("tile-grass-0.png", include_bytes!("../../assets/rd/tile-grass-0.png")),
    ("tile-grass-1.png", include_bytes!("../../assets/rd/tile-grass-1.png")),
    ("tile-grass-2.png", include_bytes!("../../assets/rd/tile-grass-2.png")),
    ("tile-grass-3.png", include_bytes!("../../assets/rd/tile-grass-3.png")),
    ("tile-path-0.png", include_bytes!("../../assets/rd/tile-path-0.png")),
    ("tile-path-1.png", include_bytes!("../../assets/rd/tile-path-1.png")),
    ("tile-path-2.png", include_bytes!("../../assets/rd/tile-path-2.png")),
    ("tile-path-3.png", include_bytes!("../../assets/rd/tile-path-3.png")),
    ("tile-sand-0.png", include_bytes!("../../assets/rd/tile-sand-0.png")),
    ("tile-sand-1.png", include_bytes!("../../assets/rd/tile-sand-1.png")),
    ("tile-sand-2.png", include_bytes!("../../assets/rd/tile-sand-2.png")),
    ("tile-sand-3.png", include_bytes!("../../assets/rd/tile-sand-3.png")),
    ("tile-soil-0.png", include_bytes!("../../assets/rd/tile-soil-0.png")),
    ("tile-soil-1.png", include_bytes!("../../assets/rd/tile-soil-1.png")),
    ("tile-soil-2.png", include_bytes!("../../assets/rd/tile-soil-2.png")),
    ("tile-soil-3.png", include_bytes!("../../assets/rd/tile-soil-3.png")),
    ("tile-water-0.png", include_bytes!("../../assets/rd/tile-water-0.png")),
    ("tile-water-1.png", include_bytes!("../../assets/rd/tile-water-1.png")),
    ("tile-water-2.png", include_bytes!("../../assets/rd/tile-water-2.png")),
    ("tile-water-3.png", include_bytes!("../../assets/rd/tile-water-3.png")),
    ("tile-wood-0.png", include_bytes!("../../assets/rd/tile-wood-0.png")),
    ("tile-wood-1.png", include_bytes!("../../assets/rd/tile-wood-1.png")),
    ("tile-wood-2.png", include_bytes!("../../assets/rd/tile-wood-2.png")),
    ("tile-wood-3.png", include_bytes!("../../assets/rd/tile-wood-3.png")),
    ("tree.png", include_bytes!("../../assets/rd/tree.png")),
    ("village_house.png", include_bytes!("../../assets/rd/village_house.png")),
    ("vivian-walk.png", include_bytes!("../../assets/rd/vivian-walk.png")),
    ("well.png", include_bytes!("../../assets/rd/well.png")),
    ("wizard-walk.png", include_bytes!("../../assets/rd/wizard-walk.png")),
    ("yara-walk.png", include_bytes!("../../assets/rd/yara-walk.png")),
];

/// Fetch one file under `dir` by bare filename ("house.png", not a
/// path). Native reads the filesystem so artists can drop files in
/// without rebuilding; wasm serves the embedded table.
fn load_named(dir: &str, file: &str) -> Option<Buffer> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = dir;
        EMBEDDED.iter().find(|(n, _)| *n == file).and_then(|(_, b)| decode_png(b))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        load_png(&format!("{}/{}", dir, file))
    }
}

/// decode, else generate: the fallback rule in one place
fn asset(dir: &str, name: &str, fallback: fn() -> Buffer) -> Buffer {
    load_named(dir, &format!("{}.png", name)).unwrap_or_else(fallback)
}

/// The generated farmer-look strips (#48). Filenames encode the key:
/// `pd-<girl|boy>-<tee|dress|ovr|tank>-<none|stripes|dots|hearts>-
/// <jeans|shorts|skirt|trousers>.png`. Overalls replace the bottoms, so
/// only the jeans variant exists for them (bottom slot maps to it).
fn pd_strips(dir: &str) -> std::collections::HashMap<(u8, u8, u8, u8), PdStrip> {
    const G: [&str; 2] = ["girl", "boy"];
    const T: [&str; 4] = ["tee", "dress", "ovr", "tank"];
    const P: [&str; 4] = ["none", "stripes", "dots", "hearts"];
    const B: [&str; 4] = ["jeans", "shorts", "skirt", "trousers"];
    let mut out = std::collections::HashMap::new();
    for g in 0..2 {
        for t in 0..4 {
            for p in 0..4 {
                for b in 0..4 {
                    if t == 2 && b != 0 { continue; } // overalls: bottoms hidden
                    let name = format!("pd-{}-{}-{}-{}.png", G[g], T[t], P[p], B[b]);
                    if let Some(s) = load_named(dir, &name) {
                        let cells = slice_strip(&s, WALK_CELL_W);
                        if cells.len() >= 16 {
                            let lum = pd_means(&cells);
                            out.insert((g as u8, t as u8, p as u8, b as u8),
                                       PdStrip { cells, lum });
                        }
                    }
                }
            }
        }
    }
    out
}

/// The walk strips present in assets/rd. Native scans the directory so
/// a new strip is picked up without a code change; wasm has no fs, so
/// it walks this list against the embedded table.
fn npc_strips(dir: &str) -> std::collections::HashMap<String, Vec<Buffer>> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        return std::fs::read_dir(dir)
            .map(|rd| {
                rd.flatten()
                    .filter_map(|e| {
                        let n = e.file_name().to_string_lossy().to_string();
                        let name = n.strip_suffix("-walk.png")?;
                        (name != "player")
                            .then(|| load_named(dir, &n))
                            .flatten()
                            .map(|s| (name.to_string(), slice_strip(&s, WALK_CELL_W)))
                    })
                    .collect()
            })
            .unwrap_or_default();
    }
    #[cfg(target_arch = "wasm32")]
    {
        const NAMES: &[&str] = &[
            "adrian", "austin", "carlee", "cleo", "haveir", "jackson",
            "jerry", "josh", "lena", "marigold", "mary", "nina", "nora",
            "olivia", "ria", "raina", "vivian", "wizard", "yara",
        ];
        NAMES
            .iter()
            .filter_map(|n| {
                load_named(dir, &format!("{}-walk.png", n))
                    .map(|s| (n.to_string(), slice_strip(&s, WALK_CELL_W)))
            })
            .collect()
    }
}

/// `Ground` -> slot in `Art::tiles` (matches `view::ground_rgb` order).
pub fn ground_index(g: Ground) -> usize {
    match g {
        Ground::Grass => 0,
        Ground::Path => 1,
        Ground::Soil => 2,
        Ground::Sand => 3,
        Ground::Water => 4,
        Ground::Wood => 5,
    }
}

impl Art {
    /// Load from a directory (usually "assets/rd"); missing files fall
    /// back to the procedural sprites. `seed` reserved for future
    /// per-seed art picks. On wasm the directory is the embedded table.
    pub fn load_fs(dir: &str, _seed: u64) -> Art {
        // ground tile textures: tile-<name>-<variant>.png, up to 8 each
        let mut tiles: Vec<Vec<Buffer>> = (0..6).map(|_| Vec::new()).collect();
        for (name, gi) in [
            ("grass", 0usize), ("path", 1), ("soil", 2),
            ("sand", 3), ("water", 4), ("wood", 5),
        ] {
            for v in 0..8 {
                if let Some(b) = load_named(dir, &format!("tile-{}-{}.png", name, v)) {
                    tiles[gi].push(b);
                }
            }
        }
        Art {
            tiles,
            house: asset(dir, "house", sprite_house),
            coop: asset(dir, "coop", sprite_coop),
            well: asset(dir, "well", sprite_well),
            tree: asset(dir, "tree", sprite_tree),
            rock: asset(dir, "rock", sprite_rock),
            fence: asset(dir, "fence", sprite_fence),
            pet_bowl: asset(dir, "pet_bowl", sprite_bowl),
            seed_box: asset(dir, "seed_box", sprite_seedbox),
            ship_box: asset(dir, "ship_box", sprite_shipbox),
            bush: asset(dir, "bush", sprite_bush),
            gate: asset(dir, "gate", sprite_gate),
            shop: asset(dir, "shop", sprite_shop),
            furniture: asset(dir, "furniture", sprite_furniture),
            village_houses: std::array::from_fn(|i| {
                // the generated scan, when present, dresses the first
                // house; the other five are themed procedurals
                if i == 0 {
                    asset(dir, "village_house", || sprite_village_house_themed(0))
                } else {
                    sprite_village_house_themed(i)
                }
            }),
            trash_can: asset(dir, "trash_can", sprite_trash_can),
            notice_board: asset(dir, "notice_board", sprite_notice_board),
            bed: asset(dir, "bed", sprite_bed),
            player: load_png(&format!("{}/player-walk.png", dir))
                .map(|s| slice_strip(&s, WALK_CELL_W))
                .unwrap_or_else(|| vec![sprite_player(false), sprite_player(true)]),
            npc_strips: npc_strips(dir),
            pets: {
                const NAMES: [&str; 5] = ["", "parrot", "dog", "cat", "horse"];
                std::array::from_fn(|k| {
                    std::array::from_fn(|v| {
                        (k > 0)
                            .then(|| load_named(dir, &format!("pet-{}-{}.png", NAMES[k], v)))
                            .flatten()
                    })
                })
            },
            hats: [
                None,
                load_named(dir, "hat-straw.png"),
                load_named(dir, "hat-cap.png"),
                load_named(dir, "hat-beanie.png"),
            ],
            pd: pd_strips(dir),
            npc_figs: NPC_LOOKS
                .iter()
                .map(|l| {
                    [Dir::Up, Dir::Right, Dir::Down, Dir::Left]
                        .map(|d| [sprite_npc(*l, false, d), sprite_npc(*l, true, d)])
                })
                .collect(),
            critter: [
                sprite_chicken(false, false), sprite_chicken(true, false),
                sprite_chicken(false, true), sprite_chicken(true, true),
            ],
            chick: [sprite_chick(false), sprite_chick(true)],
            duck: [sprite_duck(false), sprite_duck(true)],
            goat: [sprite_goat(false), sprite_goat(true)],
            cow: [sprite_cow(false), sprite_cow(true)],
            sheep: [sprite_sheep(false), sprite_sheep(true)],
            counter: sprite_counter(),
            decor: [sprite_decor_table(), sprite_decor_plant(), sprite_decor_lamp()],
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
        &fig[facing as usize][(moving && (tick / 10) % 2 == 0) as usize]
    }

    /// The paper-doll cell for a look: a generated walk-strip cell
    /// retinted to the look's palette when the pd manifest has it (#48),
    /// else the procedural `figure` - with a generated hat composited on
    /// top either way (the procedural hat is skipped so the two never
    /// double-draw).
    pub fn figure(&self, look: &Look, dir: Dir, frame: u8) -> Buffer {
        // overalls replace the bottoms, so every bottom choice shares
        // the jeans strip (the only one generated for them). Top slot
        // 4 is the skirt-top added in #51 - no strip exists for it, so
        // it falls through to the procedural doll like any missing key.
        let top = look.top % 5;
        let bot = if top == 2 { 0 } else { look.bottom % 4 };
        let key = (look.gender, top, look.top_pattern % 4, bot);
        // rainbow hair is multi-strand in the procedural doll; a flat
        // recolor can't reproduce it, so those looks keep it too
        let pd = if look.hair == 6 { None } else { self.pd.get(&key) };
        let mut b = if let Some(pd) = pd {
            // cells sit in dir_frame's block order: up, right, down, left
            let block = match dir {
                Dir::Up => 0,
                Dir::Right => 1,
                Dir::Down => 2,
                Dir::Left => 3,
            };
            let cell = &pd.cells[block * 4 + (frame % 4) as usize];
            pd_recolor(cell, look, &pd.lum)
        } else {
            let mut bare = *look;
            bare.hat = 0;
            figure(&bare, dir, frame)
        };
        if let Some(hat) = self.hats.get(look.hat as usize).and_then(|h| h.as_ref()) {
            // mirrored for left so a cap brim points the way the
            // farmer walks; the 24x30 generated cell gets a bigger hat
            let src = if dir == Dir::Left { flip_h(hat) } else { hat.clone() };
            if b.width == WALK_CELL_W {
                b.blit_scaled(&src, 12 - src.width as i32, PD_HAT_Y, 2.0);
            } else {
                let hx = 8 - src.width as i32 / 2;
                b.blit_from(&src, 0, 0, hx, HAT_Y, src.width as i32, src.height as i32);
            }
        }
        b
    }

    /// Rebuild the player's 16-cell walk strip for a chosen look - the
    /// picker's paper doll replaces whatever strip `load` found. Cells
    /// sit in `dir_frame`'s block order (up, right, down, left) so
    /// `player_frame` finds them.
    pub fn set_player_look(&mut self, look: &Look) {
        let mut cells = Vec::with_capacity(16);
        for d in 0..4 {
            let dir = [Dir::Up, Dir::Right, Dir::Down, Dir::Left][d];
            for f in 0..4 {
                cells.push(self.figure(look, dir, f as u8));
            }
        }
        self.player = cells;
    }

    /// The pet for a look: generated art when loaded (mirrored for left),
    /// else the procedural placeholder.
    pub fn pet_sprite(&self, kind: u8, variant: u8, dir: Dir) -> Buffer {
        if let Some(b) = self
            .pets
            .get(kind as usize)
            .and_then(|v| v.get(variant as usize % 4))
            .and_then(|o| o.as_ref())
        {
            return if dir == Dir::Left { flip_h(b) } else { b.clone() };
        }
        pet_sprite(kind, variant, dir)
    }
}

// ---- the paper doll -----------------------------------------------------
// The picker's color tables; `session::LOOK_OPTIONS` holds the counts and
// `session::LOOK_LABELS` the names. Style lives in `figure`'s drawing.

/// rgb palettes for the color-bearing slots.
const SKIN_RGB: &[(u8, u8, u8)] = &[
    (250, 222, 190), (228, 178, 132), (168, 114, 70), (104, 66, 44),
];
const HAIR_RGB: &[(u8, u8, u8)] = &[
    (74, 48, 30), (26, 20, 22), (216, 178, 84), (178, 68, 40),
    (60, 150, 90), (150, 90, 190), (240, 120, 190), // last = rainbow base
];
/// Strand colours for rainbow hair (index 6) - cycles by pixel.
const RAINBOW_HAIR: &[(u8, u8, u8)] = &[
    (235, 80, 80), (240, 170, 60), (240, 220, 80),
    (90, 190, 90), (90, 150, 230), (170, 100, 210),
];
const HAT_RGB: &[(u8, u8, u8)] = &[
    (0, 0, 0), (222, 196, 122), (64, 116, 196), (186, 64, 74),
];
const TOP_RGB: &[(u8, u8, u8)] = &[
    (70, 110, 170), (198, 70, 70), (66, 158, 90), (218, 188, 78),
    (150, 84, 178), (238, 236, 230), (44, 160, 170), (230, 122, 60),
];
const BOTTOM_RGB: &[(u8, u8, u8)] = &[
    (58, 62, 86), (88, 64, 44), (48, 48, 56), (120, 80, 150),
    (62, 92, 62), (176, 84, 110),
];
const SHOE_RGB: &[(u8, u8, u8)] = &[
    (92, 62, 40), (224, 222, 216), (172, 128, 80), (170, 52, 52),
    (54, 112, 62), (238, 200, 66),
];
const EYE_RGB: &[(u8, u8, u8)] = &[
    (60, 38, 24), (40, 90, 180), (50, 130, 70), (140, 100, 40),
];

/// The rgb palette behind a look slot's color index: slot 7 paints the
/// top, slot 10 the bottom, slot 13 the shoes. The pickers draw these
/// as tap-able swatches.
pub fn palette_rgb(slot: usize) -> &'static [(u8, u8, u8)] {
    match slot {
        7 => TOP_RGB,
        10 => BOTTOM_RGB,
        13 => SHOE_RGB,
        _ => &[],
    }
}

/// A darker shade of a cloth color, for pattern lines.
fn shade(c: (u8, u8, u8), f: u8) -> (u8, u8, u8) {
    let d = |v: u8| ((v as u16 * f as u16) / 100) as u8;
    (d(c.0), d(c.1), d(c.2))
}

/// 16x24 paper-doll cell for the player - the picker's look drawn as a
/// little farmer. `frame` 0 stands, 1-3 stride; `dir` shifts the hair and
/// face so each way reads.
pub fn figure(look: &Look, dir: Dir, frame: u8) -> Buffer {
    let at = |t: &[(u8, u8, u8)], i: u8| t[i as usize % t.len()];
    let (skin, hair) = (at(SKIN_RGB, look.skin), at(HAIR_RGB, look.hair));
    let (top, bot) = (at(TOP_RGB, look.top_color), at(BOTTOM_RGB, look.bottom_color));
    let (shoes, eyes) = (at(SHOE_RGB, look.shoe_color), at(EYE_RGB, look.eyes));
    // rainbow hair (the last colour index) repaints every hair pixel
    // at the end - base and strand shades both cycle the spectrum
    let rainbow = look.hair % HAIR_RGB.len() as u8 == HAIR_RGB.len() as u8 - 1;
    let hat = look.hat as usize % HAT_RGB.len();
    let mut b = Buffer::new(16, 24);
    let girl = look.gender == 0;
    // a dark rim + shadow shades give the flat fills some depth
    const INK: (u8, u8, u8) = (44, 34, 30);
    let hair_dk = shade(hair, 62);
    let skin_dk = shade(skin, 78);
    let top_dk = shade(top, 72);
    let bot_dk = shade(bot, 72);
    let shoe_dk = shade(shoes, 60);

    // legs: stride frames swing them apart
    let (l0, l1) = match frame % 4 {
        1 => ((4, 16, 2, 5), (10, 15, 2, 6)),
        3 => ((4, 15, 2, 6), (10, 16, 2, 5)),
        _ => ((4, 16, 2, 5), (10, 16, 2, 5)),
    };
    // bottoms: the style decides the shape, the color the fabric.
    // Full-length pants get a pelvis block and 3px legs - two bare
    // 2px columns with a shoe on top is what read as "socks" before.
    match look.bottom % 4 {
        1 => {
            // shorts: cloth to mid-leg, skin below
            b.rect(l0.0, l0.1, l0.2, 2, bot.0, bot.1, bot.2);
            b.rect(l1.0, l1.1, l1.2, 2, bot.0, bot.1, bot.2);
            b.rect(l0.0, l0.1, l0.2, 1, bot_dk.0, bot_dk.1, bot_dk.2);
            b.rect(l1.0, l1.1, l1.2, 1, bot_dk.0, bot_dk.1, bot_dk.2);
            b.rect(l0.0, l0.1 + 2, l0.2, l0.3 - 2, skin.0, skin.1, skin.2);
            b.rect(l1.0, l1.1 + 2, l1.2, l1.3 - 2, skin.0, skin.1, skin.2);
        }
        2 => {
            // skirt: a flared hem, bare legs under
            b.rect(3, 15, 10, 4, bot.0, bot.1, bot.2);
            b.rect(3, 15, 10, 1, bot_dk.0, bot_dk.1, bot_dk.2);
            b.rect(l0.0, 19, l0.2, 2, skin.0, skin.1, skin.2);
            b.rect(l1.0, 19, l1.2, 2, skin.0, skin.1, skin.2);
        }
        _ => {
            // jeans / trousers: pelvis + full-length cloth legs
            b.rect(3, 13, 10, 3, bot.0, bot.1, bot.2);
            b.rect(3, 13, 10, 1, bot_dk.0, bot_dk.1, bot_dk.2);
            for (lx, ly, _w, ll) in [l0, l1] {
                b.rect(lx - 1, ly, 4, ll, bot.0, bot.1, bot.2);
                b.rect(lx - 1, ly, 4, 1, bot_dk.0, bot_dk.1, bot_dk.2);
            }
        }
    }
    // socks: a band just above each shoe - only where the leg shows
    // (jeans and trousers already cover the ankle)
    if look.socks != 0 && matches!(look.bottom % 4, 1 | 2) {
        let sock = match look.socks {
            1 => (238, 236, 230),
            2 => (220, 90, 90),
            _ => (90, 140, 200),
        };
        for (lx, ly, _w, ll) in [l0, l1] {
            let sy = ly + ll - 2;
            b.rect(lx - 1, sy, 4, 2, sock.0, sock.1, sock.2);
            if look.socks == 2 {
                // stripes: a pale line through the band
                b.rect(lx - 1, sy + 1, 4, 1, 240, 240, 235);
            } else if look.socks == 3 {
                // polka: two dots
                b.set(lx, sy, 240, 240, 235);
                b.set(lx + 2, sy + 1, 240, 240, 235);
            }
        }
    }
    // shoes: the style shapes the foot, the colour paints it
    for (lx, ly, _w, ll) in [l0, l1] {
        let fx = lx - 1;
        let fy = ly + ll;
        match look.shoe_style % 6 {
            1 => {
                // sneakers: low top + a pale sole stripe
                b.rect(fx, fy, 4, 3, shoes.0, shoes.1, shoes.2);
                b.rect(fx, fy, 4, 1, 240, 240, 235);
            }
            2 => {
                // sandals: sole + two straps, skin shows between
                b.rect(fx, fy + 1, 4, 2, shoes.0, shoes.1, shoes.2);
                b.rect(fx, fy + 1, 1, 1, shoes.0, shoes.1, shoes.2);
                b.rect(fx + 3, fy + 1, 1, 1, shoes.0, shoes.1, shoes.2);
            }
            3 => {
                // uggs: tall fuzzy shaft, no sole line
                b.rect(fx, fy - 3, 4, 6, shoes.0, shoes.1, shoes.2);
                b.rect(fx, fy + 2, 4, 1, shade(shoes, 80).0, shade(shoes, 80).1, shade(shoes, 80).2);
            }
            4 => {
                // crocs: chunky rounded clog with a vent hole
                b.rect(fx, fy, 5, 3, shoes.0, shoes.1, shoes.2);
                b.set(fx + 2, fy + 1, shade(shoes, 55).0, shade(shoes, 55).1, shade(shoes, 55).2);
            }
            5 => {
                // slippers: soft low slip-ons, no sole
                b.rect(fx, fy, 4, 2, shoes.0, shoes.1, shoes.2);
            }
            _ => {
                // boots: shaft + foot + dark sole
                b.rect(fx, fy - 2, 4, 5, shoes.0, shoes.1, shoes.2);
                b.rect(fx, fy + 2, 4, 1, shoe_dk.0, shoe_dk.1, shoe_dk.2);
            }
        }
    }

    // tops: style shapes the cloth, color paints it, pattern prints it
    match look.top % 5 {
        1 => {
            // dress: bodice + flared skirt over the hips
            b.rect(3, 9, 10, 6, top.0, top.1, top.2);
            b.rect(2, 14, 12, 3, top.0, top.1, top.2);
            b.rect(l0.0, 17, l0.2, 2, skin.0, skin.1, skin.2);
            b.rect(l1.0, 17, l1.2, 2, skin.0, skin.1, skin.2);
        }
        2 => {
            // overalls: cloth legs + bib and straps in the top color
            b.rect(l0.0, l0.1, l0.2, l0.3, top.0, top.1, top.2);
            b.rect(l1.0, l1.1, l1.2, l1.3, top.0, top.1, top.2);
            b.rect(3, 9, 10, 4, top.0, top.1, top.2);
            let s = shade(top, 70);
            b.rect(5, 9, 2, 3, s.0, s.1, s.2);
            b.rect(9, 9, 2, 3, s.0, s.1, s.2);
        }
        3 => {
            // tank: a narrower cut, bare shoulders
            b.rect(4, 9, 8, 7, top.0, top.1, top.2);
        }
        4 => {
            // skirt top: tee torso + a flared skirt over the hips,
            // bare legs below - the designer's "top that's a skirt"
            b.rect(3, 9, 10, 4, top.0, top.1, top.2);
            b.rect(3, 13, 10, 4, top.0, top.1, top.2);
            b.rect(2, 16, 12, 2, top.0, top.1, top.2);
            b.rect(l0.0, 18, l0.2, 2, skin.0, skin.1, skin.2);
            b.rect(l1.0, 18, l1.2, 2, skin.0, skin.1, skin.2);
        }
        _ => {
            // tee
            b.rect(3, 9, 10, 7, top.0, top.1, top.2);
        }
    }
    // a crew-neck line under the chin (overalls have straps instead)
    if look.top % 5 != 2 {
        b.rect(6, 12, 4, 1, top_dk.0, top_dk.1, top_dk.2);
    }
    // pattern print on the chest
    let (dark, pink) = (shade(top, 70), (230, 110, 150));
    match look.top_pattern % 4 {
        1 => {
            b.rect(4, 11, 8, 1, dark.0, dark.1, dark.2);
            b.rect(4, 13, 8, 1, dark.0, dark.1, dark.2);
        }
        2 => {
            for &(px, py) in &[(5, 11), (8, 10), (11, 11), (6, 13), (10, 13)] {
                b.set(px, py, dark.0, dark.1, dark.2);
            }
        }
        3 => {
            b.set(7, 10, pink.0, pink.1, pink.2);
            b.set(9, 10, pink.0, pink.1, pink.2);
            b.rect(6, 11, 5, 1, pink.0, pink.1, pink.2);
            b.rect(7, 12, 3, 1, pink.0, pink.1, pink.2);
            b.set(8, 13, pink.0, pink.1, pink.2);
        }
        _ => {}
    }
    // little arms, with a darker hand pixel at the end of each
    let swing = if frame % 4 == 1 { 1 } else if frame % 4 == 3 { -1 } else { 0 };
    b.rect(1, 10 + swing, 2, 5, skin.0, skin.1, skin.2);
    b.rect(13, 10 - swing, 2, 5, skin.0, skin.1, skin.2);
    b.rect(1, 14 + swing, 2, 1, skin_dk.0, skin_dk.1, skin_dk.2);
    b.rect(13, 14 - swing, 2, 1, skin_dk.0, skin_dk.1, skin_dk.2);
    // head: a dark rim ellipse under the skin/hair gives a real outline
    ellipse(&mut b, 8, 6, 6, 6, INK.0, INK.1, INK.2);
    ellipse(&mut b, 8, 6, 5, 5, skin.0, skin.1, skin.2);
    match dir {
        Dir::Down => {
            // fringe across the crown with strand shading; a face below
            ellipse(&mut b, 8, 4, 5, 3, hair.0, hair.1, hair.2);
            for &(sx, sy) in &[(5, 2), (8, 2), (11, 3), (6, 5), (10, 5)] {
                b.set(sx, sy, hair_dk.0, hair_dk.1, hair_dk.2);
            }
            for ex in [5, 6, 10, 11] {
                b.set(ex, 6, eyes.0, eyes.1, eyes.2);
            }
            b.set(8, 8, skin_dk.0, skin_dk.1, skin_dk.2); // nose
            b.set(7, 10, 168, 92, 82); // a small smile
            b.set(8, 10, 168, 92, 82);
            b.set(9, 10, 168, 92, 82);
        }
        Dir::Up => {
            // back of the head is all hair, strands in the shadow shade
            ellipse(&mut b, 8, 6, 5, 5, hair.0, hair.1, hair.2);
            for &(sx, sy) in &[(5, 4), (11, 5), (7, 9), (10, 9), (4, 8)] {
                b.set(sx, sy, hair_dk.0, hair_dk.1, hair_dk.2);
            }
        }
        Dir::Left => {
            ellipse(&mut b, 9, 4, 5, 3, hair.0, hair.1, hair.2);
            for &(sx, sy) in &[(11, 3), (12, 5), (8, 6)] {
                b.set(sx, sy, hair_dk.0, hair_dk.1, hair_dk.2);
            }
            for ex in [4, 5] {
                b.set(ex, 6, eyes.0, eyes.1, eyes.2);
            }
        }
        Dir::Right => {
            ellipse(&mut b, 7, 4, 5, 3, hair.0, hair.1, hair.2);
            for &(sx, sy) in &[(5, 3), (4, 5), (8, 6)] {
                b.set(sx, sy, hair_dk.0, hair_dk.1, hair_dk.2);
            }
            for ex in [10, 11] {
                b.set(ex, 6, eyes.0, eyes.1, eyes.2);
            }
        }
    }
    // girls get side locks falling past the face - HAIR LEN stretches
    // them: short crops at the jaw, long falls to the chest
    let lock_len = [5, 8, 12][look.hair_len.min(2) as usize];
    if girl {
        if dir != Dir::Up {
            b.rect(3, 4, 1, lock_len, hair.0, hair.1, hair.2);
            b.rect(12, 4, 1, lock_len, hair.0, hair.1, hair.2);
        } else {
            b.rect(4, 2, 1, lock_len + 2, hair.0, hair.1, hair.2);
            b.rect(11, 2, 1, lock_len + 2, hair.0, hair.1, hair.2);
        }
    }
    // anyone can wear it long: a back fall down the spine on the Up
    // view, and heavier fringe on the Down view
    if look.hair_len == 2 {
        if dir == Dir::Up {
            b.rect(6, 10, 4, 6, hair.0, hair.1, hair.2);
            b.rect(6, 10, 1, 6, hair_dk.0, hair_dk.1, hair_dk.2);
        } else if dir == Dir::Down {
            b.rect(5, 6, 2, 2, hair.0, hair.1, hair.2);
            b.rect(9, 6, 2, 2, hair.0, hair.1, hair.2);
        }
    }
    // HAIR CURL textures the crown: waves streak it, curls bump it,
    // coils dot it - strand pixels in the shadow shade. Front and
    // back views only; the side crowns sit too far off-axis for the
    // fixed pixel map.
    if dir == Dir::Down || dir == Dir::Up {
        match look.hair_tex {
        1 => {
            for &(sx, sy) in &[(5, 3), (7, 2), (10, 3), (12, 4), (6, 5), (11, 5)] {
                b.set(sx, sy, hair_dk.0, hair_dk.1, hair_dk.2);
            }
        }
        2 => {
            for &(sx, sy) in &[(5, 2), (8, 1), (11, 2), (6, 4), (10, 4)] {
                b.set(sx, sy, hair_dk.0, hair_dk.1, hair_dk.2);
                b.set(sx + 1, sy, hair.0, hair.1, hair.2);
            }
        }
        3 => {
            for &(sx, sy) in &[(5, 2), (7, 1), (9, 1), (11, 2), (6, 4), (8, 5), (10, 4), (12, 5)] {
                b.set(sx, sy, hair_dk.0, hair_dk.1, hair_dk.2);
            }
        }
        _ => {}
        }
    }
    // hat sits over the hair: straw brim / cap / beanie
    match hat {
        1 => {
            let h = HAT_RGB[1];
            b.rect(1, 2, 14, 2, h.0, h.1, h.2);
            b.rect(4, 0, 8, 3, h.0, h.1, h.2);
        }
        2 => {
            let h = HAT_RGB[2];
            b.rect(4, 0, 8, 3, h.0, h.1, h.2);
            let brim = if dir == Dir::Left { 1 } else { 10 };
            b.rect(brim, 2, 5, 2, h.0, h.1, h.2);
        }
        3 => {
            let h = HAT_RGB[3];
            b.rect(4, 0, 8, 4, h.0, h.1, h.2);
            b.set(8, 0, 240, 240, 240);
        }
        _ => {}
    }
    if rainbow {
        // every pixel painted in the hair shades becomes a spectrum
        // strand - the crown, fringe, locks and back all go rainbow
        for y in 0..b.height {
            for x in 0..b.width {
                let i = (y * b.width + x) * 4;
                let (r, g, bl, a) = (b.pixels[i], b.pixels[i + 1], b.pixels[i + 2], b.pixels[i + 3]);
                if a == 0 {
                    continue;
                }
                let is_hair = (r, g, bl) == hair || (r, g, bl) == hair_dk;
                if is_hair {
                    let mut c = RAINBOW_HAIR[(x + y) % RAINBOW_HAIR.len()];
                    if (r, g, bl) == hair_dk {
                        c = shade(c, 62);
                    }
                    b.pixels[i] = c.0;
                    b.pixels[i + 1] = c.1;
                    b.pixels[i + 2] = c.2;
                }
            }
        }
    }
    b
}

/// A sprite mirrored left-right - pets and cap brims face their travel
/// direction; the generated art only comes one way.
pub fn flip_h(src: &Buffer) -> Buffer {
    let mut out = Buffer::new(src.width, src.height);
    for y in 0..src.height {
        for x in 0..src.width {
            let si = (y * src.width + (src.width - 1 - x)) * 4;
            let di = (y * out.width + x) * 4;
            out.pixels[di..di + 4].copy_from_slice(&src.pixels[si..si + 4]);
        }
    }
    out
}

/// Vertical squash about the centre - the cartwheel's edge-on moment
/// for up/down travel (a handspring can't roll in the screen plane).
pub fn scaled_y(src: &Buffer, sy: f32) -> Buffer {
    let h = ((src.height as f32) * sy).max(1.0).round() as usize;
    let mut out = Buffer::new(src.width, h);
    for y in 0..h {
        let sy2 = (((y as f32 + 0.5) / h as f32) * src.height as f32) as usize;
        let sy2 = sy2.min(src.height - 1);
        for x in 0..src.width {
            let si = (sy2 * src.width + x) * 4;
            let di = (y * out.width + x) * 4;
            out.pixels[di..di + 4].copy_from_slice(&src.pixels[si..si + 4]);
        }
    }
    out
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
    ((50, 48, 52), (95, 65, 40)),     // 16 Jerry: black jacket, brown hair
    ((225, 215, 200), (215, 55, 50)), // 17 Ria: white shirt, red ponytail
    ((35, 32, 38), (190, 55, 50)),    // 18 Raina: black dress, red braid
];

// ---- procedural placeholders -------------------------------------------
// Each fills a Buffer with simple shapes. They stand in until the
// retrodiffusion batch (#8) replaces them, and define the sizes the real
// sprites should roughly match.

pub(crate) fn ellipse(b: &mut Buffer, cx: i32, cy: i32, rx: i32, ry: i32, r: u8, g: u8, v: u8) {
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

/// 16x12 - the overnight shipping crate: a wider, darker box than the
/// seed crate with a coin-slot front
fn sprite_shipbox() -> Buffer {
    let mut b = Buffer::new(16, 12);
    b.rect(0, 2, 16, 9, 96, 84, 52);
    b.rect(0, 2, 16, 2, 70, 60, 40);
    b.rect(6, 6, 4, 3, 210, 180, 90);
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
/// 6x5 tiles - a villager's home. Six themed variants (#56) matched to
/// the household's personality: Olivia+Nora's flowery pink, Jackson's
/// sporty blue, Josh's moody grey, Adrian+Austin's homework green,
/// Nina's shy lavender, Carlee+Vivian's warm peach.
fn sprite_village_house_themed(theme: usize) -> Buffer {
    // (roof, roof line, wall, door, awning) - awning None = plain eave
    let (roof, roof_line, wall, door, awning) = match theme {
        0 => ((205, 95, 125), (150, 62, 86), (250, 208, 216), (175, 62, 82), Some((240, 140, 160))),
        1 => ((95, 115, 145), (70, 86, 110), (180, 208, 235), (70, 100, 150), Some((120, 160, 210))),
        2 => ((75, 70, 85), (55, 50, 62), (150, 142, 148), (80, 75, 85), None),
        3 => ((140, 95, 60), (105, 70, 45), (195, 228, 185), (90, 140, 80), Some((240, 200, 90))),
        4 => ((135, 95, 165), (100, 70, 125), (218, 205, 238), (120, 95, 150), None),
        _ => ((210, 125, 95), (160, 90, 65), (248, 218, 195), (70, 130, 120), Some((250, 160, 120))),
    };
    let mut b = Buffer::new(6 * TILE as usize, 5 * TILE as usize);
    b.rect(6, 6, 84, 26, roof.0, roof.1, roof.2);
    for y in (8..32).step_by(6) {
        b.rect(6, y, 84, 2, roof_line.0, roof_line.1, roof_line.2);
    }
    b.rect(10, 32, 76, 44, wall.0, wall.1, wall.2);
    b.rect(40, 48, 14, 28, door.0, door.1, door.2);
    // a striped awning over the door on the dressed-up houses
    if let Some(a) = awning {
        for i in 0..5 {
            let c = if i % 2 == 0 { a } else { (250, 246, 236) };
            b.rect(34 + i * 6, 42, 6, 7, c.0, c.1, c.2);
        }
    }
    for wx in [16, 62] {
        b.rect(wx, 52, 14, 12, 150, 190, 210);
        b.rect(wx, 52, 14, 2, 90, 60, 40);
        b.rect(wx, 62, 14, 2, 90, 60, 40);
        // flower boxes under the windows on the flowery houses
        if matches!(theme, 0 | 5) {
            b.rect(wx, 66, 14, 3, 110, 70, 44);
            b.rect(wx + 1, 64, 3, 2, 240, 140, 160);
            b.rect(wx + 7, 64, 3, 2, 250, 220, 110);
            b.rect(wx + 10, 65, 2, 2, 240, 140, 160);
        }
    }
    b
}

/// 12x14 - a little trash can
fn sprite_trash_can() -> Buffer {
    let mut b = Buffer::new(12, 14);
    b.rect(3, 4, 6, 9, 88, 94, 102); // body
    b.rect(2, 3, 8, 2, 66, 72, 80); // rim
    b.rect(3, 4, 2, 9, 116, 122, 130); // shade
    b.rect(3, 13, 6, 1, 52, 56, 62); // base shadow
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

/// 72x48 - a bed (3x2 tiles): frame, pillow, blanket
fn sprite_bed() -> Buffer {
    let mut b = Buffer::new(72, 48);
    b.rect(0, 4, 72, 40, 118, 78, 44); // frame
    b.rect(0, 4, 72, 4, 88, 56, 30); // headboard
    b.rect(4, 12, 18, 26, 238, 234, 210); // pillow
    b.rect(24, 12, 44, 30, 176, 84, 110); // blanket
    b.rect(24, 12, 44, 4, 150, 66, 92); // blanket fold
    b
}

// ---- pets ---------------------------------------------------------------

/// Coat color per pet species + the picker's kind.
const PET_COATS: &[&[(u8, u8, u8)]] = &[
    &[],
    &[(60, 170, 80), (200, 60, 60), (60, 110, 200), (200, 90, 160), (235, 195, 60)],
    &[(200, 170, 110), (180, 140, 90), (150, 110, 80), (90, 70, 50), (175, 125, 85)],
    &[(190, 140, 80), (40, 40, 46), (235, 230, 220), (220, 140, 60), (238, 226, 210)],
    &[(140, 90, 50), (50, 45, 50), (220, 190, 140), (230, 228, 224), (246, 246, 240)],
];

/// The picker's pet drawn to size: parrot tiny, dog/cat mid, horse big.
/// `dir` turns the head; 1 and 3 flip the silhouette.
pub fn pet_sprite(kind: u8, variant: u8, dir: Dir) -> Buffer {
    let coat = PET_COATS
        .get(kind as usize)
        .and_then(|t| t.get(variant as usize % t.len().max(1)))
        .copied()
        .unwrap_or((150, 110, 80));
    let dark = shade(coat, 65);
    let left = dir == Dir::Left;
    match kind {
        1 => {
            // parrot: small body, crest, beak, tail feathers
            let mut b = Buffer::new(10, 12);
            ellipse(&mut b, 5, 6, 3, 4, coat.0, coat.1, coat.2);
            ellipse(&mut b, 5, 3, 2, 2, coat.0, coat.1, coat.2);
            b.set(if left { 2 } else { 7 }, 4, 240, 190, 60); // beak
            b.rect(4, 9, 2, 3, dark.0, dark.1, dark.2); // tail
            b.set(if left { 6 } else { 3 }, 3, 20, 18, 20); // eye
            b
        }
        2 => {
            // dog: body, head with ears, tail up - 20 wide so the head
            // doesn't clip the buffer's right edge. The pit bull
            // (variant 4) is stockier: wider body, broader head.
            let (bw, hw) = if variant == 4 { (8, 4) } else { (7, 3) };
            let mut b = Buffer::new(20, 12);
            ellipse(&mut b, 10, 8, bw, 4, coat.0, coat.1, coat.2);
            let hx = if left { 3 } else { 16 };
            ellipse(&mut b, hx, 4, hw, 3, coat.0, coat.1, coat.2);
            b.set(hx - 1, 1, dark.0, dark.1, dark.2); // ear
            b.set(hx + 1, 1, dark.0, dark.1, dark.2); // ear
            b.set(if left { hx - 1 } else { hx + 1 }, 4, 20, 18, 20); // nose
            let tx = if left { 17 } else { 2 };
            b.rect(tx, 2, 2, 4, dark.0, dark.1, dark.2); // tail
            for lx in [6, 9, 12, 14] {
                b.set(lx, 11, dark.0, dark.1, dark.2); // paws
            }
            b
        }
        3 => {
            // cat: slimmer body, pointy ears, long tail - 18 wide for
            // the same head-room reason
            let mut b = Buffer::new(18, 11);
            ellipse(&mut b, 9, 7, 6, 3, coat.0, coat.1, coat.2);
            let hx = if left { 3 } else { 14 };
            ellipse(&mut b, hx, 3, 3, 3, coat.0, coat.1, coat.2);
            b.set(hx - 1, 0, coat.0, coat.1, coat.2); // ear
            b.set(hx + 1, 0, coat.0, coat.1, coat.2); // ear
            let tx = if left { 16 } else { 1 };
            b.rect(tx, 1, 1, 7, dark.0, dark.1, dark.2); // tail
            b
        }
        4 => {
            // horse: big body, long neck+head, mane, legs, tail, and a
            // bright saddle blanket so the back reads clearly. The
            // unicorn (variant 4) is white with a gold horn and a
            // rainbow mane.
            let unicorn = variant == 4;
            let mut b = Buffer::new(26, 18);
            ellipse(&mut b, 13, 10, 9, 6, coat.0, coat.1, coat.2);
            let hx = if left { 4 } else { 21 };
            b.rect(if left { 4 } else { 19 }, 2, 4, 7, coat.0, coat.1, coat.2); // neck
            ellipse(&mut b, hx, 3, 3, 3, coat.0, coat.1, coat.2); // head
            if unicorn {
                // golden horn off the forehead + rainbow mane stripes
                let horn_x = if left { hx + 2 } else { hx - 2 };
                b.set(horn_x, 0, 240, 200, 60);
                let rainbow = [(235, 80, 80), (240, 170, 60), (240, 220, 80), (90, 190, 90), (90, 150, 230), (170, 100, 210)];
                for (i, &(r, g, bl)) in rainbow.iter().enumerate() {
                    let i = i as i32;
                    b.rect(if left { 8 + i } else { 15 - i }, 2, 1, 5, r, g, bl);
                }
            } else {
                b.rect(if left { 7 } else { 18 }, 2, 1, 6, dark.0, dark.1, dark.2); // mane
                // the blanket: red felt with a gold trim and a dark
                // saddle pad - unmistakably a riding horse
                b.rect(8, 7, 9, 4, 200, 55, 55);
                b.rect(8, 7, 9, 1, 235, 190, 70);
                b.rect(11, 6, 4, 2, 70, 50, 40);
            }
            for lx in [7, 11, 15, 19] {
                b.rect(lx, 14, 2, 4, dark.0, dark.1, dark.2); // legs
            }
            let tx = if left { 24 } else { 1 };
            b.rect(tx, 6, 1, 7, dark.0, dark.1, dark.2); // tail
            b
        }
        _ => Buffer::new(8, 8),
    }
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
fn sprite_npc(look: ((u8, u8, u8), (u8, u8, u8)), step: bool, dir: Dir) -> Buffer {
    let (shirt, hair) = look;
    let mut b = Buffer::new(12, 18);
    ellipse(&mut b, 6, 4, 4, 4, 230, 190, 150); // head
    match dir {
        // back of the head: hair covers the face side
        Dir::Up => ellipse(&mut b, 6, 4, 4, 4, hair.0, hair.1, hair.2),
        Dir::Down => {
            ellipse(&mut b, 6, 3, 4, 3, hair.0, hair.1, hair.2);
            b.set(4, 5, 55, 40, 40);
            b.set(7, 5, 55, 40, 40);
        }
        Dir::Left => {
            ellipse(&mut b, 6, 3, 4, 3, hair.0, hair.1, hair.2);
            b.set(3, 5, 55, 40, 40);
        }
        Dir::Right => {
            ellipse(&mut b, 6, 3, 4, 3, hair.0, hair.1, hair.2);
            b.set(8, 5, 55, 40, 40);
        }
    }
    b.rect(3, 8, 6, 6, shirt.0, shirt.1, shirt.2); // shirt
    if step {
        b.rect(3, 14, 2, 4, 60, 60, 80);
        b.rect(7, 14, 2, 4, 60, 60, 80);
    } else {
        b.rect(3, 14, 6, 4, 60, 60, 80);
    }
    b
}

/// A hen: body, head with comb + wattle, tail feathers, beak, feet.
/// `brown` is the Rhode Island colourway - Mary's pasture gets both.
fn sprite_chicken(step: bool, brown: bool) -> Buffer {
    let (body, dark) = if brown {
        ((196, 130, 70), (140, 90, 45))
    } else {
        ((245, 244, 236), (200, 198, 185))
    };
    let mut b = Buffer::new(12, 11);
    ellipse(&mut b, 6, 7, 5, 4, body.0, body.1, body.2); // body
    ellipse(&mut b, 9, 4, 2, 2, body.0, body.1, body.2); // head
    b.rect(8, 0, 2, 2, 220, 60, 50); // comb
    b.set(10, 5, 200, 60, 50); // wattle
    b.set(11, 4, 230, 150, 40); // beak
    b.set(9, 4, 30, 30, 30); // eye
    // tail feathers fan up behind
    b.set(2, 4, dark.0, dark.1, dark.2);
    b.set(3, 3, dark.0, dark.1, dark.2);
    b.set(4, 5, dark.0, dark.1, dark.2);
    if step {
        b.set(4, 10, 230, 150, 40);
        b.set(7, 10, 230, 150, 40);
    } else {
        b.rect(4, 10, 4, 1, 230, 150, 40);
    }
    b
}

/// A goat: tan body, swept horns, beard, slim legs.
fn sprite_goat(step: bool) -> Buffer {
    let coat = (214, 190, 140);
    let dark = (120, 95, 60);
    let mut b = Buffer::new(14, 12);
    ellipse(&mut b, 7, 7, 5, 4, coat.0, coat.1, coat.2); // body
    ellipse(&mut b, 11, 4, 3, 3, coat.0, coat.1, coat.2); // head
    b.set(13, 2, 235, 225, 200); // horn
    b.set(13, 3, 235, 225, 200);
    b.set(12, 6, dark.0, dark.1, dark.2); // beard
    b.set(12, 4, 30, 30, 30); // eye
    for lx in [4, 8] {
        b.rect(lx, 10, 2, 2, dark.0, dark.1, dark.2); // legs
    }
    if step {
        b.set(5, 10, dark.0, dark.1, dark.2);
    }
    b
}

/// A cow: white body with a black patch, head with pink muzzle + horns.
fn sprite_cow(step: bool) -> Buffer {
    let mut b = Buffer::new(18, 13);
    ellipse(&mut b, 8, 8, 7, 5, 240, 238, 230); // body
    ellipse(&mut b, 6, 7, 4, 3, 60, 55, 55); // black patch
    ellipse(&mut b, 15, 5, 3, 3, 240, 238, 230); // head
    b.rect(17, 5, 2, 2, 230, 150, 150); // muzzle
    b.set(16, 4, 235, 225, 200); // horn
    b.set(15, 5, 30, 30, 30); // eye
    for lx in [4, 9, 12] {
        b.rect(lx, 12, 2, 1, 70, 60, 55); // legs
    }
    b.rect(1, 5, 1, 6, 70, 60, 55); // tail
    let _ = step;
    b
}

/// A sheep: a cloud of wool over a dark face and legs.
fn sprite_sheep(step: bool) -> Buffer {
    let wool = (235, 232, 222);
    let dark = (70, 62, 58);
    let mut b = Buffer::new(14, 12);
    // the fleece: overlapping puffs read as wool at this size
    for &(cx, cy, rx, ry) in &[(4, 6, 3, 3), (7, 4, 4, 4), (10, 6, 3, 3), (7, 8, 4, 3)] {
        ellipse(&mut b, cx, cy, rx, ry, wool.0, wool.1, wool.2);
    }
    ellipse(&mut b, 12, 6, 2, 3, dark.0, dark.1, dark.2); // face
    b.set(13, 5, 30, 30, 30); // eye
    for lx in [4, 8, 11] {
        b.rect(lx, 11, 1, 1, dark.0, dark.1, dark.2); // legs
    }
    if step {
        b.set(5, 11, dark.0, dark.1, dark.2);
        b.set(10, 11, dark.0, dark.1, dark.2);
    }
    b
}

// ---- indoor decor (#54) ---------------------------------------------------
// One-tile furniture for house interiors - tabletop, plant, lamp.

/// A store counter: wooden body, pale countertop, a till on top.
fn sprite_counter() -> Buffer {
    let mut b = Buffer::new(48, 18);
    b.rect(0, 6, 48, 10, 130, 85, 50); // body
    b.rect(0, 6, 48, 2, 175, 125, 75); // lit top edge
    b.rect(0, 14, 48, 2, 90, 60, 35); // base shadow
    b.rect(20, 2, 8, 4, 60, 55, 60); // the till
    b.set(23, 1, 240, 240, 220);
    b
}

/// A wooden table with a tablecloth top.
fn sprite_decor_table() -> Buffer {
    let mut b = Buffer::new(16, 14);
    b.rect(2, 4, 12, 8, 140, 95, 55); // top
    b.rect(2, 4, 12, 2, 170, 125, 75); // lit edge
    b.rect(4, 12, 2, 2, 90, 60, 35); // legs
    b.rect(10, 12, 2, 2, 90, 60, 35);
    b.rect(4, 7, 3, 3, 240, 230, 210); // a little vase
    b.set(5, 6, 90, 160, 80);
    b
}

/// A potted plant - terracotta pot, green leaves.
fn sprite_decor_plant() -> Buffer {
    let mut b = Buffer::new(16, 14);
    ellipse(&mut b, 8, 4, 5, 4, 80, 150, 70); // foliage
    ellipse(&mut b, 5, 6, 3, 3, 100, 170, 85);
    ellipse(&mut b, 11, 6, 3, 3, 65, 135, 60);
    b.rect(6, 9, 4, 4, 190, 100, 60); // pot
    b.rect(6, 9, 4, 1, 220, 140, 90);
    b
}

/// A standing lamp - warm glow over a dark stand.
fn sprite_decor_lamp() -> Buffer {
    let mut b = Buffer::new(16, 16);
    ellipse(&mut b, 8, 4, 4, 3, 250, 220, 140); // shade
    b.rect(7, 7, 2, 7, 70, 55, 50); // stand
    b.rect(5, 14, 6, 2, 70, 55, 50); // base
    b.set(8, 5, 255, 240, 180); // bulb glint
    b
}

/// A chick: a small yellow puff with a tiny beak.
fn sprite_chick(step: bool) -> Buffer {
    let mut b = Buffer::new(8, 7);
    ellipse(&mut b, 4, 4, 3, 3, 250, 220, 120); // downy body
    ellipse(&mut b, 6, 2, 2, 2, 250, 220, 120); // head
    b.set(8, 3, 230, 150, 40); // beak
    b.set(6, 2, 30, 30, 30); // eye
    if step {
        b.set(2, 6, 230, 150, 40);
        b.set(5, 6, 230, 150, 40);
    }
    b
}

/// A duck: white body, green head, orange bill.
fn sprite_duck(step: bool) -> Buffer {
    let mut b = Buffer::new(12, 10);
    ellipse(&mut b, 6, 6, 5, 3, 245, 246, 240); // body
    ellipse(&mut b, 9, 3, 2, 2, 90, 160, 90); // green head
    b.set(11, 4, 230, 150, 40); // bill
    b.set(9, 3, 30, 30, 30); // eye
    if step {
        b.set(3, 9, 230, 150, 40);
        b.set(7, 9, 230, 150, 40);
    } else {
        b.rect(4, 9, 4, 1, 230, 150, 40);
    }
    b
}
