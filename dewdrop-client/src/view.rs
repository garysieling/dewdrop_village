//! The View: turns a `UiModel` into a `Buffer`. Owns the camera and the
//! art; knows nothing of `Game`. The window, `--dump-frame`, the recorder
//! and the wasm page all call `render` the same way.

use dewdrop_core::engine::Buffer;
use dewdrop_core::session::*;
use super::art::Art;
use super::draw::tile_jitter;

/// Screen output size in pixels.
pub const SCREEN_W: usize = 960;
pub const SCREEN_H: usize = 540;

pub struct View {
    pub art: Art,
    /// Camera position in world pixels (top-left of the frame)
    pub cam_x: f32,
    pub cam_y: f32,
    pub zoom: f32,
    pub w: usize,
    pub h: usize,
}

/// Camera coordinates that center a map tile on screen.
pub fn camera_on(tx: f32, ty: f32, zoom: f32) -> (f32, f32) {
    (
        tx * TILE as f32 + TILE as f32 / 2.0 - SCREEN_W as f32 / (2.0 * zoom.max(0.05)),
        ty * TILE as f32 + TILE as f32 / 2.0 - SCREEN_H as f32 / (2.0 * zoom.max(0.05)),
    )
}

impl View {
    pub fn new(art: Art) -> View {
        View { art, cam_x: 0.0, cam_y: 0.0, zoom: 1.0, w: SCREEN_W, h: SCREEN_H }
    }

    /// Center the camera on a tile.
    pub fn look_at(&mut self, tx: f32, ty: f32) {
        let (cx, cy) = camera_on(tx, ty, self.zoom);
        self.cam_x = cx;
        self.cam_y = cy;
    }

