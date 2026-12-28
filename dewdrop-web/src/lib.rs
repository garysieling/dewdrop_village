//! dewdrop-web: the wasm shell. The same `dewdrop-core` sim + the same
//! `dewdrop-client` render, exposed to a `<canvas>`: `tick` advances a
//! frame, `render` fills the pixel buffer JS blits, `frame_ptr/len` hand
//! it over. Input comes in as taps (tap-to-move) and steer directions
//! (drag) - the page's touch controls map onto the sim's Commands.

use dewdrop_client::{Art, View};
use dewdrop_core::session::{Command, Dir, Game, Look, LOOK_OPTIONS};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct WasmGame {
    game: Game,
    view: View,
    frame: Option<dewdrop_core::engine::Buffer>,
}

#[wasm_bindgen]
impl WasmGame {
    #[wasm_bindgen(constructor)]
    pub fn new(seed: u32) -> WasmGame {
        let game = Game::new_seeded(seed as u64);
        let mut view = View::new(Art::load_fs("assets/rd", seed as u64));
        view.zoom = 2.0;
        view.follow = true;
        // the page's #choice overlay is the tappable version of this panel
        view.draw_choice_panel = false;
        let m = game.ui_model();
        view.look_at(m.player.x, m.player.y);
        WasmGame { game, view, frame: None }
    }

    /// Advance one sim frame and render it.
    pub fn tick(&mut self) {
        self.game.update();
        self.frame = Some(self.view.render(&self.game.ui_model(), (-1, -1)));
    }

    /// Render without advancing (first paint).
    pub fn render(&mut self) {
        self.frame = Some(self.view.render(&self.game.ui_model(), (-1, -1)));
    }

    /// The frame's pixels, RGBA row-major, valid until the next render.
    pub fn frame_ptr(&self) -> *const u8 {
        self.frame.as_ref().map(|f| f.pixels.as_ptr()).unwrap_or(std::ptr::null())
    }

    pub fn frame_len(&self) -> usize {
        self.frame.as_ref().map(|f| f.pixels.len()).unwrap_or(0)
    }

    pub fn frame_width(&self) -> usize {
        self.frame.as_ref().map(|f| f.width).unwrap_or(0)
    }

    pub fn frame_height(&self) -> usize {
        self.frame.as_ref().map(|f| f.height).unwrap_or(0)
    }

    /// A map tap in canvas pixels: walk there (tap-to-move).
    pub fn tap(&mut self, x: f32, y: f32) {
        self.game.command(Command::ClickMap {
            mx: x as i32,
            my: y as i32,
            cam_x: self.view.cam_x,
            cam_y: self.view.cam_y,
            zoom: self.view.zoom,
        });
    }

    /// Held steering: drag gives a direction; (0,0) lifts it.
    pub fn steer(&mut self, dx: f32, dy: f32) {
        self.game.command(Command::Walk(dx, dy));
    }

    /// Zoom the camera (pinch maps to this).
    pub fn set_zoom(&mut self, z: f32) {
        self.view.zoom = z.clamp(0.5, 4.0);
    }

    /// Centre the camera on the player (also the boot framing).
    pub fn center_player(&mut self) {
        let m = self.game.ui_model();
        self.view.look_at(m.player.x, m.player.y);
    }

    /// Day number for a HUD label in the page.
    pub fn day(&self) -> u64 {
        self.game.day
    }

    /// "Spring 12"-style label pieces for the HUD.
    pub fn season(&self) -> String {
        format!("{:?}", self.game.season())
    }

    pub fn day_of_season(&self) -> u64 {
        self.game.day_of_season()
    }

    /// "Sunny"/"Rain" for the HUD (and the future Yara gate).
    pub fn weather(&self) -> String {
        format!("{:?}", self.game.weather)
    }

    /// Where the player stands, in tile coords, for a minimap or debug.
    pub fn player_at(&self) -> Vec<f32> {
        vec![self.game.player.x, self.game.player.y]
    }

    /// Toggle pause.
    pub fn toggle_pause(&mut self) {
        self.game.command(Command::TogglePause);
    }

    /// Say hello to the nearest villager in reach (the touch Talk button).
    pub fn talk(&mut self) {
        self.game.command(Command::Talk);
    }

    /// Work the faced tile: plant empty soil, harvest a ripe crop.
    pub fn interact(&mut self) {
        self.game.command(Command::Interact);
    }

    /// Offer the held bag item to the nearest villager in reach.
    pub fn give(&mut self) {
        self.game.command(Command::Give);
    }

    /// Cycle which bag slot is held.
    pub fn cycle_item(&mut self) {
        self.game.command(Command::CycleItem);
    }

    /// Buy at a storefront: held item kind at Haveir's, the bed at Rin's.
    pub fn buy(&mut self) {
        self.game.command(Command::Buy);
    }

    /// Sell the held stack at a shop that buys it.
    pub fn sell(&mut self) {
        self.game.command(Command::Sell);
    }

