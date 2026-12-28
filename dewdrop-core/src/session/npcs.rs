//! Villagers: the designer's cast placed on the map. Each amble drifts
//! around an authored anchor, and `Command::Talk` trades a sheet-grounded
//! line for friendship - +20 points once a day (canon's cadence), 100
//! points a star. Stars are the design's progression: 3 enters their
//! room, 5 starts dating (flowers from Haveir), 10 gets engaged, 15
//! marries (`design/INDEX.md`, `design/npcs.md` for the sheets;
//! `answers-stars-marry.jpg` set the ladder).

use super::map::Ground;
use super::Dir;

/// Friendship points per star. The meter runs 0-15 stars.
pub const PTS_PER_STAR: u32 = 100;
/// A daily chat is worth this much (canon's +20).
pub const TALK_PTS: u32 = 20;
/// The meter tops out at the design's marriage threshold (15 stars).
pub const MAX_PTS: u32 = PTS_PER_STAR * 15;
/// Star tiers on the ladder (answers-stars-marry.jpg).
pub const DATING_STARS: u32 = 5;
pub const ENGAGED_STARS: u32 = 10;
pub const MARRIED_STARS: u32 = 15;
/// How close the player must stand to talk, in tiles.
pub const TALK_REACH: f32 = 1.8;
/// Villager stroll speed, tiles/sec - slower than the player's 4.5.
pub const AMBLE_SPEED: f32 = 2.0;
/// Odds an idle villager picks a stroll target each frame (~1 per 4s).
pub const AMBLE_ODDS: f32 = 1.0 / 240.0;
/// How far from their anchor a stroll may wander, tiles.
pub const AMBLE_RANGE: i32 = 3;
/// Canon's gift cadence: two per villager per week.
pub const GIFTS_PER_WEEK: u8 = 2;

/// Everything carryable: the sheets' gift categories (likes/dislikes)
/// plus seeds, crops, eggs and resources from the farming pages
/// (design/npcs.md, answers-money-shops.jpg). A held item is one of
/// these; most new kinds taste Neutral to every villager until the
/// designer says otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    Flower,
    Art,
    Food,
    Weapon,
    Book,
    Doll,
    Tea,
    Fish,
    Soda,
    Trash,
    /// Yara's mermaid ring - the proposal item, only sold on the rainy
    /// beach (marriage.jpg)
    Ring,
    // --- crops, seeds and goods (answers-farming-chickens / money-shops) ---
    /// A packet of parsnip seeds - the farmer's gift is five of these
    ParsnipSeed,
    /// A packet of flower seeds
    FlowerSeed,
    /// A harvested parsnip
    Parsnip,
    /// Chicken eggs by quality tier - names are `[?]` in the designer's
    /// pages (silver-star ~50g, an unnamed ~70-80g tier, purple-star
    /// ~100-150g)
    Egg,
    EggSilver,
    EggGold,
    EggPurple,
    /// Choppable/mineable resources - worth little sold, needed for
    /// building (the storage barn wants wood and rocks)
    Wood,
    Rock,
    Branch,
    /// Nora's booth exotics (answers-money-shops.jpg: "random exotic
    /// things" from the pink-cow cart, Tuesday/Thursday noon-6)
    Truffle,
    Pearl,
    Starfruit,
}

impl ItemKind {
    pub fn name(&self) -> &'static str {
        match self {
            ItemKind::Flower => "a flower",
            ItemKind::Art => "a sketch",
            ItemKind::Food => "a snack",
            ItemKind::Weapon => "a little sword",
            ItemKind::Book => "a book",
            ItemKind::Doll => "a doll",
            ItemKind::Tea => "some tea",
            ItemKind::Fish => "a fish",
            ItemKind::Soda => "a soda",
            ItemKind::Trash => "a scrap of trash",
            ItemKind::Ring => "the mermaid ring",
            ItemKind::ParsnipSeed => "some parsnip seeds",
            ItemKind::FlowerSeed => "some flower seeds",
            ItemKind::Parsnip => "a parsnip",
            ItemKind::Egg => "an egg",
            ItemKind::EggSilver => "a silver-star egg",
            ItemKind::EggGold => "a gold egg",
            ItemKind::EggPurple => "a purple-star egg",
            ItemKind::Wood => "a piece of wood",
            ItemKind::Rock => "a rock",
            ItemKind::Branch => "a branch",
            ItemKind::Truffle => "a truffle",
            ItemKind::Pearl => "a pearl",
            ItemKind::Starfruit => "a starfruit",
        }
    }
}

/// How a gift lands, with canon point values (+80/-40 scale, our meter
/// is 100 pts a star).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reaction {
    Loved,
    Liked,
    Neutral,
    Disliked,
    Hated,
}

impl Reaction {
    pub fn points(&self) -> i32 {
        match self {
            Reaction::Loved => 80,
            Reaction::Liked => 45,
            Reaction::Neutral => 20,
            Reaction::Disliked => -20,
            Reaction::Hated => -40,
        }
    }
}

/// When an `ExtraLine` may be said instead of the sheet lines.
#[derive(Clone, Copy, PartialEq)]
pub enum TalkCtx {
    /// It's raining today.
    Rain,
}

/// A personality line that only fits certain moments.
pub struct ExtraLine {
    pub ctx: TalkCtx,
    pub line: &'static str,
}

/// A villager on the map.
pub struct Npc {
    pub id: u8,
    pub name: &'static str,
    /// Feet position, tile coords.
    pub x: f32,
    pub y: f32,
    pub facing: Dir,
    /// The spot the amble drifts around (their "place" on the farm).
    pub ax: f32,
    pub ay: f32,
    pub target: Option<(f32, f32)>,
    /// Remaining waypoints (tile centres) to `target` - filled by BFS
    /// when the stroll is picked so villagers walk AROUND buildings
    /// instead of grinding into them
    pub path: Vec<(f32, f32)>,
    pub moving: bool,
    /// Friendship points earned; `stars()` derives the meter.
    pub friendship: u32,
    /// The last day a talk gave points - the once-a-day rule.
    pub talk_pts_day: u64,
    /// The week `gifts_used` counts (day-1)/7 - the 2/week rule.
    pub gifts_week: u64,
    /// Gifts accepted this week.
    pub gifts_used: u8,
    /// Sheet flag: "can marry" (Mary is famously unmarriageable).
    pub marriageable: bool,
    /// Flower-asked at 5+ stars - the design's dating trigger.
    pub dating: bool,
    /// Ring-accepted at 10 stars while dating (needs the double bed).
    pub married: bool,
    /// Only walks around in the rain (Yara's beach vendor rule).
    pub rain_only: bool,
    /// At 3 stars they invite you into their room (enforced when
    /// interiors exist).
    pub room_ok: bool,
    /// Lines said so far; picks round-robin so repeats are deterministic.
    pub said: u32,
    /// Things they say, grounded in their character sheet.
    pub lines: &'static [&'static str],
    /// Context-keyed extras (rain today, etc.) - `talk_line` checks
    /// these before falling back to `lines`.
    pub extra: &'static [ExtraLine],
    /// RD strip name in `assets/rd/<strip>-walk.png`, or "" for a
    /// procedural palette figure.
    pub strip: &'static str,
    /// Palette index into the client's NPC_LOOKS table.
    pub palette: u8,
}

