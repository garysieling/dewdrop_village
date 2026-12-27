//! The scene/quest/mailbox framework (#28): every scripted beat -
//! Olivia's star scenes, Bia's letter and barn offer, future NPC
//! stories - is a `Beat` in one table with a structured `Trigger`,
//! fired once via a `story:<id>` flag.
//!
//! Two kinds:
//! - `Choice`: pauses on `PendingChoice`/`Command::Choice` - the
//!   designer's three-answer scenes.
//! - `Auto`: resolves itself the frame its trigger passes - letters,
//!   offers, and other non-choice outcomes that shouldn't pause play.
//!
//! Interaction-triggered confrontations (the jealousy scene, the
//! day-11 stray naming) are NOT beats - they're proximity/gift
//! reactions living in events.rs/ranch.rs as their own `ChoiceKind`s.
//!
//! The pages are partly illegible - `[?]` outcomes got reasonable
//! three-option writes; see each beat's comment.

use super::npcs::ItemKind;
use super::shops::hour;
use super::{ChoiceKind, Game, PendingChoice};
use super::weather::Weather;

/// Where a beat can fire.
#[derive(Clone, Copy)]
enum Zone {
    /// A named world ("village", "beach", "meadows", "home:0", ...)
    World(&'static str),
    /// Inside a world, within `r` tiles of (x, y) - the magazine scene
    /// happens at Olivia's front door (entering needs 3 stars, and
    /// this beat is a 2-star one)
    Near(&'static str, f32, f32, f32),
    /// Anywhere
    Any,
}

/// When a beat may fire. All set fields must pass.
struct Trigger {
    /// The npc whose friendship gates the beat (star threshold)
    npc: Option<u8>,
    min_stars: u32,
    /// [start, end) game hours; None = any time
    hours: Option<(u8, u8)>,
    /// Required weather; None = any sky
    weather: Option<Weather>,
    zone: Zone,
    /// Flags that must already be set (chain beats)
    needs: &'static [&'static str],
}

/// What resolving a beat does, mechanically.
enum Effect {
    /// Friendship delta on the beat's npc (negative costs stars)
    Pts(i32),
    /// Set a flag (chain beats, once-only markers)
    Flag(&'static str),
    /// Item reward into the bag
    Item(ItemKind, u16),
    /// Bia's letter lands in the mailbox (quest.rs mechanics)
    BarnLetter,
    /// Bia's barn offer goes live (quest.rs mechanics)
    BarnOffer,
    /// An event_log line, day-prefixed
    Event(&'static str),
}

/// One picked answer's fallout.
struct Outcome {
    /// The reaction line, logged as "<npc>: <line>"
    line: &'static str,
    fx: &'static [Effect],
}

const NO_FX: &[Effect] = &[];

enum BeatKind {
    /// Pauses on the player's pick - prompt + three answers
    Choice {
        prompt: &'static str,
        options: [&'static str; 3],
        outcomes: [Outcome; 3],
    },
    /// Resolves itself the frame the trigger passes - letters,
    /// offers, notices. `lines` go to talk_log, `fx` does the rest.
    Auto {
        lines: &'static [&'static str],
        fx: &'static [Effect],
    },
}

struct Beat {
    /// Fired-once flag suffix: "story:<id>"
    id: &'static str,
    /// Friendship target for `Pts` effects and PendingChoice.npc
    /// (u8::MAX for beats with no npc)
    npc: u8,
    trigger: Trigger,
    kind: BeatKind,
}

const OLIVIA: u8 = 4;
const NOBODY: u8 = u8::MAX;

const fn trig(
    npc: Option<u8>,
    min_stars: u32,
    hours: Option<(u8, u8)>,
    zone: Zone,
    needs: &'static [&'static str],
) -> Trigger {
    Trigger { npc, min_stars, hours, weather: None, zone, needs }
}

/// The beat table, in check order. `story:` flags mark fired beats.
static BEATS: [Beat; 9] = [
    // ---- Bia's barn quest: the mailbox beats (quest.rs feeds the
    // trigger flags; the letter and offer are Auto - no choice) ----
    Beat {
        id: "bia_letter",
        npc: NOBODY,
        trigger: trig(None, 0, None, Zone::Any, &["bia:letter_due"]),
        kind: BeatKind::Auto {
            lines: &[],
            fx: &[Effect::BarnLetter, Effect::Event("a letter arrived in the mailbox")],
        },
    },
    Beat {
        id: "bia_offer",
        npc: NOBODY,
        trigger: trig(None, 0, None, Zone::Any, &["bia:offer_due"]),
        kind: BeatKind::Auto {
            lines: &[],
            fx: &[
                Effect::BarnOffer,
                Effect::Event(
                    "Bia wants to build you a storage barn - find the \
                     marked plot by the field.",
                ),
            ],
        },
    },
    // ---- Olivia's friendship scenes (friendship-olivia-part2/3/4.jpg)
    // 2 stars: the magazine fight at her front door, 9am
    Beat {
        id: "olivia_magazine",
        npc: OLIVIA,
        trigger: trig(
            Some(OLIVIA), 2, Some((9, 10)),
            Zone::Near("village", 10.5, 26.5, 4.5), &[],
        ),
        kind: BeatKind::Choice {
            prompt: "Olivia and Nora are wrestling over a magazine. \
                     \"Who reads it first?!\" Olivia begs.",
            options: [
                "Nora should read it first.",
                "Olivia should read it first.",
                "You two take turns - share it!",
            ],
            outcomes: [
                Outcome {
                    line: "Olivia storms off - that was NOT the answer.",
                    fx: &[Effect::Pts(-100)],
                },
                Outcome {
                    line: "Olivia grins and hugs the magazine.",
                    fx: &[Effect::Pts(40)],
                },
                Outcome {
                    line: "They actually laugh and take turns. Progress!",
                    fx: &[Effect::Pts(20)],
                },
            ],
        },
    },
    // 3 stars: the kitchen jar, 5pm, inside their house
    Beat {
        id: "olivia_jar",
        npc: OLIVIA,
        trigger: trig(
            Some(OLIVIA), 3, Some((17, 18)),
            Zone::World("home:0"), &[],
        ),
        kind: BeatKind::Choice {
            prompt: "Olivia can't open a jar in the kitchen. \
                     \"Can you help?\"",
            options: [
                "Here, let me twist the lid.",
                "Sorry, I'm busy.",
                "Want a cookie instead?",
            ],
            outcomes: [
                Outcome {
                    line: "Pop! She laughs - 'you're a lifesaver.'",
                    fx: &[Effect::Pts(60)],
                },
                Outcome {
                    line: "She sighs and wrestles the jar alone.",
                    fx: &[Effect::Pts(-100)],
                },
                Outcome {
                    line: "A cookie trade - small but friendly.",
                    fx: &[Effect::Pts(20)],
                },
            ],
        },
    },
    // 3 stars: the beach, 10am - grandmother's necklace missing
    Beat {
        id: "olivia_necklace",
        npc: OLIVIA,
        trigger: trig(
            Some(OLIVIA), 3, Some((10, 11)),
            Zone::World("beach"), &[],
        ),
        kind: BeatKind::Choice {
            prompt: "Olivia is crying by the road - her grandmother's \
                     necklace is missing!",
            options: [
                "Let's search the sand together.",
                "I'll just buy you a new one.",
                "Maybe it washed out to sea.",
            ],
            outcomes: [
                Outcome {
                    line: "You find it glittering near the road! \
                           She's overjoyed.",
                    fx: &[
                        Effect::Pts(80),
                        Effect::Flag("olivia:necklace_found"),
                    ],
                },
                Outcome {
                    line: "A replacement isn't the same, and she knows it.",
                    fx: &[Effect::Pts(-80)],
                },
                Outcome {
                    line: "She wipes her eyes, not convinced.",
                    fx: &[Effect::Pts(-40)],
                },
            ],
        },
    },
    // necklace return: next time you're in the village after the
    // search - the found necklace goes back, once
    Beat {
        id: "olivia_necklace_return",
        npc: OLIVIA,
        trigger: trig(
            Some(OLIVIA), 3, Some((8, 20)),
            Zone::World("village"), &["olivia:necklace_found"],
        ),
        kind: BeatKind::Choice {
            prompt: "You found her grandmother's necklace by the road!",
            options: [
                "Here it is - good as new.",
                "Actually... can I keep it?",
                "Um, I'll think about it.",
            ],
            outcomes: [
                Outcome {
                    line: "She hugs you - 'you really get me.'",
                    fx: &[Effect::Pts(100)],
                },
                Outcome {
                    line: "Her face falls. That was cold.",
                    fx: &[Effect::Pts(-100)],
                },
                Outcome {
                    line: "She waits, necklace glinting hopefully.",
                    fx: NO_FX,
                },
            ],
        },
    },
    // 4 stars: the woods selfie afternoon, 3pm in the Meadows
    Beat {
        id: "olivia_woods",
        npc: OLIVIA,
        trigger: trig(
            Some(OLIVIA), 4, Some((15, 16)),
            Zone::World("meadows"), &[],
        ),
        kind: BeatKind::Choice {
            prompt: "Olivia is waiting in the woods with her camera. \
                     \"Selfies?! Come on!\"",
            options: [
                "Let's take proper portraits!",
                "Silly faces and weird angles!",
                "I'm too tired - maybe tomorrow.",
            ],
            outcomes: [
                Outcome {
                    line: "Perfect shots - she wants to frame them all.",
                    fx: &[Effect::Pts(80)],
                },
                Outcome {
                    line: "Silly photos, big laughs. She loves them anyway.",
                    fx: &[Effect::Pts(40)],
                },
                Outcome {
                    line: "She puts the camera away, a little hurt.",
                    fx: &[Effect::Pts(-60)],
                },
            ],
        },
    },
    // 5 stars: the morning door invite to Sweet Treat (~4pm)
    Beat {
        id: "olivia_invite",
        npc: OLIVIA,
        trigger: trig(
            Some(OLIVIA), 5, Some((7, 11)),
            Zone::World("farm"), &[],
        ),
        kind: BeatKind::Choice {
            prompt: "Olivia is at your door! \"Sweet Treat has cake \
                     at 4 - will you come?\"",
            options: [
                "I'd love to! See you at 4.",
                "Rain check?",
                "Only if there's pie too.",
            ],
            outcomes: [
                Outcome {
                    line: "She grins - 'it's a date!'",
                    fx: &[Effect::Flag("olivia:cake_pending")],
                },
                Outcome {
                    line: "'No worries! See you around.'",
                    fx: NO_FX,
                },
                Outcome {
                    line: "'Pie AND cake? Sold!'",
                    fx: &[Effect::Flag("olivia:cake_pending")],
                },
            ],
        },
    },
    // 5 stars: the Sweet Treat cake afternoon, 4pm (abstracted -
    // the shop itself lands with #25's maps)
    Beat {
        id: "olivia_cake",
        npc: OLIVIA,
        trigger: trig(
            Some(OLIVIA), 5, Some((16, 17)),
            Zone::World("farm"), &["olivia:cake_pending"],
        ),
        kind: BeatKind::Choice {
            prompt: "At Sweet Treat, Olivia shares a slice of coconut \
                     cake. The lady in the pink apron asks about \
                     her job.",
            options: [
                "I only do it for money.",
                "It's pretty fun!",
                "It's a lot of work, but I like it.",
            ],
            outcomes: [
                Outcome {
                    line: "Olivia's smile fades a little.",
                    fx: &[Effect::Pts(-40)],
                },
                Outcome {
                    line: "Olivia rewards you with cake and a quick \
                           side hug.",
                    fx: &[Effect::Pts(80), Effect::Item(ItemKind::Food, 1)],
                },
                Outcome {
                    line: "Honest answer - she laughs and shares the \
                           last bite.",
                    fx: &[Effect::Pts(60), Effect::Item(ItemKind::Food, 1)],
                },
            ],
        },
    },
];

/// The npc wherever they're parked - beats can fire on a world where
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

fn npc_name(game: &Game, id: u8) -> &'static str {
    game.npcs
        .iter()
        .chain(game.worlds.values().flat_map(|w| w.1.iter()))
        .find(|n| n.id == id)
        .map(|n| n.name)
        .unwrap_or("someone")
}

fn zone_hit(game: &Game, z: Zone) -> bool {
    match z {
        Zone::Any => true,
        Zone::World(w) => game.loc == w,
        Zone::Near(w, x, y, r) => {
            game.loc == w
                && (game.player.x - x).hypot(game.player.y - y) <= r
        }
    }
}

fn trigger_hit(game: &Game, t: &Trigger) -> bool {
    if let Some(npc) = t.npc {
        if npc_stars(game, npc) < t.min_stars {
            return false;
        }
    }
    if let Some(h) = t.hours {
        let hour = hour(game.tick_of_day);
        if !(h.0..h.1).contains(&hour) {
            return false;
        }
    }
    if let Some(w) = t.weather {
        if game.weather != w {
            return false;
        }
    }
    if !zone_hit(game, t.zone) {
        return false;
    }
    t.needs.iter().all(|f| game.flags.contains(*f))
}

/// Apply a beat's mechanical effects. `npc` is the beat's friendship
/// target (u8::MAX for npc-less beats).
fn apply_fx(game: &mut Game, npc: u8, fx: &[Effect]) {
    let day = game.day;
    for e in fx {
        match e {
            Effect::Pts(pts) => {
                if let Some(n) = npc_mut(game, npc) {
                    n.friendship = (n.friendship as i64 + *pts as i64)
                        .clamp(0, super::npcs::MAX_PTS as i64) as u32;
                }
            }
            Effect::Flag(f) => {
                game.flags.insert((*f).to_string());
            }
            Effect::Item(item, count) => {
                super::shops::merge_stack(&mut game.player.bag, *item, *count);
            }
            Effect::BarnLetter => game.barn_letter = true,
            Effect::BarnOffer => game.barn_offer = true,
            Effect::Event(line) => {
                game.event_log.push(format!("day {} - {}", day, line));
            }
        }
    }
}

/// Once a frame: fire the first beat whose trigger passes. A live
/// `pending_choice` pauses the table; Auto beats never pause it.
pub fn check(game: &mut Game) {
    if game.pending_choice.is_some() || game.paused {
        return;
    }
    for (idx, b) in BEATS.iter().enumerate() {
        let flag = format!("story:{}", b.id);
        if game.flags.contains(&flag) || !trigger_hit(game, &b.trigger) {
            continue;
        }
        game.flags.insert(flag);
        match &b.kind {
            BeatKind::Auto { lines, fx } => {
                let day = game.day;
                for line in *lines {
                    game.talk_log.push(format!("day {} - {}", day, line));
                }
                apply_fx(game, b.npc, fx);
            }
            BeatKind::Choice { prompt, options, .. } => {
                game.pending_choice = Some(PendingChoice {
                    kind: ChoiceKind::Story,
                    beat: idx as u16,
                    npc: b.npc,
                    prompt: (*prompt).to_string(),
                    options: *options,
                });
                game.talk_log.push(format!(
                    "day {} - a scene with {} - answer with 1, 2 or 3!",
                    game.day,
                    npc_name(game, b.npc)
                ));
                return;
            }
        }
    }
}

/// Midnight: a cake invite is for THAT afternoon - miss the 4pm
/// window and the pending flag expires (the invite beat itself is
/// once-only, so there's no second chance).
pub fn day_roll(game: &mut Game) {
    game.flags.remove("olivia:cake_pending");
}

/// `Command::Choice` on a `Story` beat: apply the picked outcome -
/// the reaction line plus its effects - then let milestone events run.
pub fn resolve(game: &mut Game, beat: u16, pick: usize) {
    let Some(b) = BEATS.get(beat as usize) else {
        return;
    };
    let BeatKind::Choice { outcomes, .. } = &b.kind else {
        return;
    };
    let pick = pick.min(outcomes.len() - 1);
    let o = &outcomes[pick];
    let day = game.day;
    let name = npc_name(game, b.npc);
    game.talk_log.push(format!("day {} - {}: {}", day, name, o.line));
    apply_fx(game, b.npc, o.fx);
    super::events::check(game);
}
