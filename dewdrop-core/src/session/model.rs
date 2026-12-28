//! The public view: `UiModel` is everything a client (window, recorder,
//! wasm page, bot) may know about a frame. Serializable-friendly plain
//! data - no `Game` internals, no probe truth.

use super::map::{CropKind, Exit, Ground, StructKind};
use super::npcs::ItemKind;
use super::weather::{Season, Weather};
use super::{Dir, Look};

#[derive(Debug, Clone)]
pub struct StructView {
    pub kind: StructKind,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// A villager as the client may draw them.
#[derive(Debug, Clone)]
pub struct NpcView {
    pub id: u8,
    pub name: &'static str,
    /// Feet position, tile coords
    pub x: f32,
    pub y: f32,
    pub facing: Dir,
    pub moving: bool,
    /// The design's star meter, 0-15
    pub stars: u8,
    /// Flower-asked at 5+ stars - dates them (a heart tag in the view)
    pub dating: bool,
    /// Dating at 10+ stars - can be kissed, wedding still ahead
    pub engaged: bool,
    /// Ring-accepted at 15 stars - draws a second heart
    pub married: bool,
    /// RD strip name ("marigold") or "" for a palette figure
    pub strip: &'static str,
    pub palette: u8,
}

/// A farm animal, as drawn.
#[derive(Debug, Clone)]
pub struct CritterView {
    pub x: f32,
    pub y: f32,
    pub facing: Dir,
    pub moving: bool,
    /// 0 chicken, 5 duck, 6 goat, 7 cow, 8 sheep; 1-4 = the player's
    /// pet species
    pub kind: u8,
    pub variant: u8,
    /// Livestock only: all grown up (lays eggs) vs still a chick
    pub grown: bool,
    /// Pet care: 0-5 hearts (fed + petted days grow them)
    pub hearts: u8,
    /// The pet bowl was filled today
    pub fed: bool,
    /// The pet's name (empty for livestock and unnamed pets)
    pub name: String,
    /// Frames of heart-fx left after a pet - the view draws them rising
    pub pet_fx: u8,
    /// A stray animal waiting to be adopted - not yet yours
    pub stray: bool,
}

/// An item lying in the world, waiting to be picked up.
#[derive(Debug, Clone)]
pub struct GroundItemView {
    pub x: f32,
    pub y: f32,
    pub kind: ItemKind,
}

/// A notice-board posting: a villager wants an item for gold.
#[derive(Debug, Clone)]
pub struct RequestView {
    pub npc: &'static str,
    pub item: ItemKind,
    pub reward: u32,
    pub done: bool,
}

/// A planted crop on a soil tile, as drawn.
#[derive(Debug, Clone)]
pub struct CropView {
    pub x: i32,
    pub y: i32,
    /// 1 seedling .. 3 ripe
    pub stage: u8,
    /// What was planted (parsnip, flower, ...)
    pub kind: CropKind,
    /// Watered today - the client can show a dry/wet soil tint
    pub watered: bool,
}

#[derive(Debug, Clone)]
pub struct PlayerView {
    /// Feet position, tile coords
    pub x: f32,
    pub y: f32,
    pub facing: Dir,
    pub moving: bool,
    /// Sprint is on (Shift)
    pub running: bool,
    /// Riding the horse pet - faster than sprinting
    pub mounted: bool,
    /// >0 while a running cartwheel plays out - the view rotates them
    pub cartwheel: u8,
    /// 0-100 - farm work and sprinting drain it, sleep refills
    pub energy: u8,
    /// From the start-of-game picker
    pub name: String,
    /// Their chosen appearance - indices into the client's look tables
    pub look: Look,
    /// The gift satchel (item, count) - G gives the held slot
    pub bag: Vec<(ItemKind, u16)>,
    /// The farm seed box stash - swapped with the bag at the SeedBox
    pub seed_box: Vec<(ItemKind, u16)>,
    /// Which bag slot Give hands over
    pub held: usize,
}

/// One frame, as a player is allowed to see it.
#[derive(Debug, Clone)]
pub struct UiModel {
    pub seed: u64,
    /// Which world this frame shows ("farm" / "village")
    pub loc: &'static str,
    pub day: u64,
    pub tick_of_day: u64,
    pub day_frames: u64,
    /// Calendar: which quarter of the year, and the 1-28 day inside it
    pub season: Season,
    pub day_of_season: u64,
    /// Today's sky
    pub weather: Weather,
    pub map_w: i32,
    pub map_h: i32,
    /// row-major grounds[y * map_w + x]
    pub grounds: Vec<Ground>,
    pub structures: Vec<StructView>,
    pub exits: Vec<Exit>,
    pub npcs: Vec<NpcView>,
    /// The coop hens, pets and other critters on this map
    pub critters: Vec<CritterView>,
    /// Items lying in the world (eggs, forage) - walk over to pick up
    pub ground_items: Vec<GroundItemView>,
    /// Talk transcripts, oldest first (day-prefixed lines)
    pub talk_log: Vec<String>,
    /// A scripted scene waiting on an answer: (prompt, options) - the
    /// view draws a numbered choice box
    pub pending_choice: Option<(String, Vec<String>)>,
    /// Planted crops by tile, sorted for a stable draw order
    pub crops: Vec<CropView>,
    /// The purse ("earn money selling goods")
    pub gold: u32,
    /// Farm-day happenings, oldest first
    pub event_log: Vec<String>,
    /// Nora's pink-cow cart is on the plaza right now (Tue/Thu,
    /// noon-6pm, village only) - the client draws it and `Buy`/`Sell`
    /// trade exotics at it
    pub booth_open: bool,
    /// Bia's barn offer is live and the marked plot is on this farm -
    /// the client draws a sign over it
    pub barn_site: bool,
    /// Bia's barn offer is live (anywhere - `barn_site` is the on-farm
    /// subset that draws the sign)
    pub barn_offer: bool,
    /// Bia's letter is sitting unread in the mailbox
    pub letter_waiting: bool,
    /// The coop upgrade was bought - clients can draw the bigger coop
    pub coop_upgraded: bool,
    /// Items in the overnight shipping box, settling at midnight
    pub shipments: Vec<(ItemKind, u16)>,
    /// Items stored in the barn (empty until it's built)
    pub barn_storage: Vec<(ItemKind, u16)>,
    /// Notice-board postings and whether each was delivered
    pub requests: Vec<RequestView>,
    /// `home:*` exits currently locked - the door needs a 3-star
    /// invite, a room_ok flag, or a spouse inside
    pub locked_doors: Vec<&'static str>,
    /// Context hint for the verbs in reach ("E - TALK TO OLIVIA",
    /// "F - WATER") - the discoverability line above the HUD
    pub hint: Option<String>,
    pub player: PlayerView,
    pub paused: bool,
}