    /// Sprint toggle for a Run button (hold-to-run like Shift).
    pub fn run(&mut self, on: bool) {
        self.game.command(Command::Run(on));
    }

    /// Hop on the horse pet for a fast ride, or dismount (the R key).
    pub fn ride(&mut self) {
        self.game.command(Command::Ride);
    }

    /// The picker's choice: name + the look-slot indices, in slot order.
    /// Missing/trailing slots fall back to the defaults.
    pub fn customize(&mut self, name: String, slots: Vec<u32>) {
        self.game.command(Command::Customize { name, look: look_from(&slots) });
    }

    /// A picker portrait as [w, h, r,g,b,a, ...] packed u32s (little-endian
    /// RGBA) - the page blits it onto a canvas so picks preview without
    /// waiting for the in-world farmer.
    fn sprite_u32s(buf: &dewdrop_core::engine::Buffer) -> Vec<u32> {
        let mut out = Vec::with_capacity(2 + buf.width * buf.height);
        out.push(buf.width as u32);
        out.push(buf.height as u32);
        for px in buf.pixels.chunks_exact(4) {
            out.push(u32::from_le_bytes([px[0], px[1], px[2], px[3]]));
        }
        out
    }

    /// The farmer portrait for the current slot picks (generated hat
    /// included when one's loaded).
    pub fn farmer_sprite(&self, slots: Vec<u32>) -> Vec<u32> {
        Self::sprite_u32s(&self.view.art.figure(&look_from(&slots), Dir::Down, 0))
    }

    /// The chosen pet's portrait (kind = species, variant = breed), or an
    /// empty vec for "no pet".
    pub fn pet_sprite(&self, kind: u32, variant: u32) -> Vec<u32> {
        if kind == 0 {
            return Vec::new();
        }
        Self::sprite_u32s(&self.view.art.pet_sprite(kind as u8, variant as u8, Dir::Down))
    }

    /// The rgb triples behind a color slot's swatches (7 = top, 10 =
    /// bottom, 13 = shoes): flat [r, g, b, ...].
    pub fn palette(&self, slot: u32) -> Vec<u32> {
        dewdrop_client::palette_rgb(slot as usize)
            .iter()
            .flat_map(|c| [c.0 as u32, c.1 as u32, c.2 as u32])
            .collect()
    }

    /// What's held, for a bag line on the HUD ("a flower x5").
    pub fn holding(&self) -> String {
        match self.game.player.bag.get(self.game.player.held) {
            Some((k, n)) => format!("{} x{}", k.name(), n),
            None => String::new(),
        }
    }

    /// The purse, for the HUD.
    pub fn gold(&self) -> u32 {
        self.game.gold
    }

    /// Energy 0-100, for the HUD bar.
    pub fn energy(&self) -> u8 {
        self.game.player.energy
    }

    /// Which world the player is in, for the HUD.
    pub fn loc(&self) -> String {
        self.game.loc.to_string()
    }

    /// Talk transcript lines, newest last - for a HUD/dialog box later.
    pub fn talk_log(&self) -> Vec<String> {
        self.game.talk_log.clone()
    }

    /// A pending scene as "prompt|opt1|opt2|opt3", or "" - the web UI
    /// turns it into tappable buttons.
    pub fn pending_choice(&self) -> String {
        match &self.game.pending_choice {
            Some(c) => format!("{}|{}", c.prompt, c.options.join("|")),
            None => String::new(),
        }
    }

    /// Answer a pending scene (0, 1 or 2).
    pub fn choose(&mut self, pick: usize) {
        self.game.command(Command::Choice(pick));
    }

    /// Option counts per look slot - the picker cycles mod these.
    pub fn look_options(&self) -> Vec<u32> {
        LOOK_OPTIONS.iter().map(|&n| n as u32).collect()
    }

    /// "TITLE,OPT,OPT,...;..." per slot, then the per-species pet kinds as
    /// KIND1..KIND4 - the picker shows names, never numbers.
    pub fn look_labels(&self) -> String {
        let mut out = Vec::new();
        for (title, opts) in dewdrop_core::session::LOOK_LABELS {
            out.push(format!("{},{}", title, opts.join(",")));
        }
        for (i, kinds) in dewdrop_core::session::PET_KINDS.iter().enumerate().skip(1) {
            out.push(format!("KIND{},{}", i, kinds.join(",")));
        }
        out.join(";")
    }
}

/// Slot indices -> a Look, shared by customize and the picker portraits.
fn look_from(slots: &[u32]) -> Look {
    let p = |i: usize| slots.get(i).copied().unwrap_or_default() as u8;
    Look {
        gender: p(0), skin: p(1), hair: p(2), hair_len: p(3), hair_tex: p(4),
        hat: p(5), top: p(6), top_color: p(7), top_pattern: p(8),
        bottom: p(9), bottom_color: p(10), socks: p(11),
        shoe_style: p(12), shoe_color: p(13),
        eyes: p(14), pet: p(15), pet_kind: p(16), font: p(17),
    }
}
