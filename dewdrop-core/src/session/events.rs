//! Heart events (#10): the design's scripted beats riding the star
//! meter. Fired-once markers live in `Game::flags`; the events fire on
//! friendship changes (`check` after every point award, `after_gift`
//! when a gift lands). Canon + sheet sources:
//! - Haveir mails the flower note at the first star (npcs.md).
//! - 3 stars = they let you into their room (friendship-stars page).
//! - 5 stars = dating; flowers from Haveir's shop are the ask
//!   (dating.jpg). A flower to a marriageable 5+ star villager dates them.
//! - The jealousy scene: dating partners who see another get flowers
//!   sour (-40); the design's three-answer confrontation waits on a
//!   choice UI (#15).

use super::npcs::{ItemKind, PTS_PER_STAR, TALK_REACH, DATING_STARS, MARRIED_STARS};
use super::Game;

/// How close a jealous partner must be to witness the gift, tiles.
pub const JEALOUSY_SIGHT: f32 = 6.0;

/// What a `PendingChoice` is asking about - the jealousy scene and the
/// day-11 stray naming share the numbered-pick plumbing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChoiceKind {
    /// A dating partner caught you gifting someone else
    Jealousy,
    /// The day-11 stray: pick one of the offered names to adopt it
    PetName,
    /// A story beat awaiting the player's pick (story.rs table)
    Story,
}

