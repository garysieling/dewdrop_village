//! The View: turns a `UiModel` into a `Buffer`. Owns the camera and the
//! art; knows nothing of `Game`. The window, `--dump-frame`, the recorder
//! and the wasm page all call `render` the same way.

use dewdrop_core::engine::Buffer;
use dewdrop_core::session::*;
use super::art::{ellipse, Art};
use super::draw::tile_jitter;
use super::text;

/// Screen output size in pixels.
pub const SCREEN_W: usize = 960;
pub const SCREEN_H: usize = 540;

pub struct View {
    pub art: Art,
    /// Camera position in world pixels (top-left of the frame)
    pub cam_x: f32,
    pub cam_y: f32,
    pub zoom: f32,
    /// Follow the player each render, clamped so the view stays inside
    /// the world (centred when the world is smaller than the view, like
    /// a house interior). Off for fixed camera shots (--cam/--focus,
    /// record `look` ops).
    pub follow: bool,
    /// Draw the pending-scene panel (prompt + numbered options) on the
    /// canvas. The web page has its own tappable #choice overlay, so it
    /// turns this off to avoid drawing the same choice twice.
    pub draw_choice_panel: bool,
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
        View { art, cam_x: 0.0, cam_y: 0.0, zoom: 1.0, follow: false, draw_choice_panel: true, w: SCREEN_W, h: SCREEN_H }
    }

    /// Center the camera on a tile.
    pub fn look_at(&mut self, tx: f32, ty: f32) {
        let (cx, cy) = camera_on(tx, ty, self.zoom);
        self.cam_x = cx;
        self.cam_y = cy;
    }

    /// Keep the player centred, clamped inside the world bounds so the
    /// frame never shows past the map edge (small maps centre instead).
    fn follow_player(&mut self, m: &UiModel) {
        let z = self.zoom.max(0.05);
        let (vw, vh) = (self.w as f32 / z, self.h as f32 / z);
        let (ww, wh) = (m.map_w as f32 * TILE as f32, m.map_h as f32 * TILE as f32);
        let (wx, wy) = (
            m.player.x * TILE as f32 + TILE as f32 / 2.0,
            m.player.y * TILE as f32 + TILE as f32 / 2.0,
        );
        self.cam_x = if ww <= vw { (ww - vw) / 2.0 } else { (wx - vw / 2.0).clamp(0.0, ww - vw) };
        self.cam_y = if wh <= vh { (wh - vh) / 2.0 } else { (wy - vh / 2.0).clamp(0.0, wh - vh) };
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
            StructKind::ShipBox => &art.ship_box,
            StructKind::Bush => &art.bush,
            StructKind::Gate => &art.gate,
            StructKind::Shop => &art.shop,
            StructKind::Furniture => &art.furniture,
            // the structure loop picks the themed variant by lot;
            // this is only the fallback
            StructKind::VillageHouse => &art.village_houses[0],
            StructKind::NoticeBoard => &art.notice_board,
            StructKind::Bed => &art.bed,
            // the barn draws procedurally in the structure loop
            StructKind::Barn => &art.house,
            // a mailbox is a little box on a post - the seed crate reads right
            StructKind::Mailbox => &art.seed_box,
            // Mary's duck pen draws as a small coop until it has a sprite
            StructKind::DuckPen => &art.coop,
            // decor picks per-tile in the structure loop; this is the fallback
            StructKind::Decor => &art.decor[0],
            StructKind::Counter => &art.counter,
        }
    }

    /// Bia's storage barn, drawn in code until a sprite lands: red walls,
    /// a gambrel-ish roof, a hayloft dot and a big door.
    fn draw_barn(world: &mut Buffer, s: &dewdrop_core::session::StructView) {
        let x0 = s.x * TILE;
        let y0 = s.y * TILE;
        let wpx = s.w * TILE;
        let hpx = s.h * TILE;
        // roof: two stepped rects, then walls, then trim + door
        world.rect(x0 - 2, y0, wpx + 4, 6, 110, 60, 50);
        world.rect(x0 + 4, y0 - 6, wpx - 8, 6, 96, 52, 44);
        world.rect(x0, y0 + 6, wpx, hpx - 6, 178, 70, 55);
        world.rect(x0, y0 + 6, wpx, 3, 230, 220, 200); // plate line
        // hayloft window + big door on the south face
        world.rect(x0 + wpx / 2 - 3, y0 + 12, 6, 6, 250, 230, 170);
        world.rect(x0 + wpx / 2 - 8, y0 + hpx - 22, 16, 22, 90, 55, 40);
        world.rect(x0 + wpx / 2 - 8, y0 + hpx - 22, 16, 2, 230, 220, 200);
        // side shade so it reads as a building, not a flat card
        world.rect(x0 + wpx - 4, y0 + 6, 4, hpx - 6, 140, 55, 42);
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
            Ground::Sand => {
                let shades = [(228, 208, 156), (220, 200, 148), (234, 216, 164)];
                shades[(j % 3) as usize]
            }
            Ground::Water => {
                let shades = [(64, 112, 188), (58, 106, 182), (72, 120, 196)];
                shades[(j % 3) as usize]
            }
            Ground::Wood => {
                // floorboards: warm planks with a seam each 3rd row
                if j % 3 == 0 {
                    (128, 88, 52)
                } else {
                    (152, 110, 68)
                }
            }
        }
    }

    /// Draw one frame from the model alone. `mouse` reserved for hover
    /// effects later.
    pub fn render(&mut self, m: &UiModel, _mouse: (i32, i32)) -> Buffer {
        let font = m.player.look.font;
        if self.follow {
            self.follow_player(m);
        }
        let world_w = m.map_w * TILE;
        let world_h = m.map_h * TILE;
        let mut world = Buffer::new(world_w as usize, world_h as usize);

        // ground tiles: the assets/rd textures when present (cycled by
        // jitter for variety), the flat procedural colour otherwise
        for ty in 0..m.map_h {
            for tx in 0..m.map_w {
                let g = m.grounds[(ty * m.map_w + tx) as usize];
                let j = tile_jitter(m.seed, tx, ty);
                let vars = &self.art.tiles[super::art::ground_index(g)];
                if !vars.is_empty() {
                    let tex = &vars[(j % vars.len() as u64) as usize];
                    world.blit_from(tex, 0, 0, tx * TILE, ty * TILE, TILE, TILE);
                    continue;
                }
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

        // crops on their soil tiles: seedling -> sprout -> ripe bulb.
        // Unwatered crops draw duller (they die at midnight); the ripe
        // accent tints by kind - parsnip orange, flower pink.
        for c in &m.crops {
            let cx = c.x * TILE + TILE / 2;
            let by = c.y * TILE + TILE - 3; // rooted at the tile bottom
            let (w, h, ripe) = match c.stage {
                1 => (2, 3, false),
                2 => (4, 6, false),
                _ => (6, 9, true),
            };
            let (mut r, mut g, mut b) = (70, 160, 70);
            if !c.watered {
                r -= 25;
                g -= 45;
                b -= 20;
            }
            world.rect(cx - w / 2, by - h, w, h, r, g, b);
            if ripe {
                let (ar, ag, ab) = match c.kind {
                    dewdrop_core::session::CropKind::Parsnip => (226, 140, 64),
                    dewdrop_core::session::CropKind::Flower => (226, 120, 190),
                };
                world.rect(cx - 3, by - h - 4, 6, 5, ar, ag, ab);
            }
        }

        // ground items: eggs and finds - a small marker per kind
        for it in &m.ground_items {
            let ix = (it.x * TILE as f32) as i32;
            let iy = (it.y * TILE as f32) as i32;
            let (r, g, b) = match it.kind {
                dewdrop_core::session::ItemKind::Egg
                | dewdrop_core::session::ItemKind::EggSilver
                | dewdrop_core::session::ItemKind::EggGold
                | dewdrop_core::session::ItemKind::EggPurple => (245, 244, 236),
                _ => (210, 190, 140),
            };
            ellipse(&mut world, ix + 8, iy + 10, 3, 2, r, g, b);
        }

        // structures, sorted bottom-up so taller sprites overlap right
        let mut order: Vec<usize> = (0..m.structures.len()).collect();
        order.sort_by_key(|&i| (m.structures[i].y + m.structures[i].h, m.structures[i].x));
        for i in order {
            let s = &m.structures[i];
            if s.kind == dewdrop_core::session::StructKind::Barn {
                Self::draw_barn(&mut world, s);
                continue;
            }
            // decor varies by where it sits - each room gets its own mix;
            // village houses pick their themed sprite by lot position
            let spr = if s.kind == dewdrop_core::session::StructKind::Decor {
                &self.art.decor[(s.x * 7 + s.y * 3).rem_euclid(3) as usize]
            } else if s.kind == dewdrop_core::session::StructKind::VillageHouse {
                let idx = setup::VILLAGE_HOUSES
                    .iter()
                    .position(|&(hx, hy)| hx == s.x && hy == s.y)
                    .unwrap_or(0);
                &self.art.village_houses[idx]
            } else {
                Self::sprite(&self.art, s.kind)
            };
            // sprite centres on the footprint, bottom on its bottom edge;
            // canopies and roofs rise above their tile, like the sketch
            let dx = s.x * TILE + (s.w * TILE - spr.width as i32) / 2;
            let dy = (s.y + s.h) * TILE - spr.height as i32;
            world.blit_from(spr, 0, 0, dx, dy, spr.width as i32, spr.height as i32);
            // a trash can out front, right of the door
            if s.kind == dewdrop_core::session::StructKind::VillageHouse {
                let c = &self.art.trash_can;
                world.blit_from(
                    c, 0, 0,
                    (s.x + s.w) * TILE - c.width as i32 - 4,
                    (s.y + s.h) * TILE - c.height as i32,
                    c.width as i32, c.height as i32,
                );
            }
        }

        // door labels: named exits (houses, shops, the farm house, the
        // Wizard's hut) get a sign over the doorway; travel gates and
        // interior "outside" doors stay unlabeled
        for e in &m.exits {
            if e.w > 2 || e.h != 1 {
                continue;
            }
            let l = e.label;
            if l.eq_ignore_ascii_case("outside") || l.eq_ignore_ascii_case("inside") {
                continue;
            }
            let cx = (2 * e.x + e.w) * TILE / 2;
            let ly = e.y * TILE - 4;
            let wpx = text::text_w(l) * 2;
            text::text_sh_st(&mut world, cx - wpx / 2, ly, 2, (255, 250, 230), l, font);
        }

        // Nora's booth: a pink cow hitched to a striped cart, drawn only
        // while she's in town (the sim gates booth_open by weekday+hour)
        if m.booth_open {
            let (bx, by, _, _) = dewdrop_core::session::shops::BOOTH_RECT;
            let ox = bx * TILE;
            let oy = (by + 1) * TILE; // cart sits on the rect's south row
            // cow: white body, black spots, horns, udder - pink enough
            // to read as a cow, not the pig it was mistaken for
            ellipse(&mut world, ox + 8, oy + 9, 7, 5, 245, 240, 235);
            for (sx, sy, sr) in [(5, 8, 2), (10, 11, 2), (7, 12, 1)] {
                ellipse(&mut world, ox + sx, oy + sy, sr, sr, 40, 36, 34); // spots
            }
            ellipse(&mut world, ox + 15, oy + 5, 4, 4, 245, 240, 235); // head
            world.rect(ox + 14, oy + 2, 2, 2, 230, 220, 200); // horn
            world.rect(ox + 17, oy + 2, 2, 2, 230, 220, 200); // horn
            world.rect(ox + 18, oy + 6, 3, 2, 240, 150, 160); // snout
            world.rect(ox + 5, oy + 13, 2, 3, 200, 110, 130); // udder
            world.rect(ox + 6, oy + 14, 4, 2, 240, 150, 160); // udder
            world.rect(ox + 1, oy + 8, 1, 5, 240, 240, 235); // tail
            world.rect(ox + 6, oy + 13, 1, 3, 200, 110, 130); // legs
            world.rect(ox + 11, oy + 13, 1, 3, 200, 110, 130);
            // cart: wooden bed, two wheels, pink/white awning
            world.rect(ox + 22, oy + 6, 22, 10, 150, 100, 60);
            world.rect(ox + 22, oy + 4, 22, 3, 250, 240, 230);
            for i in 0..4 {
                if i % 2 == 0 {
                    world.rect(ox + 23 + i * 5, oy + 4, 5, 3, 240, 140, 160);
                }
            }
            ellipse(&mut world, ox + 26, oy + 18, 3, 3, 60, 50, 45);
            ellipse(&mut world, ox + 40, oy + 18, 3, 3, 60, 50, 45);
        }

        // Bia's barn offer: a little "build here" sign over the plot
        if m.barn_site {
            let (bx, by, bw, bh) = dewdrop_core::session::quest::BARN_PLOT;
            let sx = (bx + bw / 2) * TILE - 2;
            let sy = (by + bh) * TILE - 14;
            world.rect(sx, sy + 8, 4, 8, 120, 80, 50); // post
            world.rect(sx - 8, sy, 20, 9, 190, 140, 90); // board
            world.rect(sx - 8, sy, 20, 2, 230, 210, 170); // trim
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
        let pet_buf = m
            .critters
            .iter()
            .find(|c| (1..=4).contains(&c.kind))
            .map(|c| self.art.pet_sprite(c.kind, c.variant, c.facing));
        let horse_buf;
        for c in &m.critters {
            if m.player.mounted && c.kind == ranch::HORSE_KIND {
                // the mount is drawn under the rider in the player pass
                continue;
            }
            let step = if c.moving { (m.tick_of_day / 8) % 2 } else { 0 } as usize;
            let spr = match c.kind {
                // livestock: chick vs grown; the hen strip is
                // [white stand, white step, brown stand, brown step]
                0 if !c.grown => &self.art.chick[0],
                0 => &self.art.critter[(c.variant as usize % 2) * 2 + step],
                5 => &self.art.duck[step],
                6 => &self.art.goat[step],
                7 => &self.art.cow[step],
                8 => &self.art.sheep[step],
                _ => pet_buf.as_ref().unwrap_or(&self.art.chick[0]),
            };
            let dx = (c.x * TILE as f32) as i32 - spr.width as i32 / 2;
            let dy = (c.y * TILE as f32) as i32 - spr.height as i32;
            walkers.push((c.y, spr, dx, dy));
        }
        let p = &m.player;
        if p.mounted {
            if let Some(h) = m
                .critters
                .iter()
                .find(|c| c.kind == ranch::HORSE_KIND && !c.stray)
            {
                horse_buf = self.art.pet_sprite(h.kind, h.variant, p.facing);
                walkers.push((
                    p.y - 0.02,
                    &horse_buf,
                    (p.x * TILE as f32) as i32 - horse_buf.width as i32 / 2,
                    (p.y * TILE as f32) as i32 - horse_buf.height as i32,
                ));
            }
        }
        let raw = self.art.player_frame(p.facing, p.moving, m.tick_of_day);
        // a running cartwheel travels the way the farmer runs: side-
        // on it rolls with the direction, up/down it flips end over
        // end showing the far side through the edge-on moment
        let spun;
        let flipped;
        let spr = if p.cartwheel > 0 {
            let prog = 1.0 - p.cartwheel as f32 / CARTWHEEL_FRAMES as f32;
            match p.facing {
                // positive deg spins counterclockwise on screen, so a
                // rightward roll is negative degrees
                Dir::Right => {
                    spun = super::art::rotated(raw, -prog * 360.0);
                    &spun
                }
                Dir::Left => {
                    spun = super::art::rotated(raw, prog * 360.0);
                    &spun
                }
                _ => {
                    let other = self.art.player_frame(
                        if p.facing == Dir::Down { Dir::Up } else { Dir::Down },
                        p.moving,
                        m.tick_of_day,
                    );
                    let src = if prog < 0.5 || prog > 0.85 { raw } else { other };
                    let sq = (prog * std::f32::consts::PI).cos().abs().max(0.08);
                    flipped = super::art::scaled_y(src, sq);
                    &flipped
                }
            }
        } else {
            raw
        };
        walkers.push((
            p.y,
            spr,
            (p.x * TILE as f32) as i32 - spr.width as i32 / 2,
            // mounted, the farmer sits up on the horse's back
            (p.y * TILE as f32) as i32 - spr.height as i32 + 2 - if p.mounted { 9 } else { 0 },
        ));
        walkers.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        for (_, spr, dx, dy) in walkers {
            world.blit_from(spr, 0, 0, dx, dy, spr.width as i32, spr.height as i32);
        }

        // pet care: heart pips + name float over follower pets
        for c in &m.critters {
            if !(1..=4).contains(&c.kind) || (c.hearts == 0 && c.name.is_empty()) {
                continue;
            }
            let px = (c.x * TILE as f32) as i32;
            let mut py = (c.y * TILE as f32) as i32 - 24;
            if !c.name.is_empty() {
                let wpx = text::text_w(&c.name) * 2;
                text::text_sh_st(&mut world, px - wpx / 2, py, 2, (255, 240, 240), &c.name, font);
                py -= 10;
            }
            for i in 0..c.hearts.min(5) {
                let hx = px - 8 + i as i32 * 4;
                world.rect(hx, py, 3, 3, 220, 70, 80);
                world.rect(hx + 1, py - 1, 1, 1, 220, 70, 80);
            }
        }

        // petting feedback: little hearts pop and rise over whatever
        // was just petted, livestock included, fading as they climb
        for c in &m.critters {
            if c.pet_fx == 0 {
                continue;
            }
            let total = dewdrop_core::session::ranch::PET_FX_FRAMES as u32;
            let age = (total - c.pet_fx as u32) as f32;
            let alpha = (c.pet_fx as f32 / total as f32 * 220.0) as u8;
            let px = (c.x * TILE as f32) as i32;
            let py = (c.y * TILE as f32) as i32 - 24;
            for i in 0..3u32 {
                // each heart wobbles on its own beat and climbs
                let hx = px - 8 + i as i32 * 8
                    + ((m.tick_of_day + i as u64 * 7) % 3) as i32 - 1;
                let hy = py - (age * 0.3) as i32 - i as i32 * 3;
                for (dx, dy) in [(0, 0), (2, 0), (0, 1), (1, 1), (2, 1), (1, 2)] {
                    world.set_blend(hx + dx, hy + dy, 235, 90, 115, alpha);
                }
            }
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

        // night: the last stretch of the day dims toward midnight and
        // snaps back at the sleep roll (integer maths, like the rain)
        let dusk = m.day_frames * 7 / 10;
        let dark = if m.tick_of_day > dusk {
            ((m.tick_of_day - dusk) * 140 / (m.day_frames - dusk).max(1)).min(140)
        } else {
            0
        };
        if dark > 0 {
            let keep = 255 - dark as u16;
            for i in 0..out.pixels.len() / 4 {
                let p = i * 4;
                out.pixels[p] = (out.pixels[p] as u16 * keep / 255) as u8;
                out.pixels[p + 1] = (out.pixels[p + 1] as u16 * keep / 255) as u8;
                let b = out.pixels[p + 2] as u16 * (keep + 40).min(255) / 255;
                out.pixels[p + 2] = b.min(255) as u8;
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

        // name tags over the villagers + the player's picked name -
        // scale-2 text floating just above each sprite's head
        let z = self.zoom.max(0.05);
        let name_at = |out: &mut Buffer, wx: f32, wy: f32, spr_h: i32, name: &str| -> i32 {
            let sx = ((wx * TILE as f32 - self.cam_x) * z) as i32;
            let feet = ((wy * TILE as f32 - self.cam_y) * z) as i32;
            let head = feet - ((spr_h - 2) as f32 * z) as i32;
            let ny = head - 13; // 3px gap over the 10px-tall text
            let w2 = text::text_w(name) * 2;
            text::text_sh_st(out, sx - w2 / 2, ny, 2, (250, 246, 230), name, font);
            ny
        };
        for n in &m.npcs {
            let ny = name_at(&mut out, n.x, n.y, 20, n.name);
            // heart tags over sweethearts: pink while dating, gold once
            // engaged (10+ stars), both hearts when married
            if n.dating || n.married || n.engaged {
                let hx = ((n.x * TILE as f32 - self.cam_x) * z) as i32 + 6;
                let hy = ny - 5;
                let pink = n.dating && !n.engaged;
                let gold = n.engaged || n.married;
                let gold_dx = if pink { -4 } else { 0 };
                for (dy, row) in ["# #", "###", " # "].iter().enumerate() {
                    for (dx, p) in row.chars().enumerate() {
                        if p != '#' {
                            continue;
                        }
                        if pink {
                            out.set(hx + dx as i32, hy + dy as i32, 240, 80, 110);
                        }
                        if gold {
                            out.set(hx + gold_dx + dx as i32, hy + dy as i32, 240, 160, 60);
                        }
                    }
                }
            }
        }
        if !m.player.name.is_empty() {
            name_at(&mut out, m.player.x, m.player.y, 24, &m.player.name);
        }

        // HUD: the day, the purse, and what's held for gifting
        let day_line = format!("DAY {} OF {:?}", m.day_of_season, m.season).to_uppercase();
        text::text_sh_st(&mut out, 6, 4, 2, (252, 246, 220), &day_line, font);
        let purse = format!("{}G", m.gold);
        text::text_sh_st(&mut out, self.w as i32 - text::text_w(&purse) * 2 - 8, 4, 2,
                      (252, 220, 110), &purse, font);
        // gatherables under the purse - chopped wood, mined rock and
        // picked branches are resources, not gifts, but the satchel
        // is the only place they live so show the counts here
        let mut res = String::new();
        for &(kind, n) in &m.player.bag {
            let label = match kind {
                ItemKind::Wood => "WOOD",
                ItemKind::Rock => "ROCK",
                ItemKind::Branch => "BRANCH",
                _ => continue,
            };
            if !res.is_empty() {
                res.push_str("  ");
            }
            res.push_str(&format!("{} x{}", label, n));
        }
        if !res.is_empty() {
            text::text_sh_st(&mut out, self.w as i32 - text::text_w(&res) * 2 - 8, 20, 1,
                          (190, 205, 185), &res, font);
        }
        // the energy meter: a little bar that greens to red as it drains
        let ew = 60;
        let ey = 16;
        let fill = (m.player.energy as i32 * ew / MAX_ENERGY as i32).max(0);
        for xx in 6..6 + ew {
            for yy in ey..ey + 5 {
                out.set_blend(xx, yy, 24, 28, 30, 170);
            }
        }
        let er = (200 - m.player.energy as u16 * 2).min(200) as u8;
        out.rect(6, ey, fill, 5, er, 190, 80);
        text::text_st(&mut out, 6 + ew + 4, ey - 1, 1, (235, 235, 220), "NRG", font);
        if let Some(&(item, n)) = m.player.bag.get(m.player.held) {
            let held = format!("HOLDING {} X{} - G GIVE - Q NEXT", item.name(), n).to_uppercase();
            text::text_sh_st(&mut out, 6, 25, 1, (220, 224, 210), &held, font);
        }
        // the verbs in reach, centred above the dialogue box - this is
        // how a player learns the duck pen, the seed box, and friends
        // exist without a manual
        if let Some(hint) = &m.hint {
            let hw = text::text_w(hint) * 2;
            let hx = ((self.w as i32 - hw) / 2).max(6);
            let hy = self.h as i32 - 34 - 6 - 18;
            for yy in hy..hy + 14 {
                for xx in hx - 6..(hx + hw + 6).min(self.w as i32 - 6) {
                    out.set_blend(xx, yy, 24, 28, 40, 180);
                }
            }
            text::text_sh_st(&mut out, hx, hy + 2, 2, (250, 230, 140), hint, font);
        }

        // the dialogue box: the last thing said, where a player can see it
        if let Some(last) = m.talk_log.last() {
            let bh = 34;
            let by = self.h as i32 - bh - 6;
            for yy in by..by + bh {
                for xx in 6..self.w as i32 - 6 {
                    out.set_blend(xx, yy, 24, 28, 40, 210);
                }
            }
            out.rect(6, by, self.w as i32 - 12, 1, 140, 150, 170);
            let tail = m.talk_log.len().saturating_sub(2);
            for (row, line) in m.talk_log[tail..].iter().enumerate() {
                let s: String = line.chars().take(150).collect();
                text::text_sh_st(&mut out, 12, by + 5 + row as i32 * 12, 2,
                              (248, 244, 228), &s, font);
            }
            let _ = last;
        }
        // a pending scene gets its own bigger box above the dialogue
        // (the web page draws tappable buttons in DOM instead)
        if self.draw_choice_panel {
            if let Some((prompt, options)) = &m.pending_choice {
                let bh = 34 + options.len() as i32 * 14;
                let by = self.h as i32 - bh - 46;
                for yy in by..by + bh {
                    for xx in 6..self.w as i32 - 6 {
                        out.set_blend(xx, yy, 40, 30, 48, 220);
                    }
                }
                out.rect(6, by, self.w as i32 - 12, 1, 190, 140, 170);
                let s: String = prompt.chars().take(150).collect();
                text::text_sh_st(&mut out, 12, by + 6, 2, (255, 200, 210), &s, font);
                for (row, opt) in options.iter().enumerate() {
                    let s = format!("{} - {}", row + 1, opt);
                    text::text_sh_st(&mut out, 18, by + 20 + row as i32 * 14, 2,
                                  (248, 244, 228), &s, font);
                }
            }
        }
        out
    }
}