impl Npc {
    /// The design's star meter, 0-15.
    pub fn stars(&self) -> u32 {
        (self.friendship / PTS_PER_STAR).min(MAX_PTS / PTS_PER_STAR)
    }

    /// Engaged: dating and past the 10-star tier, until the wedding.
    /// Derived rather than stored, so a breakup or a friendship drop
    /// below 10 stars unwinds it for free (answers-stars-marry.jpg:
    /// engaged partners can be kissed but don't move in yet).
    pub fn engaged(&self) -> bool {
        self.dating && !self.married && self.friendship >= PTS_PER_STAR * ENGAGED_STARS
    }

    /// Whether the villager is out today - rain-only vendors vanish in
    /// the sun (Yara). Inactive villagers don't walk, draw or talk.
    pub fn active(&self, weather: super::weather::Weather) -> bool {
        !self.rain_only || weather == super::weather::Weather::Rain
    }

    /// How a gift lands, by this villager's character-sheet tastes.
    pub fn reaction(&self, item: ItemKind) -> Reaction {
        let t = taste(self.id);
        if t.loves.contains(&item) {
            Reaction::Loved
        } else if t.hates.contains(&item) {
            Reaction::Hated
        } else if t.dislikes.contains(&item) {
            Reaction::Disliked
        } else if t.likes.contains(&item) {
            Reaction::Liked
        } else {
            Reaction::Neutral
        }
    }
}

/// A villager's tastes, translated from their character sheet's
/// likes/dislikes (design/npcs.md) into gift categories. `love_line` and
/// `hate_line` are the flavor they answer with; middling reactions get
/// generic lines.
pub struct Taste {
    pub loves: &'static [ItemKind],
    pub likes: &'static [ItemKind],
    pub dislikes: &'static [ItemKind],
    pub hates: &'static [ItemKind],
    pub love_line: &'static str,
    pub hate_line: &'static str,
}

pub fn taste(id: u8) -> Taste {
    let t = |loves: &'static [ItemKind], likes: &'static [ItemKind],
             dislikes: &'static [ItemKind], hates: &'static [ItemKind],
             love_line, hate_line| Taste {
        loves, likes, dislikes, hates, love_line, hate_line,
    };
    match id {
        // Mary: likes animals/friends/nature; dislikes trash, dead things,
        // weeds, upsetting her animals
        0 => t(
            &[ItemKind::Flower],
            &[ItemKind::Food],
            &[ItemKind::Weapon],
            &[ItemKind::Trash],
            "For me? That's real sweet - the hens will hear about this.",
            "A piece of junk? Mary doesn't keep trash, dear.",
        ),
        // Marigold: monster things, food, swords; hates ladylike + fish
        1 => t(
            &[ItemKind::Weapon],
            &[ItemKind::Food],
            &[ItemKind::Doll, ItemKind::Fish],
            &[],
            "Whoa - is that a real blade? Okay, you're officially cool.",
            "...What am I supposed to do with this?",
        ),
        // Cleo: art, drawing, nature, fancy talk; dislikes dead nature +
        // fish
        2 => t(
            &[ItemKind::Art],
            &[ItemKind::Flower, ItemKind::Book],
            &[ItemKind::Fish, ItemKind::Trash],
            &[],
            "You drew this?! The lines are amazing - I'm keeping it forever.",
            "Oh... um. It's very, uh, you. Thanks anyway?",
        ),
        // Lena: flowers, handmade art, talking; dislikes soda, trash,
        // daffodils, being lonely
        3 => t(
            &[ItemKind::Flower],
            &[ItemKind::Art],
            &[ItemKind::Soda],
            &[ItemKind::Trash],
            "A flower! You remembered - this is going on my desk!",
            "That's... a weird gift, honestly. I still like you though.",
        ),
        // Olivia: clothes, flowers, makeup, compliments; hates ugly/dirt/
        // old things/trash/fish
        4 => t(
            &[ItemKind::Doll],
            &[ItemKind::Flower],
            &[ItemKind::Fish, ItemKind::Trash],
            &[],
            "For me? It matches my dress PERFECTLY.",
            "Ew. That's... actually kind of ugly? Keep it.",
        ),
        // Nora: art, friends, animals, crafts; hates anything that harms
        // nature, fish, weeds
        5 => t(
            &[ItemKind::Art],
            &[ItemKind::Flower],
            &[ItemKind::Trash],
            &[ItemKind::Fish],
            "You made this? Handmade gifts are the BEST kind.",
            "This... hurt something to exist, didn't it.",
        ),
        // Jackson: food, dogs, Olivia, basketball; hates cats/trash
        6 => t(
            &[ItemKind::Food],
            &[ItemKind::Weapon],
            &[ItemKind::Doll],
            &[ItemKind::Trash],
            "Whoa, FOOD?! You're the best. Second best after Olivia.",
            "Uh. That's garbage, man. Literally.",
        ),
        // Haveir: family, his store, food from his ingredients; hates
        // the "Fast Mart" and empty shelves
        7 => t(
            &[ItemKind::Food],
            &[ItemKind::Flower],
            &[],
            &[ItemKind::Trash],
            "You brought me FOOD? Ha! A grocer's dream customer.",
            "I sell goods, not garbage, friend.",
        ),
        // Carlee: her family, flowers, tea, plants; hates weapons in the
        // house, fish
        8 => t(
            &[ItemKind::Tea],
            &[ItemKind::Flower],
            &[ItemKind::Weapon, ItemKind::Fish],
            &[],
            "Tea! You remembered. Sit, sit - tell me everything.",
            "Oh... please keep those things away from the house.",
        ),
        // Josh: drinks, pizza, being alone; hates tea/flowers/talking
        9 => t(
            &[ItemKind::Soda],
            &[ItemKind::Food],
            &[ItemKind::Flower, ItemKind::Tea],
            &[],
            "Soda. Huh. You may continue existing near me.",
            "...Why would you give me this.",
        ),
        // Adrian: math, jokes; hates bullies/unfair things/cats
        10 => t(
            &[ItemKind::Book],
            &[ItemKind::Food],
            &[ItemKind::Doll],
            &[],
            "A book! The best gift is a bound collection of pages.",
            "Is this a joke? Because I respect a good joke.",
        ),
        // Nina: books, flowers, friends; hates trash/bullies/fighting
        11 => t(
            &[ItemKind::Book],
            &[ItemKind::Flower],
            &[ItemKind::Weapon],
            &[ItemKind::Trash],
            "A book! I - yes. I will treasure it. Thank you.",
            "That's not a gift. That's littering with extra steps.",
        ),
        // Austin: swords, Nina, Vivian, Adrian; hates fish/trash
        12 => t(
            &[ItemKind::Weapon],
            &[ItemKind::Doll],
            &[ItemKind::Fish, ItemKind::Trash],
            &[],
            "A SWORD?! A REAL-ish SWORD?! Best. Day. EVER.",
            "Eww. Dad says real gifts are better than this.",
        ),
        // The Wizard: interesting things, books, nature; "his secret
        // daughters" isn't a gift category, sadly
        15 => t(
            &[ItemKind::Book],
            &[ItemKind::Art, ItemKind::Flower],
            &[ItemKind::Trash],
            &[],
            "A book! Knowledge is the one gift that keeps giving, child.",
            "Hmph. I see 82 years have taught me to still expect better.",
        ),
        // Vivian: dolls, purple, Aunt Mary, Austin; hates bullies/
        // attention/trash
        13 => t(
            &[ItemKind::Doll],
            &[ItemKind::Flower],
            &[],
            &[ItemKind::Trash],
            "...Violet says thank you. So do I.",
            "...this is garbage. You're not a bully, are you?",
        ),
        _ => t(&[], &[], &[], &[], "Thanks!", "Oh."),
    }
}

