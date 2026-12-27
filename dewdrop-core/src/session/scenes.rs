//! Olivia's friendship scenes (friendship-olivia-part2/3/4.jpg):
//! scripted beats keyed by star threshold + time + place, resolved
//! through the same `PendingChoice`/`Command::Choice` plumbing as the
//! jealousy scene. Each fires once; outcomes nudge friendship and set
//! chain flags for multi-part beats (necklace return, cake invite).
//!
//! The pages are partly illegible - `[?]` outcomes got reasonable
//! three-option writes; #28 generalizes this table into the real
//! scene/quest framework.

use super::npcs::ItemKind;
use super::shops::hour;
use super::{ChoiceKind, Game, PendingChoice};

/// Where a scene can fire.
#[derive(Clone, Copy)]
enum Zone {
    /// A named world ("village", "beach", "meadows", "home:0", ...)
    World(&'static str),
    /// Inside a world, within `r` tiles of (x, y) - the magazine scene
    /// happens at Olivia's front door (entering needs 3 stars, and
    /// this beat is a 2-star one)
    Near(&'static str, f32, f32, f32),
}

/// What one picked option does.
struct Outcome {
    /// Friendship delta for the scene's npc (negative costs stars)
    pts: i32,
    /// A flag to set on resolve (chain beats, once-only rewards)
    flag: Option<&'static str>,
    /// Item reward into the bag
    item: Option<ItemKind>,
    /// The reaction line logged
    line: &'static str,
}

struct Scene {
    /// Fired-once flag suffix: "scene:<id>"
    id: &'static str,
    /// The npc whose friendship moves (always Olivia for now)
    npc: u8,
    min_stars: u32,
    /// [start, end) game hours
    hours: (u8, u8),
    zone: Zone,
    /// Extra flag that must already be set (chain beats)
    needs: Option<&'static str>,
    prompt: &'static str,
    options: [&'static str; 3],
    outcomes: [Outcome; 3],
}

const OLIVIA: u8 = 4;

const fn out(
    pts: i32,
    flag: Option<&'static str>,
    item: Option<ItemKind>,
    line: &'static str,
) -> Outcome {
    Outcome {
        pts,
        flag,
        item,
        line,
    }
}

/// The scene table, in check order. `scene:` flags mark fired beats.
static SCENES: [Scene; 7] = [
    // 2 stars: the magazine fight at her front door, 9am
    Scene {
        id: "magazine",
        npc: OLIVIA,
        min_stars: 2,
        hours: (9, 10),
        zone: Zone::Near("village", 10.5, 26.5, 4.5),
        needs: None,
        prompt: "Olivia and Nora are wrestling over a magazine. \
                     \"Who reads it first?!\" Olivia begs.",
        options: [
            "Nora should read it first.",
            "Olivia should read it first.",
            "You two take turns - share it!",
        ],
        outcomes: [
            out(
                -100,
                None,
                None,
                "Olivia storms off - that was NOT the answer.",
            ),
            out(40, None, None, "Olivia grins and hugs the magazine."),
            out(
                20,
                None,
                None,
                "They actually laugh and take turns. Progress!",
            ),
        ],
    },
    // 3 stars: the kitchen jar, 5pm, inside their house
    Scene {
        id: "jar",
        npc: OLIVIA,
        min_stars: 3,
        hours: (17, 18),
        zone: Zone::World("home:0"),
        needs: None,
        prompt: "Olivia can't open a jar in the kitchen. \
                     \"Can you help?\"",
        options: [
            "Here, let me twist the lid.",
            "Sorry, I'm busy.",
            "Want a cookie instead?",
        ],
        outcomes: [
            out(60, None, None, "Pop! She laughs - 'you're a lifesaver.'"),
            out(-100, None, None, "She sighs and wrestles the jar alone."),
            out(20, None, None, "A cookie trade - small but friendly."),
        ],
    },
    // 3 stars: the beach, 10am - grandmother's necklace missing
    Scene {
        id: "necklace",
        npc: OLIVIA,
        min_stars: 3,
        hours: (10, 11),
        zone: Zone::World("beach"),
        needs: None,
        prompt: "Olivia is crying by the road - her grandmother's \
                     necklace is missing!",
        options: [
            "Let's search the sand together.",
            "I'll just buy you a new one.",
            "Maybe it washed out to sea.",
        ],
        outcomes: [
            out(
                80,
                Some("olivia:necklace_found"),
                None,
                "You find it glittering near the road! She's overjoyed.",
            ),
            out(
                -80,
                None,
                None,
                "A replacement isn't the same, and she knows it.",
            ),
            out(-40, None, None, "She wipes her eyes, not convinced."),
        ],
    },
    // necklace return: next time you're in the village after the
    // search - the found necklace goes back, once
    Scene {
        id: "necklace_return",
        npc: OLIVIA,
        min_stars: 3,
        hours: (8, 20),
        zone: Zone::World("village"),
        needs: Some("olivia:necklace_found"),
        prompt: "You found her grandmother's necklace by the road!",
        options: [
            "Here it is - good as new.",
            "Actually... can I keep it?",
            "Um, I'll think about it.",
        ],
        outcomes: [
            out(100, None, None, "She hugs you - 'you really get me.'"),
            out(-100, None, None, "Her face falls. That was cold."),
            out(0, None, None, "She waits, necklace glinting hopefully."),
        ],
    },
    // 4 stars: the woods selfie afternoon, 3pm in the Meadows
    Scene {
        id: "woods",
        npc: OLIVIA,
        min_stars: 4,
        hours: (15, 16),
        zone: Zone::World("meadows"),
        needs: None,
        prompt: "Olivia is waiting in the woods with her camera. \
                     \"Selfies?! Come on!\"",
        options: [
            "Let's take proper portraits!",
            "Silly faces and weird angles!",
            "I'm too tired - maybe tomorrow.",
        ],
        outcomes: [
            out(
                80,
                None,
                None,
                "Perfect shots - she wants to frame them all.",
            ),
            out(
                40,
                None,
                None,
                "Silly photos, big laughs. She loves them anyway.",
            ),
            out(-60, None, None, "She puts the camera away, a little hurt."),
        ],
    },
    // 5 stars: the morning door invite to Sweet Treat (~4pm)
    Scene {
        id: "invite",
        npc: OLIVIA,
        min_stars: 5,
        hours: (7, 11),
        zone: Zone::World("farm"),
        needs: None,
        prompt: "Olivia is at your door! \"Sweet Treat has cake \
                     at 4 - will you come?\"",
        options: [
            "I'd love to! See you at 4.",
            "Rain check?",
            "Only if there's pie too.",
        ],
        outcomes: [
            out(
                0,
                Some("olivia:cake_pending"),
                None,
                "She grins - 'it's a date!'",
            ),
            out(0, None, None, "'No worries! See you around.'"),
            out(
                0,
                Some("olivia:cake_pending"),
                None,
                "'Pie AND cake? Sold!'",
            ),
        ],
    },
    // 5 stars: the Sweet Treat cake afternoon, 4pm (abstracted -
    // the shop itself lands with #25's maps)
    Scene {
        id: "cake",
        npc: OLIVIA,
        min_stars: 5,
        hours: (16, 17),
        zone: Zone::World("farm"),
        needs: Some("olivia:cake_pending"),
        prompt: "At Sweet Treat, Olivia shares a slice of coconut \
                     cake. The lady in the pink apron asks about \
                     her job.",
        options: [
            "I only do it for money.",
            "It's pretty fun!",
            "It's a lot of work, but I like it.",
        ],
        outcomes: [
            out(-40, None, None, "Olivia's smile fades a little."),
            out(
                80,
                None,
                Some(ItemKind::Food),
                "Olivia rewards you with cake and a quick side hug.",
            ),
            out(
                60,
                None,
                Some(ItemKind::Food),
                "Honest answer - she laughs and shares the last bite.",
            ),
        ],
    },
];

fn scenes() -> &'static [Scene] {
    &SCENES
}

/// Midnight: a cake invite is for THAT afternoon - miss the 4pm window
/// and the pending flag expires (the invite scene itself is once-only,
/// so there's no second chance).
pub fn day_roll(game: &mut Game) {
    game.flags.remove("olivia:cake_pending");
}

/// The npc wherever they're parked - scenes can fire on a world where
/// the cast isn't standing, but their friendship still lives on them.
fn npc_mut(game: &mut Game, id: u8) -> Option<&mut super::npcs::Npc> {
    if let Some(n) = game.npcs.iter_mut().find(|n| n.id == id) {
        return Some(n);
    }
    for (_, cast, _) in game.worlds.values_mut() {
        if let Some(n) = cast.iter_mut().find(|n| n.id == id) {
            return Some(n);
        }
    }
    None
}

fn npc_stars(game: &Game, id: u8) -> u32 {
    game.npcs
        .iter()
        .chain(game.worlds.values().flat_map(|w| w.1.iter()))
        .find(|n| n.id == id)
        .map(|n| n.stars())
        .unwrap_or(0)
}

fn zone_hit(game: &Game, z: Zone) -> bool {
    match z {
        Zone::World(w) => game.loc == w,
        Zone::Near(w, x, y, r) => {
            game.loc == w && (game.player.x - x).hypot(game.player.y - y) <= r
        }
    }
}

/// Once a frame: fire the first scene whose gates all pass. Only one
/// pending scene at a time - a live `pending_choice` pauses the table.
pub fn check(game: &mut Game) {
    if game.pending_choice.is_some() || game.paused {
        return;
    }
    let h = hour(game.tick_of_day);
    for (idx, s) in scenes().iter().enumerate() {
        let flag = format!("scene:{}", s.id);
        if game.flags.contains(&flag) {
            continue;
        }
        if let Some(n) = s.needs {
            if !game.flags.contains(n) {
                continue;
            }
        }
        if !(s.hours.0..s.hours.1).contains(&h) {
            continue;
        }
        if !zone_hit(game, s.zone) {
            continue;
        }
        if npc_stars(game, s.npc) < s.min_stars {
            continue;
        }
        game.flags.insert(flag);
        game.pending_choice = Some(PendingChoice {
            kind: ChoiceKind::Scene,
            scene: idx as u8,
            npc: s.npc,
            prompt: s.prompt.to_string(),
            options: s.options,
        });
        game.talk_log.push(format!(
            "day {} - a scene with {} - answer with 1, 2 or 3!",
            game.day,
            npc_name(game, s.npc)
        ));
        return;
    }
}

fn npc_name(game: &Game, id: u8) -> &'static str {
    game.npcs
        .iter()
        .chain(game.worlds.values().flat_map(|w| w.1.iter()))
        .find(|n| n.id == id)
        .map(|n| n.name)
        .unwrap_or("someone")
}

/// `Command::Choice` on a `Scene`: apply the picked outcome - friendship
/// delta, chain flags, item rewards - then let milestone events run.
pub fn resolve(game: &mut Game, scene: u8, pick: usize) {
    let Some(s) = SCENES.get(scene as usize) else {
        return;
    };
    let pick = pick.min(s.outcomes.len() - 1);
    let o = &s.outcomes[pick];
    let day = game.day;
    if let Some(n) = npc_mut(game, s.npc) {
        n.friendship =
            (n.friendship as i64 + o.pts as i64).clamp(0, super::npcs::MAX_PTS as i64) as u32;
        let name = n.name;
        game.talk_log
            .push(format!("day {} - {}: {}", day, name, o.line));
    }
    if let Some(f) = o.flag {
        game.flags.insert(f.to_string());
    }
    if let Some(item) = o.item {
        super::shops::merge_stack(&mut game.player.bag, item, 1);
    }
    super::events::check(game);
}