/// A scene paused on the player's pick - the dating.jpg confrontation:
/// a dating partner caught you giving a flower to someone else and
/// demands an answer. Resolved by `Command::Choice`.
pub struct PendingChoice {
    /// Which scene this is - resolves differently per kind
    pub kind: ChoiceKind,
    /// Index into the story beat table for `ChoiceKind::Story` (0 otherwise)
    pub beat: u16,
    /// The partner's npc id (looked up again at resolve - they may be
    /// parked in another world by then); unused for `PetName`
    pub npc: u8,
    /// Shown over the options in the scene box
    pub prompt: String,
    /// The three answers, designer-style
    pub options: [&'static str; 3],
}

/// `Command::Choice`: apply the picked answer's fallout. The design's
/// three outcomes: deflect (-20, still dating), apologize (+20, still
/// dating), or defy them (-80 and they dump you).
pub fn resolve_choice(game: &mut Game, pick: usize) {
    let Some(c) = game.pending_choice.take() else {
        return;
    };
    let pick = pick.min(2);
    game.talk_log
        .push(format!("day {} - you: {}", game.day, c.options[pick]));
    if c.kind == ChoiceKind::PetName {
        super::ranch::adopt_stray(game, c.options[pick]);
        return;
    }
    if c.kind == ChoiceKind::Story {
        super::story::resolve(game, c.beat, pick);
        return;
    }
    // find the partner wherever they're parked
    let day = game.day;
    let mut found = None;
    if let Some(n) = game.npcs.iter_mut().find(|n| n.id == c.npc) {
        found = Some(n);
    } else {
        for (_, cast, _) in game.worlds.values_mut() {
            if let Some(n) = cast.iter_mut().find(|n| n.id == c.npc) {
                found = Some(n);
                break;
            }
        }
    }
    let Some(n) = found else {
        return;
    };
    match pick {
        0 => {
            n.friendship = n.friendship.saturating_sub(20);
            game.talk_log.push(format!(
                "day {} - {}: ...Fine. FINE. But I saw it.",
                day, n.name
            ));
        }
        1 => {
            n.friendship = (n.friendship + 20).min(super::npcs::MAX_PTS);
            game.talk_log.push(format!(
                "day {} - {}: Okay. Okay, I believe you. Don't make me regret it.",
                day, n.name
            ));
        }
        _ => {
            n.friendship = n.friendship.saturating_sub(80);
            n.dating = false;
            game.talk_log.push(format!(
                "day {} - {}: Then you can see them WITHOUT me. We're done!",
                day, n.name
            ));
            game.event_log
                .push(format!("day {} - {} broke up with you.", day, n.name));
        }
    }
    check(game);
}

/// Milestone events that fire once. Called wherever friendship moves.
pub fn check(game: &mut Game) {
    // Haveir's letter on the very first star with anyone - he mails the
    // note explaining flowers (the sheets credit him with it).
    if !game.flags.contains("haveirs_letter")
        && game.npcs.iter().any(|n| n.friendship >= PTS_PER_STAR)
    {
        game.flags.insert("haveirs_letter".to_string());
        game.event_log.push(format!(
            "day {} - mail, HAVEIR'S STORE: Saw your first friendship \
             star! Around here a flower from my shop is how folks ask \
             someone out. Good luck, neighbor. - Haveir",
            game.day
        ));
    }
    // 3 stars: they trust you with their room (enforced when interiors
    // exist - the flag is live now)
    for i in 0..game.npcs.len() {
        let key = format!("room:{}", game.npcs[i].id);
        if !game.npcs[i].room_ok
            && game.npcs[i].friendship >= PTS_PER_STAR * 3
            && !game.flags.contains(&key)
        {
            game.flags.insert(key);
            game.npcs[i].room_ok = true;
            let name = game.npcs[i].name;
            game.talk_log.push(format!(
                "day {} - {}: Hey - you can come by my room sometime.",
                game.day, name
            ));
        }
    }
    // 10 stars while dating = engaged (answers-stars-marry.jpg). The
    // state itself is derived on `Npc::engaged()`; the flag only marks
    // that the player heard the news, and re-arms if the friendship
    // drops back below the tier.
    for i in 0..game.npcs.len() {
        let key = format!("engaged:{}", game.npcs[i].id);
        if game.npcs[i].engaged() {
            if !game.flags.contains(&key) {
                game.flags.insert(key);
                let name = game.npcs[i].name;
                game.talk_log.push(format!(
                    "day {} - {}: ...I think we're engaged now.",
                    game.day, name
                ));
            }
        } else {
            game.flags.remove(&key);
        }
    }
}

/// Runs when a gift lands on npc `i`: the dating ask, the mermaid-ring
/// proposal, and the jealousy beat. Called from `npcs::give` after the
/// points are scored.
pub fn after_gift(game: &mut Game, i: usize, item: ItemKind) {
    // The mermaid ring: a proposal. It lands only on an engaged,
    // marriageable 15-star partner once the double bed is bought
    // (marriage.jpg + answers-stars-marry.jpg); otherwise Yara's warning
    // about courting applies. "Can't marry two people at once" - the
    // ring also waits while another partner is married or engaged,
    // wherever their cast is parked.
    if item == ItemKind::Ring && !game.npcs[i].married {
        let n = &game.npcs[i];
        let name = n.name;
        let ready = n.dating
            && n.marriageable
            && n.friendship >= PTS_PER_STAR * MARRIED_STARS
            && game.player.has_bed;
        let taken = game
            .npcs
            .iter()
            .chain(game.worlds.values().flat_map(|(_, cast, _)| cast.iter()))
            .find(|o| o.id != n.id && (o.married || o.engaged()))
            .map(|o| o.name);
        if ready && taken.is_none() {
            let line = match n.id {
                1 => "Marigold: A MERMAID RING?! You're stuck with me now. Forever.",
                2 => "Cleo: For me? I'll paint us on every wall we ever have. Yes!",
                3 => "Lena: I dreamed this would happen. Yes, yes, YES!",
                _ => "They take the ring, crying happy tears - it's done!",
            };
            game.talk_log.push(format!("day {} - {}", game.day, line));
            game.event_log
                .push(format!("day {} - you married {}!", game.day, name));
            game.npcs[i].married = true;
            // they move onto the farm - which may move them out of this
            // world's cast, so the jealousy sweep below can't index them
            game.adopt_spouse(i);
            check(game);
            return;
        } else {
            let why = if !n.marriageable {
                format!("{} isn't the marrying kind, dear.", name)
            } else if !n.dating {
                format!("{} isn't dating you yet - a flower first, then the stars.", name)
            } else if n.friendship < PTS_PER_STAR * MARRIED_STARS {
                format!(
                    "{} doesn't seem ready - court them to {} stars first.",
                    name, MARRIED_STARS
                )
            } else if !game.player.has_bed {
                "Rin would say you need a bigger bed first.".to_string()
            } else if let Some(other) = taken {
                format!("You're still involved with {} - settle things with them first.", other)
            } else {
                "Yara's ring fades, unused.".to_string()
            };
            game.talk_log
                .push(format!("day {} - Yara's ring fades unused: {}", game.day, why));
        }
    }
    // A flower to a single, marriageable 5+ star villager is the
    // design's ask (dating.jpg: they must be single AND at 5 stars).
    if item == ItemKind::Flower && !game.npcs[i].dating {
        let n = &mut game.npcs[i];
        if n.marriageable && !n.married && n.friendship >= PTS_PER_STAR * DATING_STARS {
            n.dating = true;
            let line = match n.id {
                1 => "Marigold: A flower? ...Okay, yeah. I'd take a sword too, but yes.",
                2 => "Cleo: A flower! It's perfect - I'm painting it tonight. Us, too?",
                3 => "Lena: For me? I've been hoping you'd bring one. Yes - a thousand times.",
                _ => "They take the flower, smiling - it's a date!",
            };
            game.talk_log.push(format!("day {} - {}", game.day, line));
            game.event_log
                .push(format!("day {} - you're dating {}!", game.day, n.name));
        }
    }
    // Jealousy: a dating partner within sight who watches you gift a
    // flower to somebody else confronts you - the design's three-answer
    // scene (dating.jpg). Any other witnessed gift just stings a little.
    let (tx, ty) = (game.npcs[i].x, game.npcs[i].y);
    let day = game.day;
    for j in 0..game.npcs.len() {
        if j == i || !game.npcs[j].dating || game.npcs[j].married {
            continue;
        }
        let d = (game.npcs[j].x - tx).hypot(game.npcs[j].y - ty);
        if d > JEALOUSY_SIGHT {
            continue;
        }
        if item == ItemKind::Flower && game.pending_choice.is_none() {
            game.pending_choice = Some(PendingChoice {
                kind: ChoiceKind::Jealousy,
                beat: 0,
                npc: game.npcs[j].id,
                prompt: format!(
                    "{} saw the flower! \"I saw that. I SAW that. What do you say?\"",
                    game.npcs[j].name
                ),
                options: [
                    "It's just a flower, relax.",
                    "You're right. I'm sorry.",
                    "I can see whoever I want!",
                ],
            });
            game.talk_log.push(format!(
                "day {} - {} storms over - answer with 1, 2 or 3!",
                day, game.npcs[j].name
            ));
        } else {
            game.npcs[j].friendship = game.npcs[j].friendship.saturating_sub(40);
            let name = game.npcs[j].name;
            game.talk_log.push(format!(
                "day {} - {}: I saw that. I SAW that.",
                day, name
            ));
        }
    }
    check(game);
}

/// Stars with npc `id`, wherever that world's cast is parked (the
/// twins are usually on the farm while you stand in the Meadows).
fn friendship_of(game: &Game, id: u8) -> u32 {
    if let Some(n) = game.npcs.iter().find(|n| n.id == id) {
        return n.friendship;
    }
    for (_, cast, _) in game.worlds.values() {
        if let Some(n) = cast.iter().find(|n| n.id == id) {
            return n.friendship;
        }
    }
    0
}

/// The design's family secret (npcs.md): Marigold + Cleo are "the
/// Wizard's secret daughters" - and also Carlee's. Talk to the Wizard
/// with both twins at 3+ stars and he slips, once.
pub fn wizard_secret(game: &mut Game) -> Option<&'static str> {
    if game.flags.contains("wizard_secret") {
        return None;
    }
    if friendship_of(game, 1) >= PTS_PER_STAR * 3
        && friendship_of(game, 2) >= PTS_PER_STAR * 3
    {
        game.flags.insert("wizard_secret".to_string());
        game.event_log.push(format!(
            "day {} - the Wizard said something he shouldn't have...",
            game.day
        ));
        Some(
            "You know my girls? Marigold and Cleo... keep it between us, \
             won't you? Haveir doesn't need to hear it from me.",
        )
    } else {
        None
    }
}

/// Once the secret's out, each twin reacts the first time you talk to
/// them again.
pub fn twin_secret(game: &mut Game, id: u8) -> Option<&'static str> {
    if !game.flags.contains("wizard_secret") {
        return None;
    }
    let key = format!("told_twin:{}", id);
    if game.flags.contains(&key) {
        return None;
    }
    game.flags.insert(key);
    Some(if id == 1 {
        "He told you?! Figures. He's our real dad, you know - but don't \
         tell Haveir. Or do. I keep saying I'll fight destiny."
    } else {
        "You talked to the Wizard? I always wondered why Marigold has \
         his eyes. Please don't upset Mom."
    })
}

/// Unused today: TALK_REACH keeps give/talk distances consistent.
#[allow(dead_code)]
pub const fn talk_reach() -> f32 {
    TALK_REACH
}