// ---- context-keyed talk -----------------------------------------------
//
// `talk_line` picks what a villager says right now: a star milestone
// they just crossed, a remark about the item you're holding, their
// rain line, a time-of-day line, or their sheet lines round-robin.
// Every pool rotates on the npc's `said` counter so picks stay
// deterministic per seed.

/// Per-NPC lines for moments that only fit them (rain today).
/// Keyed by npc id; applied by `with_extras` to every cast.
fn extra_lines(id: u8) -> &'static [ExtraLine] {
    const R: TalkCtx = TalkCtx::Rain;
    match id {
        // Mary - farm folk, notices weather on the chores
        0 => &[ExtraLine { ctx: R, line: "Rain's good for the garden. Bad for my knees. Mostly good." }],
        // Marigold - the rebel doesn't do forecasts
        1 => &[ExtraLine { ctx: R, line: "Ugh, rain. My swords don't rust, but my hair does." }],
        // Cleo - paints whatever the sky's doing
        2 => &[ExtraLine { ctx: R, line: "The rain makes everything glowy! I'm sketching it RIGHT NOW." }],
        // Lena - sweet, a little worried about getting wet
        3 => &[ExtraLine { ctx: R, line: "Do you have a umbrella? I mean - it's pretty out, right?" }],
        // Olivia - fashion first, weather second
        4 => &[ExtraLine { ctx: R, line: "Is it raining? My new boots are NOT waterproof. tragedy." }],
        // Nora - finds rain useful for her street finds
        5 => &[ExtraLine { ctx: R, line: "Rain washes cool things to the curb. Best scavenging weather!" }],
        // Jackson - sports no matter what
        6 => &[ExtraLine { ctx: R, line: "Rain? Perfect. Mud run after this!" }],
        // Haveir - business doesn't stop for weather
        7 => &[ExtraLine { ctx: R, line: "Rain or shine, the shop opens. Bring an umbrella, friend." }],
        // Carlee - proper, gently concerned
        8 => &[ExtraLine { ctx: R, line: "Oh my, rain already? Take care on the paths, dear." }],
        // Josh - alone is fine, rain included
        9 => &[ExtraLine { ctx: R, line: "...good. Fewer people around." }],
        // Adrian - jokes about anything
        10 => &[ExtraLine { ctx: R, line: "It's raining! My umbrella joke has finally found its day." }],
        // Nina - teacher worry
        11 => &[ExtraLine { ctx: R, line: "The kids will love puddle-jumping later. I should pretend not to." }],
        // Austin - 8, puddles are the best part
        12 => &[ExtraLine { ctx: R, line: "PUDDLES! I'm going to jump in ALL of them!" }],
        // Vivian - quiet, holds her doll
        13 => &[ExtraLine { ctx: R, line: "...Violet doesn't like getting wet. So I don't either." }],
        // Yara - literally made of rain rules
        14 => &[ExtraLine { ctx: R, line: "Rain is when I come out. You could say I LIKE this weather." }],
        // Wizard - ancient, seen it all
        15 => &[ExtraLine { ctx: R, line: "Rain is just the sky watering its garden. Even I did that once." }],
        // Jerry - remedies and rest
        16 => &[ExtraLine { ctx: R, line: "Rain means folks stay inside. Good - colds spread less." }],
        // Ria - work doesn't care about weather
        17 => &[ExtraLine { ctx: R, line: "Wood doesn't care if it's raining. Neither do I." }],
        // Raina - adventure weather
        18 => &[ExtraLine { ctx: R, line: "Rain! The lake is going to be AMAZING for skipping stones." }],
        _ => &[],
    }
}

/// First-talk-after-crossing lines for the star tiers that matter
/// (2 friendly, 5 dating, 10 engaged, 15 married). Only marriageable
/// villagers get them - friendship with the rest just grows quietly.
fn milestone_lines(id: u8) -> &'static [&'static str] {
    match id {
        // Marigold
        1 => &[
            "Okay, you're cool. Like, REALLY cool. Don't let it go to your head.",
            "I keep thinking about you. Is that weird? Forget I said it.",
            "You + me. Yeah. That's a thing now. Don't make it weird.",
            "We're basically married. Tell Mom I said that. She'll be mad.",
        ],
        // Cleo
        2 => &[
            "I keep drawing you and I don't even know why! It's just... you!",
            "Can I paint you sometime? As, like, a THING. A cool thing!",
            "I've been smiling at everything today and I think it's your fault!",
            "I love you, okay? I just needed to SAY it. There. Done.",
        ],
        // Lena
        3 => &[
            "I made a whole LIST of things to tell you today. Hi first!",
            "You're my favorite person to wave at. Don't tell the others!",
            "I think I like-like you. Is that a thing people say? It is now.",
            "Marry me? I mean - I already feel married to you. Hi, husband!",
        ],
        // Olivia
        4 => &[
            "Fine, you're cute. I'm allowing it. Don't push your luck.",
            "I caught myself fixing my hair when you walked by. Embarrassing.",
            "Okay, real talk: you're kind of my favorite person. Don't quote me.",
            "We're basically a thing now. Try to keep up with my fashion sense.",
        ],
        // Nora
        5 => &[
            "I made you something! Well - I WILL make you something. Soon!",
            "You're the nicest person in this whole town and I won't hear otherwise.",
            "Do you want to be my... I don't know what to call it. Boyfriend?",
            "I love you SO much. I made this whole village nicer just knowing you.",
        ],
        // Jackson
        6 => &[
            "You're my favorite person to beat at arm-wrestling! Which is often!",
            "I keep thinking about you during pushups. That makes them HARDER.",
            "Okay, important question: will you go to the dance with me? ...please?",
            "I'm the luckiest guy alive. Marry me? No? Okay - soon?",
        ],
        // Josh - prickly but the milestones still land
        9 => &[
            "You're... fine. Like, better than fine. Don't make it weird.",
            "I let you stand near me. That means something. Probably.",
            "I guess you're alright. Like, really alright. Shh, don't tell anyone.",
            "...I saved you the good soda. That means EVERYTHING to me.",
        ],
        // Adrian
        10 => &[
            "Fun fact: you're now statistically my favorite person. I ran the numbers.",
            "I wrote a whole poem about you. It rhymes. You're welcome.",
            "Will you let me walk you home? I have a route. It's very scenic.",
            "I'd solve any equation for you. Even the unsolvable ones. Marry me?",
        ],
        // Nina
        11 => &[
            "You make my day brighter. I checked - it's literally true.",
            "I found myself saving you the good book. The one with the dragons!",
            "Would you... walk with me? I mean - forever-ish? Is that a word?",
            "I love you. I've loved you since the day you fixed my fence. Marry me?",
        ],
        // Jerry
        16 => &[
            "You're good people. The kind worth knowing. Glad I know you.",
            "I started leaving you the good honey. Don't tell the others I did.",
            "You're someone I'd trust with anything. Like... everything.",
            "I want to spend every day knowing you're okay. That's love, right?",
        ],
        // Raina
        18 => &[
            "You're the most interesting person in TWO worlds now. That's a record!",
            "I named a star after you. Well - I WILL. When I find a telescope!",
            "You're braver than you think. And smarter. And you laugh at my jokes.",
            "Adventure with me? Forever? The whole galaxy? I already said yes.",
        ],
        _ => &[],
    }
}

