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

use super::npcs::{ItemKind, PTS_PER_STAR, TALK_REACH};
use super::Game;

/// How close a jealous partner must be to witness the gift, tiles.
pub const JEALOUSY_SIGHT: f32 = 6.0;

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
}

/// Runs when a gift lands on npc `i`: the dating ask and the jealousy
/// beat. Called from `npcs::give` after the points are scored.
pub fn after_gift(game: &mut Game, i: usize, item: ItemKind) {
    // A flower to a marriageable 5+ star villager is the design's ask.
    if item == ItemKind::Flower && !game.npcs[i].dating {
        let n = &mut game.npcs[i];
        if n.marriageable && n.friendship >= PTS_PER_STAR * 5 {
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
    // Jealousy: another dating partner within sight takes a hit (the
    // design's three-answer scene needs a choice UI - filed for later).
    let (tx, ty) = (game.npcs[i].x, game.npcs[i].y);
    let day = game.day;
    for j in 0..game.npcs.len() {
        if j == i || !game.npcs[j].dating {
            continue;
        }
        let d = (game.npcs[j].x - tx).hypot(game.npcs[j].y - ty);
        if d <= JEALOUSY_SIGHT {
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

/// Unused today: TALK_REACH keeps give/talk distances consistent.
#[allow(dead_code)]
pub const fn talk_reach() -> f32 {
    TALK_REACH
}
