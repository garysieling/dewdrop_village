//! Olivia's friendship scenes: star + time + place gated beats from
//! friendship-olivia-part2/3/4.jpg, fired once each through
//! `PendingChoice`/`Command::Choice`.

use crate::session::*;

/// Set the hour (0-23) on day 1.
fn at_hour(g: &mut Game, h: u64) {
    g.tick_of_day = h * (DAY_FRAMES / 24) + 1;
}

/// Stand at a spot - the scene zones only read `loc` + player coords.
fn stand(g: &mut Game, loc: &'static str, x: f32, y: f32) {
    g.loc = loc;
    g.player.x = x;
    g.player.y = y;
}

/// Olivia (id 4) is parked in the village cast; set her friendship pts.
fn olivia_pts(g: &mut Game, pts: u32) {
    for (_, cast, _) in g.worlds.values_mut() {
        if let Some(n) = cast.iter_mut().find(|n| n.id == 4) {
            n.friendship = pts;
        }
    }
}

fn olivia_pts_now(g: &Game) -> u32 {
    g.worlds
        .values()
        .flat_map(|w| w.1.iter())
        .chain(g.npcs.iter())
        .find(|n| n.id == 4)
        .map(|n| n.friendship)
        .unwrap_or(0)
}

fn one_frame(g: &mut Game) {
    g.update();
}

#[test]
fn the_2_star_magazine_scene_fires_at_9am_by_her_door() {
    let mut g = Game::new_seeded(1);
    olivia_pts(&mut g, 200); // 2 stars
    at_hour(&mut g, 9);
    stand(&mut g, "village", 10.5, 27.5);
    one_frame(&mut g);
    let c = g.pending_choice.as_ref().expect("magazine scene should fire");
    assert_eq!(c.kind, ChoiceKind::Story);
    assert!(c.prompt.contains("magazine"));
    g.command(Command::Choice(2)); // share it
    assert_eq!(olivia_pts_now(&g), 220, "sharing is a small plus");
    assert!(g.flags.contains("story:olivia_magazine"));
    // once-only: another frame doesn't refire
    one_frame(&mut g);
    assert!(g.pending_choice.is_none());
}

#[test]
fn siding_with_nora_costs_olivia_a_star() {
    let mut g = Game::new_seeded(1);
    olivia_pts(&mut g, 200);
    at_hour(&mut g, 9);
    stand(&mut g, "village", 10.5, 27.5);
    one_frame(&mut g);
    g.command(Command::Choice(0));
    assert_eq!(olivia_pts_now(&g), 100, "a bad pick costs a star");
}

#[test]
fn scenes_respect_star_and_hour_gates() {
    let mut g = Game::new_seeded(1);
    olivia_pts(&mut g, 100); // only 1 star - too soon
    at_hour(&mut g, 9);
    stand(&mut g, "village", 10.5, 27.5);
    one_frame(&mut g);
    assert!(g.pending_choice.is_none(), "1 star is too soon");

    let mut g = Game::new_seeded(1);
    olivia_pts(&mut g, 200);
    at_hour(&mut g, 10); // window is 9-10
    stand(&mut g, "village", 10.5, 27.5);
    one_frame(&mut g);
    assert!(g.pending_choice.is_none(), "10am is past the scene");

    let mut g = Game::new_seeded(1);
    olivia_pts(&mut g, 200);
    at_hour(&mut g, 9);
    stand(&mut g, "beach", 10.5, 27.5); // wrong place
    one_frame(&mut g);
    assert!(g.pending_choice.is_none(), "wrong world");
}

#[test]
fn the_3_star_jar_scene_needs_their_kitchen_at_5pm() {
    let mut g = Game::new_seeded(1);
    olivia_pts(&mut g, 300);
    at_hour(&mut g, 17);
    stand(&mut g, "home:0", 8.5, 8.5);
    one_frame(&mut g);
    let c = g.pending_choice.as_ref().expect("jar scene should fire");
    assert!(c.prompt.contains("jar"));
    g.command(Command::Choice(1)); // refuse
    assert_eq!(olivia_pts_now(&g), 200, "refusing costs a star");
    assert!(g.flags.contains("story:olivia_jar"));
}