/// Shared morning/evening pools - every villager gets these when the
/// clock says so and nothing more specific applies.
const MORNING_LINES: &[&str] = &[
    "Mornin'! Sleep well?",
    "Early bird gets the worm, they say. Or the crops, in our case.",
    "Look at that sky! Good day for it.",
];
const EVENING_LINES: &[&str] = &[
    "Evenin'! Almost bedtime, farmer.",
    "The light's going gold. Beautiful, huh?",
    "Long day, huh? Soon you'll be sleeping like a log.",
];
const RAIN_FALLBACK: &[&str] = &[
    "Rain again! Guess I'll find somewhere dry.",
    "Nothing like a rainy day to stay cozy.",
];

/// Gift middling-reaction pools - loved/hated keep their per-NPC
/// sheet lines, but "nice" and "not my thing" get real variety.
const GIFT_LIKED: &[&str] = &[
    "Oh, nice - I like this!",
    "Ooh, thank you! This is lovely.",
    "For me? That's so thoughtful!",
];
const GIFT_DISLIKED: &[&str] = &[
    "Hm. Not really my thing, sorry.",
    "It's... okay! Just not my favorite.",
    "I'll find a use for it. Probably. Thanks though!",
];
const GIFT_NEUTRAL: &[&str] = &[
    "Oh, thanks.",
    "You shouldn't have! ...thanks!",
    "Appreciate it!",
];

/// What a villager says right now. Priority: a star milestone just
/// crossed > a remark about the held item > their rain line > a
/// time-of-day line > their sheet lines round-robin. `said` is the
/// npc's talk counter (already incremented); `stars_before` is their
/// star count before this talk's friendship points landed.
pub fn talk_line(
    game: &super::Game,
    n: &Npc,
    said: u32,
    stars_before: u32,
) -> &'static str {
    // 1. a star tier just crossed - the big friendship moments
    let stars_now = n.stars();
    for tier in [2u32, 5, 10, 15] {
        if stars_before < tier && stars_now >= tier {
            let pool = milestone_lines(n.id);
            if !pool.is_empty() {
                return pool[(said as usize) % pool.len()];
            }
        }
    }
    // 2. holding something they love or hate - their sheet line
    //    doubles as a remark (gated so it doesn't repeat every talk)
    if let Some(&(item, _)) = game.player.bag.get(game.player.held) {
        match n.reaction(item) {
            Reaction::Loved if said % 2 == 0 => return taste(n.id).love_line,
            Reaction::Hated if said % 2 == 0 => return taste(n.id).hate_line,
            _ => {}
        }
    }
    // 3. rain today - every villager gets a say about it
    if game.weather == super::weather::Weather::Rain {
        if let Some(e) = n.extra.iter().find(|e| e.ctx == TalkCtx::Rain) {
            return e.line;
        }
        return RAIN_FALLBACK[(said as usize) % RAIN_FALLBACK.len()];
    }
    // 4. time of day
    let h = super::shops::hour(game.tick_of_day);
    if (5..9).contains(&h) {
        return MORNING_LINES[(said as usize) % MORNING_LINES.len()];
    }
    if (17..21).contains(&h) {
        return EVENING_LINES[(said as usize) % EVENING_LINES.len()];
    }
    // 5. their sheet lines
    n.lines[(said as usize) % n.lines.len()]
}

/// Stamp each cast member's `extra` lines from the table above.
fn with_extras(mut cast: Vec<Npc>) -> Vec<Npc> {
    for n in cast.iter_mut() {
        n.extra = extra_lines(n.id);
    }
    cast
}

/// The starter cast on the Map 1 farm. Anchors are authored, not seeded,
/// so tests and art can rely on them; more villagers land when the
/// village map exists.
pub fn cast() -> Vec<Npc> {
    let npc = |id, name, x, y, strip, palette, marriageable, lines| Npc {
        id,
        name,
        x: x as f32,
        y: y as f32,
        facing: Dir::Down,
        ax: x as f32,
        ay: y as f32,
        target: None,
        path: Vec::new(),
        moving: false,
        friendship: 0,
        talk_pts_day: 0,
        gifts_week: 0,
        gifts_used: 0,
        marriageable,
        dating: false,
        married: false,
        rain_only: false,
        room_ok: false,
        said: 0,
        lines,
        extra: &[],
        strip,
        palette,
    };
    with_extras(vec![
        // Mary, the farmer neighbor - wanders by the coop end of the farm;
        // "u can't marry Mary!"
        npc(0, "Mary", 9.0, 20.0, "mary", 0, false, &[
            "Mornin'! The chickens are in rare form today.",
            "Don't mind the mud - that's just honest work.",
            "If my hens like you, you're alright by me.",
            "The hens decide everything around here. Even I take orders.",
            "You ever need eggs, you come to me first. Friend price.",
        ]),
        // Marigold, the rebel twin - loiters on the meadow-gate path
        npc(1, "Marigold", 42.0, 10.0, "marigold", 1, true, &[
            "You're the new farmer? Cool. Don't expect me to be ladylike.",
            "I heard something weird lives past the Meadows. I'm gonna fight it.",
            "Mom hates my swords. I'm keeping them anyway.",
            "Bored. Fight something? ...just kidding. Unless?",
            "Mom says I can't keep ALL the swords. I've got a system.",
        ]),
        // Cleo, the artist twin - paints by the well and the crop plots
        npc(2, "Cleo", 36.0, 26.0, "cleo", 2, true, &[
            "Oh! Hi! Sorry, I have paint literally everywhere.",
            "The light on your field is SO good today. I had to paint it.",
            "Marigold says hi. Probably. If she likes you.",
            "I mixed my paints AGAIN. It's a new color now. It's called 'accident'.",
            "Paint under my nails? That's a lifestyle, thank you.",
        ]),
        // Lena - strolls the door path; the design says she's easy stars
        npc(3, "Lena", 24.0, 15.0, "lena", 3, true, &[
            "Hi!! I made you something - well, I will. Someday.",
            "You seem nice. The village is going to love you.",
            "Don't be a stranger, okay?",
            "I counted clouds today. THERE WERE LIKE A ZILLION.",
            "Do you think the village will like me? Be honest. No, don't.",
        ]),
    ])
}

