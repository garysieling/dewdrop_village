//! The first-day quest and Bia's barn offer (answers-player-start.jpg):
//! "First-day quest involves every villager except the wizard [?]. If
//! the player does not do it, a letter arrives in the mailbox from Bia
//! offering to build a small storage barn for 500 gold + 200 wood +
//! 100 rocks. This is the first thing the player can build."
//!
//! Interpretation (the page is terse): the quest is "meet your
//! neighbours" - talk to every cast member the day you can reach them.
//! Yara (id 14) only stands on the beach while it rains, so she can't
//! be a day-one chore; the Wizard (15) is the page's own exclusion.
//! Doing the quest earns Bia's offer on the spot; ignoring it brings
//! the same offer by mailbox letter the next morning. Either way the
//! marked barn plot on the farm builds once you can pay.

use super::map::{Map, StructKind, Structure};
use super::npcs::ItemKind;
use super::Game;

/// Bia's price for the storage barn.
pub const BARN_GOLD: u32 = 500;
pub const BARN_WOOD: u16 = 200;
pub const BARN_ROCK: u16 = 100;
/// The marked build site on the farm - open grass until Bia raises it.
pub const BARN_PLOT: (i32, i32, i32, i32) = (36, 20, 4, 3);
/// Where the mailbox stands, by the farmhouse's west wall.
pub const MAILBOX_POS: (i32, i32) = (17, 10);

/// The villager ids the quest counts: the whole cast minus the Wizard
/// (the page's exclusion) and Yara (rain-only - unreachable on a
/// clear day one).
fn is_quest_villager(id: u8) -> bool {
    (0..=13).contains(&id)
}

/// A successful `Talk`: count it toward the first-day quest. Completing
/// it earns Bia's barn offer immediately - the letter path is only
/// for players who ignored the quest.
pub fn note_talk(game: &mut Game, id: u8) {
    if game.quest_done || !is_quest_villager(id) {
        return;
    }
    game.quest_talked.insert(id);
    let all_met = (0u8..=13).all(|i| game.quest_talked.contains(&i));
    if all_met {
        game.quest_done = true;
        game.barn_letter = false; // she calls instead of writing
        // the offer itself is a story beat (story.rs "bia_offer") -
        // the flag just says it's due
        game.flags.insert("bia:offer_due".to_string());
        game.flags.remove("bia:letter_due");
        game.event_log.push(format!(
            "day {} - quest complete: you met all the neighbours!",
            game.day
        ));
    }
}

/// Midnight quest work: day 2 with the quest untouched means the
/// mailbox gets Bia's letter - the "bia_letter" story beat (story.rs)
/// turns the flag into the actual letter + log line.
pub fn day_roll(game: &mut Game) {
    if game.day == 2
        && !game.quest_done
        && !game.barn_letter
        && !game.barn_offer
        && !game.flags.contains("bia:letter_due")
        && !game.flags.contains("bia:offer_due")
    {
        game.flags.insert("bia:letter_due".to_string());
    }
}

/// `Interact` on the mailbox: read whatever Bia sent. Her letter is
/// the barn offer - accepting it just marks the plot buildable.
pub fn mailbox(game: &mut Game) -> bool {
    if game.barn_letter {
        game.barn_letter = false;
        // reading the letter makes Bia's offer due - the "bia_offer"
        // story beat lands it on the next frame
        game.flags.insert("bia:offer_due".to_string());
        game.talk_log.push(format!(
            "day {} - a letter from Bia: \"You were too busy to meet \
             everyone - no hard feelings! I can build you a small \
             storage barn for {}g + {} wood + {} rocks. The marked \
             plot by the field is yours when you can pay.\"",
            game.day, BARN_GOLD, BARN_WOOD, BARN_ROCK
        ));
    } else if game.barn_built {
        game.talk_log
            .push(format!("day {} - the mailbox is empty.", game.day));
    } else {
        game.talk_log.push(format!(
            "day {} - no mail today.",
            game.day
        ));
    }
    true
}

/// Is this tile inside the marked barn plot?
fn in_plot(t: (i32, i32)) -> bool {
    let (x, y, w, h) = BARN_PLOT;
    t.0 >= x && t.0 < x + w && t.1 >= y && t.1 < y + h
}