#[test]
fn the_necklace_search_chains_into_the_return_scene() {
    let mut g = Game::new_seeded(1);
    olivia_pts(&mut g, 300);
    at_hour(&mut g, 10);
    stand(&mut g, "beach", 20.0, 20.0);
    one_frame(&mut g);
    let c = g.pending_choice.as_ref().expect("necklace scene should fire");
    assert!(c.prompt.contains("necklace"));
    g.command(Command::Choice(0)); // search together
    assert!(g.flags.contains("olivia:necklace_found"));

    // back in the village the return scene is waiting
    at_hour(&mut g, 12);
    stand(&mut g, "village", 15.0, 20.0);
    one_frame(&mut g);
    let c = g.pending_choice.as_ref().expect("return scene should fire");
    assert!(c.prompt.contains("necklace"));
    g.command(Command::Choice(0)); // give it back
    assert_eq!(olivia_pts_now(&g), 480, "found + returned = big plus");
    assert!(g.flags.contains("olivia:necklace_found"));
}

#[test]
fn buying_a_replacement_is_the_rude_pick() {
    let mut g = Game::new_seeded(1);
    olivia_pts(&mut g, 300);
    at_hour(&mut g, 10);
    stand(&mut g, "beach", 20.0, 20.0);
    one_frame(&mut g);
    g.command(Command::Choice(1)); // buy a new one
    assert_eq!(olivia_pts_now(&g), 220);
    assert!(!g.flags.contains("olivia:necklace_found"), "no return beat");
}

#[test]
fn the_4_star_woods_selfie_is_a_meadows_3pm_scene() {
    let mut g = Game::new_seeded(1);
    olivia_pts(&mut g, 400);
    at_hour(&mut g, 15);
    stand(&mut g, "meadows", 20.0, 20.0);
    one_frame(&mut g);
    let c = g.pending_choice.as_ref().expect("woods scene should fire");
    assert!(c.prompt.contains("camera"));
    g.command(Command::Choice(0)); // proper portraits
    assert_eq!(olivia_pts_now(&g), 480);
}

#[test]
fn the_5_star_invite_chains_into_the_cake_scene() {
    let mut g = Game::new_seeded(1);
    olivia_pts(&mut g, 500);
    at_hour(&mut g, 9);
    stand(&mut g, "farm", 10.0, 10.0);
    one_frame(&mut g);
    let c = g.pending_choice.as_ref().expect("invite should fire");
    assert!(c.prompt.contains("Sweet Treat"));
    g.command(Command::Choice(0)); // accept
    assert!(g.flags.contains("olivia:cake_pending"));

    // 4pm back home - the cake scene plays out
    at_hour(&mut g, 16);
    stand(&mut g, "farm", 10.0, 10.0);
    one_frame(&mut g);
    let c = g.pending_choice.as_ref().expect("cake scene should fire");
    assert!(c.prompt.contains("coconut cake"));
    g.command(Command::Choice(1)); // "It's pretty fun!"
    assert_eq!(olivia_pts_now(&g), 580);
    assert!(g.player.bag.iter().any(|&(k, n)| k == ItemKind::Food && n >= 1),
        "Olivia shares her cake");
}

#[test]
fn a_missed_cake_invite_expires_at_midnight() {
    let mut g = Game::new_seeded(1);
    olivia_pts(&mut g, 500);
    at_hour(&mut g, 9);
    stand(&mut g, "farm", 10.0, 10.0);
    one_frame(&mut g);
    g.command(Command::Choice(0)); // accept
    assert!(g.flags.contains("olivia:cake_pending"));

    // sleep through midnight without catching the 4pm window
    g.tick_of_day = DAY_FRAMES - 2;
    one_frame(&mut g);
    one_frame(&mut g);
    assert!(g.day >= 2);
    assert!(!g.flags.contains("olivia:cake_pending"), "invite expired");

    // next afternoon: no cake scene
    at_hour(&mut g, 16);
    stand(&mut g, "farm", 10.0, 10.0);
    one_frame(&mut g);
    assert!(g.pending_choice.is_none());
}

#[test]
fn declining_the_invite_skips_the_cake() {
    let mut g = Game::new_seeded(1);
    olivia_pts(&mut g, 500);
    at_hour(&mut g, 9);
    stand(&mut g, "farm", 10.0, 10.0);
    one_frame(&mut g);
    g.command(Command::Choice(1)); // rain check
    assert!(!g.flags.contains("olivia:cake_pending"));
    at_hour(&mut g, 16);
    stand(&mut g, "farm", 10.0, 10.0);
    one_frame(&mut g);
    assert!(g.pending_choice.is_none(), "no cake without the invite");
}