/// The village cast (ids 4+), anchored by their shops and homes. Kids
/// amble near the plaza; Haveir minds his store.
pub fn village_cast() -> Vec<Npc> {
    let npc = |id, name, x, y, strip, palette, marriageable, lines| Npc {
        id,
        name,
        x: x as f32,
        y: y as f32,
        facing: Dir::Down,
        ax: x as f32,
        ay: y as f32,
        target: None,
        path: Vec::new(),
        moving: false,
        friendship: 0,
        talk_pts_day: 0,
        gifts_week: 0,
        gifts_used: 0,
        marriageable,
        dating: false,
        married: false,
        rain_only: false,
        room_ok: false,
        said: 0,
        lines,
        extra: &[],
        strip,
        palette,
    };
    with_extras(vec![
        // Olivia - fashionable, sassy; drifts the west houses
        npc(4, "Olivia", 11.0, 19.0, "olivia", 4, true, &[
            "Did you walk here from the FARM? Cute boots though.",
            "Someone should tell Haveir to sell better clothes.",
            "My sister Nora made something weird again. It's kind of nice?",
            "New hair? Obviously. I changed it twice this morning.",
            "Nora sewed half my wardrobe. The other half is 'vintage finds'.",
        ]),
        // Nora - creative, kind to everyone
        npc(5, "Nora", 19.0, 19.0, "nora", 5, true, &[
            "I made this from things I found by the street. Want to see?",
            "Please don't step on the flowers - they're doing their best.",
            "Olivia's in a mood today. She's still the best sister.",
            "This rock I found is shaped like a DRAGON. I named it Gerald.",
            "I'm making a mobile for the plaza. It's going to be AMAZING.",
        ]),
        // Jackson - sporty, likes Olivia; by the plaza
        npc(6, "Jackson", 24.0, 14.0, "jackson", 6, true, &[
            "Hey! You play basketball? Everyone should play basketball.",
            "Olivia talked to me today. BEST day ever.",
            "I do 100 pushups every morning. Well, most mornings.",
            "I did sprints this morning. 47 of them. Give or take.",
            "Olivia smiled at me today. I'm telling everyone. ALL of them.",
        ]),
        // Haveir - minds the grocery, west side of the street
        npc(7, "Haveir", 16.0, 14.5, "haveir", 7, false, &[
            "Welcome to Haveir's! The flowers are by the door - perfect for courting.",
            "Business is slow today. Tell your friends about the store!",
            "Everything here, I picked myself. Quality matters.",
            "The parsnips are in! First crate of the season - smell that!",
            "A farmer who waters daily is a farmer who eats well. Facts.",
        ]),
        // Carlee - graceful; shops the street near the store
        npc(8, "Carlee", 20.0, 12.0, "carlee", 8, false, &[
            "Oh, hello dear! The twins haven't bothered you, I hope.",
            "Such a lovely town. You'll grow to love it here.",
            "Haveir works so hard. Someone should say so more often.",
            "I knit a scarf for the scarecrow. He's the best-dressed one around.",
            "The twins argue like siblings. Because they ARE. It's adorable, really.",
        ]),
        // Josh - mean, likes being alone; far corner
        npc(9, "Josh", 37.0, 28.0, "josh", 9, true, &[
            "...What.",
            "I was enjoying being alone. Still am, actually.",
            "The soda's the only good thing in this village.",
            "...you're still here? Cool. The soda machine's over there.",
            "I don't do small talk. This is basically a speech, by my standards.",
        ]),
        // Adrian - smart, funny; near the east houses
        npc(10, "Adrian", 33.0, 19.0, "adrian", 10, true, &[
            "Knock knock. Okay, I'm still working on the rest.",
            "Statistically you're the most interesting person here.",
            "I'm teaching Austin math. It's going... creatively.",
            "I calculated the odds of you saying hi first. It was 73%. Nailed it.",
            "Trivia: I once counted every brick on Haveir's store. 1,204. Fun day.",
        ]),
        // Nina - the shy teacher; strolls the cross street
        npc(11, "Nina", 30.0, 18.0, "nina", 11, true, &[
            "Oh! Hello. I teach the little ones - have you met Austin?",
            "I was just reading. It's a very good book.",
            "Adrian tells the worst jokes. I laugh anyway.",
            "Austin brought me a leaf 'for the classroom'. It's in my bag. Still.",
            "Reading is just talking to people who aren't here. So I guess I read a lot.",
        ]),
        // Austin - 8, sword-kid; plays by the plaza
        npc(12, "Austin", 23.0, 16.0, "austin", 12, false, &[
            "Did you see my sword?! It's imaginary but it's REALLY cool.",
            "My dad's a soldier. He's coming back someday.",
            "Nina says if I do my math I get a sticker. I have SO many.",
            "My stick-sword is REALLY long. Measure it sometime.",
            "Nina gave me a sticker for math TODAY. I'm basically a genius.",
        ]),
        // Vivian - shy, carries her doll; tags along near Austin
        npc(13, "Vivian", 22.0, 15.0, "vivian", 13, false, &[
            "...hi.",
            "This is Violet. She's a doll. She says hi too.",
            "Aunt Mary has chickens. I like the little yellow ones.",
            "...Violet wants to know if you have any dolls.",
            "...the twins are loud today. I like it when it's quiet. But they're nice.",
        ]),
        // Jerry - kind, protective, smart; mixes remedies near Haveir's
        // (chars-more-2.jpg: 21, marriageable)
        npc(16, "Jerry", 15.0, 15.5, "jerry", 16, true, &[
            "Haveir lets me borrow ingredients. I make things that help.",
            "If you're ever sick, you come find me. That's not a question.",
            "Raina's mom fixes everything with wood and stone. I'm fixing people.",
            "I brewed something for a cold. It smells terrible. It WORKS though.",
            "People think healing is magic. It's mostly plants and patience.",
        ]),
    ])
}

/// The Mary's Farm cast: Ria and her daughter Raina (chars-more-2.jpg).
/// Ria can't marry; Raina can. Mary herself wanders the player's farm -
/// she owns this place but visits the neighbor.
pub fn marys_farm_cast() -> Vec<Npc> {
    let npc = |id, name, x, y, strip, palette, marriageable, lines| Npc {
        id,
        name,
        x: x as f32,
        y: y as f32,
        facing: Dir::Down,
        ax: x as f32,
        ay: y as f32,
        target: None,
        path: Vec::new(),
        moving: false,
        friendship: 0,
        talk_pts_day: 0,
        gifts_week: 0,
        gifts_used: 0,
        marriageable,
        dating: false,
        married: false,
        rain_only: false,
        room_ok: false,
        said: 0,
        lines,
        extra: &[],
        strip,
        palette,
    };
    with_extras(vec![
        // Ria - 33, can't marry; wood, stone, food, useful nature
        npc(17, "Ria", 12.0, 12.0, "ria", 17, false, &[
            "Wood, stone, good food - that's all anyone needs. Well. Mostly.",
            "I'm building something big. Raina says it's a castle. It's a barn.",
            "Don't tell Mary I took her good nails. She'll never know.",
            "If it ain't broke don't fix it. If it IS broke, I got nails.",
            "Raina calls my barn 'the castle'. She can call it whatever, it's still mine.",
        ]),
        // Raina - 19, marriageable; smart, adventurous, loves stars + books
        npc(18, "Raina", 14.0, 14.0, "raina", 18, true, &[
            "Did you see the stars last night? The ones that MOVE?",
            "Mom builds things. I read about things. We're unstoppable.",
            "I want to see the whole world. Starting with beyond the lake.",
            "I read that some stars are SUNS. OUR sun is a star. Think about it.",
            "Mom says I'll understand her someday. I'm writing it in my diary: NOTED.",
        ]),
    ])
}