/// `Interact` on the barn plot: build it if the offer is live and the
/// price is paid. Returns true when the tile was the plot.
pub fn barn_site(game: &mut Game, t: (i32, i32)) -> bool {
    if !in_plot(t) {
        return false;
    }
    if !game.barn_offer || game.barn_built {
        return false; // just grass until Bia's offer lands
    }
    if game.gold < BARN_GOLD {
        game.event_log.push(format!(
            "day {} - Bia: the barn runs {}g - you're short.",
            game.day, BARN_GOLD
        ));
        return true;
    }
    let wood = count_of(&game.player.bag, ItemKind::Wood);
    let rock = count_of(&game.player.bag, ItemKind::Rock);
    if wood < BARN_WOOD || rock < BARN_ROCK {
        game.event_log.push(format!(
            "day {} - Bia: and {} wood + {} rocks - chop and mine first.",
            game.day, BARN_WOOD, BARN_ROCK
        ));
        return true;
    }
    game.gold -= BARN_GOLD;
    take_from_bag(&mut game.player.bag, ItemKind::Wood, BARN_WOOD);
    take_from_bag(&mut game.player.bag, ItemKind::Rock, BARN_ROCK);
    fix_held(game);
    let (x, y, w, h) = BARN_PLOT;
    game.map.structures.push(Structure {
        kind: StructKind::Barn,
        x,
        y,
        w,
        h,
    });
    game.barn_built = true;
    game.barn_offer = false;
    game.event_log.push(format!(
        "day {} - Bia built your storage barn! (-{}g, -{} wood, -{} rocks)",
        game.day, BARN_GOLD, BARN_WOOD, BARN_ROCK
    ));
    true
}

/// `Interact` on the finished barn: deposit the held stack, or -
/// empty-handed - take the whole store back out.
pub fn barn_store(game: &mut Game) -> bool {
    let held = game.player.bag.get(game.player.held).copied();
    match held {
        Some((item, count)) => {
            take_held(game);
            super::shops::merge_stack(&mut game.barn_storage, item, count);
            game.event_log.push(format!(
                "day {} - stored {} x{} in the barn",
                game.day, item.name(), count
            ));
        }
        None => {
            if game.barn_storage.is_empty() {
                game.event_log
                    .push(format!("day {} - the barn store is empty", game.day));
            } else {
                let stash = std::mem::take(&mut game.barn_storage);
                for (item, count) in stash {
                    super::shops::merge_stack(&mut game.player.bag, item, count);
                }
                game.event_log.push(format!(
                    "day {} - took everything out of the barn",
                    game.day
                ));
            }
        }
    }
    true
}

fn count_of(bag: &[(ItemKind, u16)], item: ItemKind) -> u16 {
    bag.iter().find(|s| s.0 == item).map(|s| s.1).unwrap_or(0)
}

/// Remove `count` of `item` across bag stacks (resources can stack
/// split across slots after partial spends).
fn take_from_bag(bag: &mut Vec<(ItemKind, u16)>, item: ItemKind, mut count: u16) {
    let mut i = 0;
    while count > 0 && i < bag.len() {
        if bag[i].0 == item {
            let take = bag[i].1.min(count);
            bag[i].1 -= take;
            count -= take;
            if bag[i].1 == 0 {
                bag.remove(i);
                continue;
            }
        }
        i += 1;
    }
}

/// Remove the held stack entirely and fix `held`.
fn take_held(game: &mut Game) {
    let held = game.player.held;
    if held < game.player.bag.len() {
        game.player.bag.remove(held);
    }
    if game.player.held >= game.player.bag.len() {
        game.player.held = game.player.bag.len().saturating_sub(1);
    }
}

fn fix_held(game: &mut Game) {
    if game.player.held >= game.player.bag.len() {
        game.player.held = game.player.bag.len().saturating_sub(1);
    }
}

/// Placing the mailbox on the farm map at setup.
pub fn place_mailbox(map: &mut Map) {
    map.add(StructKind::Mailbox, MAILBOX_POS.0, MAILBOX_POS.1, 1, 1);
}
