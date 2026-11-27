//! Heart events: Haveir's letter, room invites, dating-by-flower, the
//! jealousy beat - plus the energy meter's drains and refill.

use crate::session::*;

fn run(g: &mut Game, frames: u64) {
    for _ in 0..frames {
        g.update();
    }
}

fn beside(g: &mut Game, i: usize) {
    g.player.x = g.npcs[i].x + 1.0;
    g.player.y = g.npcs[i].y;
}

fn hold(g: &mut Game, item: ItemKind, count: u8) {
    g.player.bag = vec![(item, count)];
    g.player.held = 0;
}

#[test]
fn energy_drains_on_work_and_refills_at_sleep() {
    let mut g = Game::new_seeded(1);
    assert_eq!(g.player.energy, MAX_ENERGY);
    // face a soil tile and plant - work costs WORK_COST
    g.player.x = 32.0;
    g.player.y = 11.5;
    g.player.facing = Dir::Down;
    g.command(Command::Interact);
    assert_eq!(g.player.energy, MAX_ENERGY - farm::WORK_COST);
    // exhaust the farmer: work must refuse (the first crop stays)
    g.player.energy = 0;
    g.player.x = 33.0;
    g.command(Command::Interact);
    assert_eq!(g.map.crops.len(), 1, "planted while exhausted");
    assert!(g.event_log.iter().any(|l| l.contains("too tired")));
    // running also stops at empty
    g.player.energy = 0;
    g.command(Command::Run(true));
    g.command(Command::Walk(0.0, 1.0));
    run(&mut g, 5);
    assert!(!g.player.running, "exhausted farmers can't sprint");
    // sleep refills
    run(&mut g, DAY_FRAMES);
    assert_eq!(g.player.energy, MAX_ENERGY);
}

#[test]
fn haveir_letters_the_first_star() {
    let mut g = Game::new_seeded(1);
    hold(&mut g, ItemKind::Weapon, 1);
    beside(&mut g, 1); // Marigold loves swords -> +80
    g.command(Command::Give);
    assert!(g.npcs[1].friendship >= npcs::PTS_PER_STAR || g.npcs[1].friendship == 80);
    // one more push over a star: talk twice across days or a second gift
    hold(&mut g, ItemKind::Food, 1);
    g.command(Command::Give); // liked +45 -> 125, over one star
    assert!(g.event_log.iter().any(|l| l.contains("HAVEIR'S STORE")),
        "no letter in {:?}", g.event_log);
    // fires once only
    g.flags.clear();
    assert_eq!(g.event_log.iter().filter(|l| l.contains("HAVEIR")).count(), 1);
}

#[test]
fn three_stars_invites_you_to_their_room() {
    let mut g = Game::new_seeded(1);
    g.npcs[2].friendship = npcs::PTS_PER_STAR * 3;
    beside(&mut g, 2);
    g.command(Command::Talk); // any friendship event triggers check
    assert!(g.npcs[2].room_ok);
    assert!(g.talk_log.iter().any(|l| l.contains("come by my room")));
}

#[test]
fn a_flower_at_five_stars_is_a_date() {
    let mut g = Game::new_seeded(1);
    g.npcs[3].friendship = npcs::PTS_PER_STAR * 5;
    hold(&mut g, ItemKind::Flower, 1);
    beside(&mut g, 3); // Lena
    g.command(Command::Give);
    assert!(g.npcs[3].dating);
    assert!(g.event_log.iter().any(|l| l.contains("dating Lena")));
    // Mary can't be dated - the sheet says so
    let mut g = Game::new_seeded(1);
    g.npcs[0].friendship = npcs::PTS_PER_STAR * 5;
    hold(&mut g, ItemKind::Flower, 1);
    beside(&mut g, 0);
    g.command(Command::Give);
    assert!(!g.npcs[0].dating, "u can't marry Mary");
}

#[test]
fn dating_partners_get_jealous() {
    let mut g = Game::new_seeded(1);
    // date both twins, then give Marigold a flower while Cleo watches
    g.npcs[1].dating = true;
    g.npcs[2].dating = true;
    g.npcs[2].friendship = 500;
    g.npcs[2].x = g.npcs[1].x + 2.0; // Cleo within sight
    g.npcs[2].y = g.npcs[1].y;
    hold(&mut g, ItemKind::Flower, 1);
    beside(&mut g, 1);
    g.command(Command::Give);
    // a witnessed flower opens the three-answer scene (dating.jpg) -
    // no instant hit; the fallout rides on your answer
    assert_eq!(g.npcs[2].friendship, 500);
    let c = g.pending_choice.as_ref().expect("no jealousy scene opened");
    assert_eq!(c.npc, g.npcs[2].id);
    assert_eq!(c.options.len(), 3);
    // apologizing lands softly and keeps the relationship
    g.command(Command::Choice(1));
    assert_eq!(g.npcs[2].friendship, 520, "sorry is +20");
    assert!(g.npcs[2].dating, "still dating after an apology");
    assert!(g.pending_choice.is_none());
}

#[test]
fn defying_a_jealous_partner_ends_it() {
    let mut g = Game::new_seeded(1);
    g.npcs[1].dating = true;
    g.npcs[2].dating = true;
    g.npcs[2].friendship = 500;
    g.npcs[2].x = g.npcs[1].x + 2.0;
    g.npcs[2].y = g.npcs[1].y;
    hold(&mut g, ItemKind::Flower, 1);
    beside(&mut g, 1);
    g.command(Command::Give);
    g.command(Command::Choice(2)); // "I can see whoever I want!"
    assert_eq!(g.npcs[2].friendship, 420, "defiance is -80");
    assert!(!g.npcs[2].dating, "they dump you");
    assert!(g.event_log.iter().any(|l| l.contains("broke up")));
}

#[test]
fn other_witnessed_gifts_just_sting() {
    let mut g = Game::new_seeded(1);
    g.npcs[1].dating = true;
    g.npcs[2].dating = true;
    g.npcs[2].friendship = 500;
    g.npcs[2].x = g.npcs[1].x + 2.0;
    g.npcs[2].y = g.npcs[1].y;
    hold(&mut g, ItemKind::Soda, 1);
    beside(&mut g, 1);
    g.command(Command::Give);
    // a soda isn't the dating ask - it's the old flat sting, no scene
    assert_eq!(g.npcs[2].friendship, 460);
    assert!(g.pending_choice.is_none());
}