/// The Meadows cast: the Wizard by his hut. His "secret daughters" are
/// Marigold + Cleo - the design's family mystery (npcs.md); saying it
/// out loud is the point of walking all the way out here.
pub fn meadows_cast() -> Vec<Npc> {
    with_extras(vec![Npc {
        id: 15,
        name: "Wizard",
        x: 13.0,
        y: 19.0,
        facing: Dir::Down,
        ax: 13.0,
        ay: 19.0,
        target: None,
        path: Vec::new(),
        moving: false,
        friendship: 0,
        talk_pts_day: 0,
        gifts_week: 0,
        gifts_used: 0,
        marriageable: false,
        dating: false,
        married: false,
        rain_only: false,
        room_ok: false,
        said: 0,
        lines: &[
            "I am old, and these woods are older. Mind where you step.",
            "Haveir is a good man. A very good man. Ask me nothing else.",
            "The stars watch you, little farmer. They watch us all.",
            "The kettle's on. It knows things I don't.",
            "I buried a time capsule in 1952. It contains... a sandwich.",
        ],
        extra: &[],
        strip: "wizard",
        palette: 15,
    }])
}

/// The beach cast: just Yara, the mermaid-ring vendor who only stands
/// in the bushes while it rains (marriage.jpg). `rain_only` keeps her
/// off the map on clear days.
pub fn beach_cast() -> Vec<Npc> {
    with_extras(vec![Npc {
        id: 14,
        name: "Yara",
        x: 25.0,
        y: 21.0,
        facing: Dir::Down,
        ax: 25.0,
        ay: 21.0,
        target: None,
        path: Vec::new(),
        moving: false,
        friendship: 0,
        talk_pts_day: 0,
        gifts_week: 0,
        gifts_used: 0,
        marriageable: false,
        dating: false,
        married: false,
        rain_only: true,
        room_ok: false,
        said: 0,
        lines: &[
            "Rain brings the tide, and the tide brings... interesting things.",
            "The mermaid ring? 1000 gold, dear. Only works on someone you're courting.",
            "They say whoever wears it promised the sea. I just sell them.",
            "The tide left a bottle today. Ooh - shiny things are my favorite.",
            "Rain's good for my feet. They like the water.",
        ],
        extra: &[],
        strip: "yara",
        palette: 14,
    }])
}

/// BFS over walkable tiles from `from` to `to`: structures, water and
/// the bounds block, and villagers keep off crop soil. Returns tile-
/// centre waypoints after the start tile (the last is the exact `to`),
/// or None when no route exists. Fixed neighbour order keeps it
/// deterministic per seed.
pub(crate) fn stroll_path(
    map: &super::map::Map,
    from: (f32, f32),
    to: (f32, f32),
) -> Option<Vec<(f32, f32)>> {
    let passable = |x: i32, y: i32| {
        x >= 0 && y >= 0 && x < map.w && y < map.h
            && !map.blocked(x, y)
            && map.ground(x, y) != Ground::Soil
    };
    let (tx, ty) = (to.0.floor() as i32, to.1.floor() as i32);
    if !passable(tx, ty) {
        return None;
    }
    let (fx, fy) = (from.0.floor() as i32, from.1.floor() as i32);
    let (w, h) = (map.w, map.h);
    if fx < 0 || fy < 0 || fx >= w || fy >= h {
        return None; // off the map there is no route
    }
    if fx == tx && fy == ty {
        return Some(vec![to]);
    }
    let mut prev = vec![-1i64; (w * h) as usize];
    let mut queue = std::collections::VecDeque::new();
    prev[(fy * w + fx) as usize] = (fy * w + fx) as i64;
    queue.push_back((fx, fy));
    let mut found = false;
    while let Some((x, y)) = queue.pop_front() {
        if (x, y) == (tx, ty) {
            found = true;
            break;
        }
        for (nx, ny) in [(x, y - 1), (x + 1, y), (x, y + 1), (x - 1, y)] {
            if nx < 0 || ny < 0 || nx >= w || ny >= h {
                continue;
            }
            let ni = (ny * w + nx) as usize;
            if prev[ni] != -1 || !passable(nx, ny) {
                continue;
            }
            prev[ni] = (y * w + x) as i64;
            queue.push_back((nx, ny));
        }
    }
    if !found {
        return None;
    }
    let mut tiles = Vec::new();
    let mut cur = (tx, ty);
    while cur != (fx, fy) {
        tiles.push(cur);
        let p = prev[(cur.1 * w + cur.0) as usize];
        cur = ((p % w as i64) as i32, (p / w as i64) as i32);
    }
    tiles.reverse();
    let mut path: Vec<(f32, f32)> = tiles
        .iter()
        .map(|&(x, y)| (x as f32 + 0.5, y as f32 + 0.5))
        .collect();
    if let Some(last) = path.last_mut() {
        *last = to;
    }
    Some(path)
}

/// One frame of village life: stroll to a target or pick a new one near
/// the anchor. Shares the player's slide-walk so walls behave the same.
pub fn step(game: &mut super::Game) {
    for i in 0..game.npcs.len() {
        // rain-only vendors stay home in the sun
        if !game.npcs[i].active(game.weather) {
            continue;
        }
        // following a planned path: steer at the next waypoint
        if !game.npcs[i].path.is_empty() {
            let (wx, wy) = game.npcs[i].path[0];
            let (x, y) = (game.npcs[i].x, game.npcs[i].y);
            let (dx, dy) = (wx - x, wy - y);
            let dist = (dx * dx + dy * dy).sqrt();
            if dist < 0.3 {
                game.npcs[i].path.remove(0);
                if game.npcs[i].path.is_empty() {
                    game.npcs[i].target = None;
                    game.npcs[i].moving = false;
                }
                continue;
            }
            let (ux, uy) = (dx / dist, dy / dist);
            game.npcs[i].facing = facing_of(ux, uy);
            let step = AMBLE_SPEED / super::FPS as f32;
            let mut moved = false;
            if !game.map.blocked_point(x + ux * step, y) {
                game.npcs[i].x += ux * step;
                moved = true;
            }
            if !game.map.blocked_point(game.npcs[i].x, y + uy * step) {
                game.npcs[i].y += uy * step;
                moved = true;
            }
            game.npcs[i].moving = true;
            if !moved {
                // the route went stale (a door, a body) - give up and
                // let the idle roll pick a fresh stroll
                game.npcs[i].path.clear();
                game.npcs[i].target = None;
                game.npcs[i].moving = false;
            }
            continue;
        }
        game.npcs[i].moving = false;
        game.npcs[i].target = None;
        // idle: maybe pick a new stroll near the anchor - only ones a
        // real route exists for, so nobody pushes at a wall forever
        if game.rng.chance(AMBLE_ODDS) {
            let (ax, ay) = (game.npcs[i].ax, game.npcs[i].ay);
            let tx = ax + game.rng.gen_range(-AMBLE_RANGE, AMBLE_RANGE + 1) as f32;
            let ty = ay + game.rng.gen_range(-AMBLE_RANGE, AMBLE_RANGE + 1) as f32;
            // villagers keep off walls and the crop plots
            if !game.map.blocked_point(tx, ty)
                && game.map.ground(tx.floor() as i32, ty.floor() as i32) != Ground::Soil
            {
                if let Some(path) = stroll_path(
                    &game.map,
                    (game.npcs[i].x, game.npcs[i].y),
                    (tx, ty),
                ) {
                    if !path.is_empty() {
                        game.npcs[i].path = path;
                        game.npcs[i].target = Some((tx, ty));
                    }
                }
            }
        }
    }
}