    fn sprite<'a>(art: &'a Art, kind: StructKind) -> &'a Buffer {
        match kind {
            StructKind::House => &art.house,
            StructKind::Coop => &art.coop,
            StructKind::Well => &art.well,
            StructKind::Tree => &art.tree,
            StructKind::Rock => &art.rock,
            StructKind::Fence => &art.fence,
            StructKind::PetBowl => &art.pet_bowl,
            StructKind::SeedBox => &art.seed_box,
            StructKind::Bush => &art.bush,
        }
    }

    fn ground_rgb(kind: Ground, j: u64) -> (u8, u8, u8) {
        match kind {
            Ground::Grass => {
                // three shades + the occasional blade mark
                let shades = [(96, 168, 70), (90, 160, 66), (102, 176, 76)];
                shades[(j % 3) as usize]
            }
            Ground::Path => {
                let shades = [(178, 154, 108), (170, 146, 100), (184, 160, 114)];
                shades[(j % 3) as usize]
            }
            Ground::Soil => {
                let shades = [(112, 80, 52), (104, 74, 48), (120, 86, 56)];
                shades[(j % 3) as usize]
            }
        }
    }

    /// Draw one frame from the model alone. `mouse` reserved for hover
    /// effects later.
    pub fn render(&mut self, m: &UiModel, _mouse: (i32, i32)) -> Buffer {
        let world_w = m.map_w * TILE;
        let world_h = m.map_h * TILE;
        let mut world = Buffer::new(world_w as usize, world_h as usize);

        // ground tiles
        for ty in 0..m.map_h {
            for tx in 0..m.map_w {
                let g = m.grounds[(ty * m.map_w + tx) as usize];
                let j = tile_jitter(m.seed, tx, ty);
                let (r, gg, b) = Self::ground_rgb(g, j);
                world.rect(tx * TILE, ty * TILE, TILE, TILE, r, gg, b);
                // soil rows: two darker furrows per tile
                if g == Ground::Soil {
                    world.rect(tx * TILE, ty * TILE + 4, TILE, 2, r - 26, gg - 20, b - 14);
                    world.rect(tx * TILE, ty * TILE + 10, TILE, 2, r - 26, gg - 20, b - 14);
                }
                // sparse grass blades
                if g == Ground::Grass && j % 5 == 0 {
                    world.set(tx * TILE + 4 + (j % 7) as i32, ty * TILE + 5, r - 20, gg + 14, b - 10);
                    world.set(tx * TILE + 4 + (j % 7) as i32, ty * TILE + 4, r - 16, gg + 18, b - 8);
                }
            }
        }

        // crops on their soil tiles: seedling -> sprout -> ripe bulb
        for c in &m.crops {
            let cx = c.x * TILE + TILE / 2;
            let by = c.y * TILE + TILE - 3; // rooted at the tile bottom
            let (w, h, ripe) = match c.stage {
                1 => (2, 3, false),
                2 => (4, 6, false),
                _ => (6, 9, true),
            };
            world.rect(cx - w / 2, by - h, w, h, 70, 160, 70);
            if ripe {
                world.rect(cx - 3, by - h - 4, 6, 5, 226, 140, 64);
            }
        }

        // structures, sorted bottom-up so taller sprites overlap right
        let mut order: Vec<usize> = (0..m.structures.len()).collect();
        order.sort_by_key(|&i| (m.structures[i].y + m.structures[i].h, m.structures[i].x));
        for i in order {
            let s = &m.structures[i];
            let spr = Self::sprite(&self.art, s.kind);
            // sprite centres on the footprint, bottom on its bottom edge;
            // canopies and roofs rise above their tile, like the sketch
            let dx = s.x * TILE + (s.w * TILE - spr.width as i32) / 2;
            let dy = (s.y + s.h) * TILE - spr.height as i32;
            world.blit_from(spr, 0, 0, dx, dy, spr.width as i32, spr.height as i32);
        }

        // walkers: villagers + player drawn feet-sorted so whoever's
        // lower on screen overlaps the other correctly
        let mut walkers: Vec<(f32, &Buffer, i32, i32)> = m
            .npcs
            .iter()
            .map(|n| {
                let spr = self
                    .art
                    .npc_frame(n.strip, n.palette, n.facing, n.moving, m.tick_of_day);
                let dx = (n.x * TILE as f32) as i32 - spr.width as i32 / 2;
                let dy = (n.y * TILE as f32) as i32 - spr.height as i32 + 2;
                (n.y, spr, dx, dy)
            })
            .collect();
        let p = &m.player;
        let spr = self.art.player_frame(p.facing, p.moving, m.tick_of_day);
        walkers.push((
            p.y,
            spr,
            (p.x * TILE as f32) as i32 - spr.width as i32 / 2,
            (p.y * TILE as f32) as i32 - spr.height as i32 + 2,
        ));
        walkers.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        for (_, spr, dx, dy) in walkers {
            world.blit_from(spr, 0, 0, dx, dy, spr.width as i32, spr.height as i32);
        }

        // crop the camera view out of the world at zoom
        let mut out = Buffer::filled(self.w, self.h, 20, 24, 20);
        let z = self.zoom.max(0.05);
        for y in 0..self.h {
            let sy = self.cam_y + y as f32 / z;
            if sy < 0.0 || sy >= world_h as f32 {
                continue;
            }
            for x in 0..self.w {
                let sx = self.cam_x + x as f32 / z;
                if sx < 0.0 || sx >= world_w as f32 {
                    continue;
                }
                let si = (sy as usize * world.width + sx as usize) * 4;
                let di = (y * self.w + x) * 4;
                out.pixels[di..di + 4].copy_from_slice(&world.pixels[si..si + 4]);
            }
        }

        // weather: a gloom tint + falling streaks, screen-space so the
        // rain reads the same at any zoom (integer maths, per the render
        // rules - no floats per pixel)
        if m.weather == Weather::Rain {
            for i in 0..out.pixels.len() / 4 {
                let p = i * 4;
                out.pixels[p] = (out.pixels[p] as u16 * 200 / 255) as u8;
                out.pixels[p + 1] = (out.pixels[p + 1] as u16 * 210 / 255) as u8;
                let b = out.pixels[p + 2] as u16;
                out.pixels[p + 2] = (b * 235 / 255 + 10).min(255) as u8;
            }
            // ~150 drops falling down-left, lanes fixed per seed
            let lane_of = |i: u64| (tile_jitter(m.seed, i as i32, 0) % self.w as u64) as i32;
            let off_of = |i: u64| (tile_jitter(m.seed, i as i32, 1) % (self.h as u64 + 16)) as i32;
            let fall = (m.tick_of_day * 3) as i32;
            for d in 0..150u64 {
                let x0 = lane_of(d);
                let y0 = ((off_of(d) + fall) % (self.h as i32 + 16)) - 16;
                for k in 0..5 {
                    out.set_blend(x0 - k / 2, y0 + k, 200, 215, 235, 95);
                }
            }
        }
        out
    }
}