/// Offer the held item to the nearest villager in talk reach. Canon's
/// cadence: two gifts a week each; the reaction follows their character
/// sheet, scoring canon points (+80 loved .. -40 hated). The item is only
/// consumed when the gift lands.
pub fn give(game: &mut super::Game) {
    let (px, py) = (game.player.x, game.player.y);
    let Some(i) = game
        .npcs
        .iter()
        .enumerate()
        .map(|(i, n)| (i, (n.x - px).hypot(n.y - py)))
        .filter(|(i, d)| *d <= TALK_REACH && game.npcs[*i].active(game.weather))
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
        .map(|(i, _)| i)
    else {
        return;
    };
    let Some(&(item, _)) = game.player.bag.get(game.player.held) else {
        game.event_log.push(format!("day {} - your bag is empty", game.day));
        return;
    };
    let week = (game.day - 1) / 7;
    let n = &mut game.npcs[i];
    if n.gifts_week != week {
        n.gifts_week = week;
        n.gifts_used = 0;
    }
    // the ring is a proposal, not a weekly gift - it bypasses the cap
    if item != ItemKind::Ring && n.gifts_used >= GIFTS_PER_WEEK {
        let name = n.name;
        game.talk_log.push(format!(
            "day {} - {}: I can't take another gift this week!",
            game.day, name
        ));
        return;
    }
    if item != ItemKind::Ring {
        n.gifts_used += 1;
    }
    let reaction = n.reaction(item);
    let t = taste(n.id);
    // middling reactions rotate through small pools; loved/hated keep
    // their per-NPC sheet lines
    let line = match reaction {
        Reaction::Loved => t.love_line,
        Reaction::Hated => t.hate_line,
        Reaction::Liked => GIFT_LIKED[game.rng.gen_range(0, GIFT_LIKED.len() as i32) as usize],
        Reaction::Disliked => {
            GIFT_DISLIKED[game.rng.gen_range(0, GIFT_DISLIKED.len() as i32) as usize]
        }
        Reaction::Neutral => GIFT_NEUTRAL[game.rng.gen_range(0, GIFT_NEUTRAL.len() as i32) as usize],
    };
    let pts = reaction.points();
    n.friendship = (n.friendship as i64 + pts as i64).clamp(0, MAX_PTS as i64) as u32;
    n.facing = facing_of(px - n.x, py - n.y);
    game.player.facing = facing_of(n.x - px, n.y - py);
    let name = n.name;
    game.talk_log
        .push(format!("day {} - {}: {}", game.day, name, line));
    // consume one of the held item
    let held = game.player.held;
    let slot = &mut game.player.bag[held];
    slot.1 -= 1;
    if slot.1 == 0 {
        game.player.bag.remove(held);
        if game.player.held >= game.player.bag.len() {
            game.player.held = game.player.bag.len().saturating_sub(1);
        }
    }
    super::shops::check_request(game, name, item);
    super::events::after_gift(game, i, item);
}

/// A farm animal - amble-only, no friendship or lines. The coop's
/// chickens (map-1-farm.jpg, answers-farming-chickens.jpg) start as
/// chicks, grow up, and lay eggs when happy; pets follow the player.
pub struct Critter {
    pub x: f32,
    pub y: f32,
    pub facing: Dir,
    /// The spot it pecks around (the coop yard)
    pub ax: f32,
    pub ay: f32,
    pub target: Option<(f32, f32)>,
    pub moving: bool,
    /// 0 = chicken, 5 = duck, 6 = goat, 7 = cow, 8 = sheep (Mary's
    /// farm, #25/#53); 1 parrot, 2 dog, 3 cat, 4 horse - the picker's
    /// pet, which follows the player across worlds
    pub kind: u8,
    /// The picker's breed/color choice within the species
    pub variant: u8,
    /// Days since hatching - livestock only; `CHICK_GROW_DAYS` to adult
    pub age_days: u64,
    /// 0-100 - pets and handling cheer them, they sag overnight; below
    /// `LAY_MOOD` an adult refuses to lay
    pub mood: u8,
    /// The day they were last petted (one cheer per day)
    pub petted_day: u64,
    /// A day-11 wanderer that hasn't been adopted yet - it roams the
    /// farm instead of following, until `Interact` + a name choice
    /// turns it into a pet
    pub stray: bool,
    /// The pet's name (empty until a stray is named; pets show their
    /// species instead)
    pub name: String,
    /// 0-5 care hearts - a pet gains one for a fed+petted day, loses
    /// one for a day with neither
    pub hearts: u8,
    /// The day the pet bowl was last filled
    pub fed_day: u64,
    /// Frames of happy-heart feedback left after being petted
    pub pet_fx: u8,
}

/// Days a chick needs to grow into a laying adult.
pub const CHICK_GROW_DAYS: u64 = 3;
/// Mood an adult needs to lay an egg.
pub const LAY_MOOD: u8 = 30;
/// Mood a pet/handling gives, once per day.
pub const PET_MOOD: u8 = 25;
/// Mood every livestock loses overnight.
pub const MOOD_DECAY: u8 = 20;

/// Is this critter a follow-me pet (kinds 1-4) rather than livestock?
pub fn is_pet(kind: u8) -> bool {
    (1..=4).contains(&kind)
}

/// Is this critter farm livestock (chicken/duck/goat/cow/sheep)
/// rather than a pet?
pub fn is_livestock(kind: u8) -> bool {
    matches!(kind, 0 | 5..=8)
}

/// Does this livestock lay eggs? Only the poultry do - the mammals
/// are scenery and petting companions for now (milk/wool is a
/// follow-up the designer hasn't specced).
pub fn lays_eggs(kind: u8) -> bool {
    kind == 0 || kind == 5
}

impl Critter {
    /// A pet that anchors on the player and chases after them.
    pub fn pet(kind: u8, variant: u8, x: f32, y: f32) -> Critter {
        Critter {
            x, y, facing: Dir::Down, ax: x, ay: y,
            target: None, moving: false, kind, variant,
            age_days: 0, mood: 100, petted_day: 0,
            stray: false, name: String::new(), hearts: 1, fed_day: 0,
            pet_fx: 0,
        }
    }

    /// A chick or duckling: young livestock that grows and lays later.
    pub fn chick(kind: u8, variant: u8, x: f32, y: f32) -> Critter {
        Critter {
            x, y, facing: Dir::Down, ax: x, ay: y,
            target: None, moving: false, kind, variant,
            age_days: 0, mood: 60, petted_day: 0,
            stray: false, name: String::new(), hearts: 0, fed_day: 0,
            pet_fx: 0,
        }
    }

    /// A grown animal - Mary's pasture stock arrives as adults.
    pub fn adult(kind: u8, variant: u8, x: f32, y: f32) -> Critter {
        Critter {
            age_days: CHICK_GROW_DAYS, mood: 80, ..Self::chick(kind, variant, x, y)
        }
    }

    /// The day-11 stray: a pet species that roams the farm until the
    /// player helps it and picks a name.
    pub fn stray(kind: u8, variant: u8, x: f32, y: f32) -> Critter {
        Critter {
            x, y, facing: Dir::Down, ax: x, ay: y,
            target: None, moving: false, kind, variant,
            age_days: 0, mood: 60, petted_day: 0,
            stray: true, name: String::new(), hearts: 0, fed_day: 0,
            pet_fx: 0,
        }
    }

    /// What to call this critter in log lines: the pet's name, else
    /// its species ("dog", "hen", "chick").
    pub fn label(&self) -> &str {
        if !self.name.is_empty() {
            return self.name.as_str();
        }
        match self.kind {
            0 => "chicken",
            1 => "parrot",
            2 => "dog",
            3 => "cat",
            4 => "horse",
            6 => "goat",
            7 => "cow",
            8 => "sheep",
            _ => "duck",
        }
    }

    /// All grown up - lays eggs (when happy) instead of being a chick.
    pub fn grown(&self) -> bool {
        self.age_days >= CHICK_GROW_DAYS
    }
}

/// Who lives in each enterable home: `(npc id, spot inside the 12x9
/// interior)`. Keys match the `home:*` world names. `home:farm` is the
/// player's - no occupants.
pub fn interior_occupants(key: &str) -> Option<&'static [(u8, f32, f32)]> {
    match key {
        "home:0" => Some(&[(4, 4.0, 3.0), (5, 8.0, 5.0)]),
        "home:1" => Some(&[(6, 4.0, 3.0)]),
        "home:2" => Some(&[(9, 4.0, 3.0)]),
        "home:3" => Some(&[(10, 4.0, 3.0), (12, 8.0, 5.0)]),
        "home:4" => Some(&[(11, 4.0, 3.0)]),
        "home:5" => Some(&[(8, 4.0, 3.0), (13, 8.0, 5.0)]),
        "home:wiz" => Some(&[(15, 4.0, 3.0)]),
        // Ria and Raina's room at Mary's Farm
        "home:mary" => Some(&[(17, 4.0, 3.0), (18, 8.0, 5.0)]),
        _ => None,
    }
}

/// The farm's chickens by the coop door - the design's two chicks.
pub fn farm_critters() -> Vec<Critter> {
    vec![
        Critter::chick(0, 0, 9.0, 19.5),
        Critter::chick(0, 1, 11.5, 21.5),
    ]
}

/// Mary's own herd - chickens, goats, cows and sheep inside the
/// fenced pasture (answers-farming-chickens.jpg + #53). The poultry
/// start as chicks and grow like yours; the mammals arrive grown.
pub fn marys_farm_critters() -> Vec<Critter> {
    vec![
        Critter::chick(0, 0, 7.5, 6.5),
        Critter::chick(0, 1, 14.5, 9.5),
        Critter::adult(6, 0, 6.5, 9.5),
        Critter::adult(6, 1, 15.5, 6.5),
        Critter::adult(7, 0, 9.5, 7.5),
        Critter::adult(7, 1, 13.5, 9.0),
        Critter::adult(8, 0, 11.5, 6.0),
        Critter::adult(8, 1, 8.5, 9.0),
        Critter::adult(8, 2, 15.0, 8.5),
    ]
}

/// One frame of hen life - the same wander as villagers but slower and
/// closer to home.
pub fn step_critters(game: &mut super::Game) {
    const HEN_SPEED: f32 = 1.2;
    const PET_SPEED: f32 = 4.2;
    const HEN_ODDS: f32 = 1.0 / 90.0;
    const HEN_RANGE: i32 = 2;
    for i in 0..game.critters.len() {
        if game.critters[i].pet_fx > 0 {
            game.critters[i].pet_fx -= 1;
        }
        // a stray wanders the farm like livestock until it's adopted
        let pet = is_pet(game.critters[i].kind) && !game.critters[i].stray;
        if pet {
            // a pet's home is its person - chase when beyond heel range
            let (px, py) = (game.player.x, game.player.y);
            game.critters[i].ax = px;
            game.critters[i].ay = py;
            if game.player.mounted && game.critters[i].kind == super::ranch::HORSE_KIND {
                // the mount IS under the rider - it carries them
                let c = &mut game.critters[i];
                c.x = px;
                c.y = py;
                c.facing = game.player.facing;
                c.moving = game.player.moving;
                c.target = None;
                continue;
            }
            let dx = px - game.critters[i].x;
            let dy = py - game.critters[i].y;
            if dx * dx + dy * dy > 2.0 * 2.0 {
                game.critters[i].target = Some((px, py));
            }
        }
        if let Some((tx, ty)) = game.critters[i].target {
            let (x, y) = (game.critters[i].x, game.critters[i].y);
            let (dx, dy) = (tx - x, ty - y);
            let dist = (dx * dx + dy * dy).sqrt();
            if dist < 0.1 {
                game.critters[i].target = None;
                game.critters[i].moving = false;
                continue;
            }
            let (ux, uy) = (dx / dist, dy / dist);
            game.critters[i].facing = facing_of(ux, uy);
            let step = (if pet { PET_SPEED } else { HEN_SPEED }) / super::FPS as f32;
            let mut moved = false;
            if !game.map.blocked_point(x + ux * step, y) {
                game.critters[i].x += ux * step;
                moved = true;
            }
            if !game.map.blocked_point(game.critters[i].x, y + uy * step) {
                game.critters[i].y += uy * step;
                moved = true;
            }
            game.critters[i].moving = moved;
            if !moved {
                game.critters[i].target = None;
            }
            continue;
        }
        game.critters[i].moving = false;
        if game.rng.chance(HEN_ODDS) {
            let (ax, ay) = (game.critters[i].ax, game.critters[i].ay);
            let tx = ax + game.rng.gen_range(-HEN_RANGE, HEN_RANGE + 1) as f32;
            let ty = ay + game.rng.gen_range(-HEN_RANGE, HEN_RANGE + 1) as f32;
            if !game.map.blocked_point(tx, ty)
                && game.map.ground(tx.floor() as i32, ty.floor() as i32) != Ground::Soil
            {
                game.critters[i].target = Some((tx, ty));
            }
        }
    }
}

/// Cycle which bag slot the player is holding (skips empties).
pub fn cycle_item(game: &mut super::Game) {
    if game.player.bag.is_empty() {
        game.player.held = 0;
        return;
    }
    game.player.held = (game.player.held + 1) % game.player.bag.len();
}

/// The coarse 4-way facing for a unit direction.
pub fn facing_of(ux: f32, uy: f32) -> Dir {
    if ux.abs() > uy.abs() {
        if ux > 0.0 { Dir::Right } else { Dir::Left }
    } else if uy > 0.0 {
        Dir::Down
    } else {
        Dir::Up
    }
}
