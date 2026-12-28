//! The beach + marriage (marriage.jpg + answers-stars-marry.jpg): the
//! village's east gate opens onto the sand, Yara sells the mermaid ring
//! only in the rain, the ring lands only on an engaged 15-star partner
//! with the double bed, and a partner's first daily hello is the
//! design's energy kiss.

use crate::session::*;

fn run(g: &mut Game, frames: u64) {
    for _ in 0..frames {
        g.update();
    }
}

/// Walk the player to the beach through both gates.
fn go_to_beach(g: &mut Game) {
    g.command(Command::MoveTo(24.0, 33.5));
    run(g, 900);
    assert_eq!(g.loc, "village");
    g.command(Command::MoveTo(45.5, 16.0));
    run(g, 900);
    assert_eq!(g.loc, "beach", "never crossed: at {:?}", (g.player.x, g.player.y));
}

#[test]
fn the_east_gate_opens_onto_the_beach() {
    let mut g = Game::new_seeded(1);
    go_to_beach(&mut g);
    assert!(g.player.x < 6.0, "arrived at x={}", g.player.x);
    // and walks back
    g.command(Command::MoveTo(1.5, 16.0));
    run(&mut g, 900);
    assert_eq!(g.loc, "village", "never came back: at {:?}", (g.player.x, g.player.y));
    assert!(g.player.x > 42.0, "arrived back at x={}", g.player.x);
}

#[test]
fn the_sea_is_solid() {
    let mut g = Game::new_seeded(1);
    go_to_beach(&mut g);
    g.command(Command::MoveTo(35.0, 16.0));
    run(&mut g, 900);
    assert_eq!(g.loc, "beach");
    assert!(g.player.x < 30.5, "walked into the sea: x={}", g.player.x);
}

#[test]
fn yara_only_stands_in_the_rain() {
    let mut g = Game::new_seeded(1);
    go_to_beach(&mut g);
    g.command(Command::SetWeather(Weather::Sunny));
    let names: Vec<&str> = g.ui_model().npcs.iter().map(|n| n.name).collect();
    assert!(!names.contains(&"Yara"), "Yara out in the sun: {:?}", names);
    g.command(Command::SetWeather(Weather::Rain));
    let names: Vec<&str> = g.ui_model().npcs.iter().map(|n| n.name).collect();
    assert!(names.contains(&"Yara"), "Yara missing in the rain");
}

#[test]
fn yara_sells_the_mermaid_ring_only_in_the_rain() {
    let mut g = Game::new_seeded(1);
    go_to_beach(&mut g);
    g.player.x = 25.5;
    g.player.y = 21.0;
    let gold0 = g.gold;
    g.command(Command::SetWeather(Weather::Sunny));
    g.command(Command::Buy);
    assert_eq!(g.gold, gold0, "sold in the sun");
    assert!(!g.player.bag.iter().any(|s| s.0 == ItemKind::Ring));
    g.command(Command::SetWeather(Weather::Rain));
    g.command(Command::Buy);
    assert_eq!(g.gold, gold0 - shops::RING_PRICE);
    assert_eq!(g.player.bag.iter().find(|s| s.0 == ItemKind::Ring).map(|s| s.1), Some(1));
}

#[test]
fn the_ring_marries_an_engaged_fifteen_star_partner_with_the_bed() {
    let mut g = Game::new_seeded(1);
    // court Marigold all the way: 15 stars, dating (engaged at 10), the bed bought
    let i = g.npcs.iter().position(|n| n.name == "Marigold").unwrap();
    g.npcs[i].friendship = 1500;
    g.npcs[i].dating = true;
    g.player.has_bed = true;
    g.player.bag.push((ItemKind::Ring, 1));
    g.player.held = g.player.bag.len() - 1;
    g.player.x = g.npcs[i].x + 1.0;
    g.player.y = g.npcs[i].y;
    g.command(Command::Give);
    assert!(g.npcs[i].married, "the proposal didn't land");
    assert!(!g.player.bag.iter().any(|s| s.0 == ItemKind::Ring), "ring kept");
    assert!(g.event_log.iter().any(|l| l.contains("married Marigold")));
}

#[test]
fn the_ring_waits_on_stars_dating_and_the_bed() {
    let mut g = Game::new_seeded(1);
    let i = g.npcs.iter().position(|n| n.name == "Marigold").unwrap();
    g.player.bag.push((ItemKind::Ring, 1));
    g.player.held = g.player.bag.len() - 1;
    g.player.x = g.npcs[i].x + 1.0;
    g.player.y = g.npcs[i].y;
    // engaged at 10 stars but the ring wants 15
    g.npcs[i].friendship = 1000;
    g.npcs[i].dating = true;
    g.command(Command::Give);
    assert!(!g.npcs[i].married, "married at 10 stars");
    assert!(g.npcs[i].engaged(), "10 stars while dating is engaged");
    // 15 stars but still no bed
    g.npcs[i].friendship = 1500;
    g.player.bag.push((ItemKind::Ring, 1));
    g.player.held = g.player.bag.len() - 1;
    g.command(Command::Give);
    assert!(!g.npcs[i].married, "married without the bed");
    // bed at last
    g.player.has_bed = true;
    g.player.bag.push((ItemKind::Ring, 1));
    g.player.held = g.player.bag.len() - 1;
    g.command(Command::Give);
    assert!(g.npcs[i].married);
}

#[test]
fn a_spouse_moves_onto_the_farm() {
    let mut g = Game::new_seeded(1);
    // propose on the farm: Marigold re-anchors to the farmhouse door
    let i = g.npcs.iter().position(|n| n.name == "Marigold").unwrap();
    g.npcs[i].friendship = 1500;
    g.npcs[i].dating = true;
    g.player.has_bed = true;
    g.player.bag.push((ItemKind::Ring, 1));
    g.player.held = g.player.bag.len() - 1;
    g.player.x = g.npcs[i].x + 1.0;
    g.player.y = g.npcs[i].y;
    g.command(Command::Give);
    let i = g.npcs.iter().position(|n| n.name == "Marigold").unwrap();
    assert!(g.npcs[i].married);
    assert!((g.npcs[i].ax - 24.0).abs() < 1.0, "didn't move to the farmhouse");
}

#[test]
fn a_village_spouse_moves_home() {
    let mut g = Game::new_seeded(1);
    g.command(Command::MoveTo(24.0, 33.5));
    run(&mut g, 900);
    assert_eq!(g.loc, "village");
    let i = g.npcs.iter().position(|n| n.name == "Olivia").unwrap();
    g.npcs[i].friendship = 1500;
    g.npcs[i].dating = true;
    g.player.has_bed = true;
    g.player.bag.push((ItemKind::Ring, 1));
    g.player.held = g.player.bag.len() - 1;
    g.player.x = g.npcs[i].x + 1.0;
    g.player.y = g.npcs[i].y;
    // villagers amble - park everyone else out of talk reach so the
    // ring can't land on a bystander who wandered over
    for (j, n) in g.npcs.iter_mut().enumerate() {
        if j != i {
            n.x = 200.0;
            n.y = 200.0;
            n.target = None;
            n.path.clear();
        }
    }
    g.command(Command::Give);
    assert!(!g.npcs.iter().any(|n| n.name == "Olivia"), "spouse stayed in the village");
    let (_, cast, _) = g.worlds.get("farm").unwrap();
    assert!(cast.iter().any(|n| n.name == "Olivia" && n.married));
    // walking home, she's on the doorstep - start on the north street
    // so the amble can't clip a shop door on the way (#55 exits)
    g.player.x = 23.5;
    g.player.y = 20.0;
    g.player.target = None;
    g.player.walk = (0.0, 0.0);
    g.command(Command::MoveTo(23.5, 0.5));
    run(&mut g, 900);
    assert_eq!(g.loc, "farm");
    assert!(g.npcs.iter().any(|n| n.name == "Olivia" && n.married));
}

#[test]
fn the_hens_wander_the_coop_yard() {
    let mut g = Game::new_seeded(1);
    let (x0, y0) = (g.critters[0].x, g.critters[0].y);
    run(&mut g, 3000);
    let moved = (g.critters[0].x - x0).abs() + (g.critters[0].y - y0).abs();
    assert!(moved > 0.3, "the hen never moved");
    // ...but stays near the coop
    assert!((g.critters[0].x - 9.0).abs() < 5.0 && (g.critters[0].y - 19.5).abs() < 6.0,
        "hen wandered off at {:?}", (g.critters[0].x, g.critters[0].y));
}

#[test]
fn a_spouse_kiss_gives_energy_once_a_day() {
    let mut g = Game::new_seeded(1);
    let i = g.npcs.iter().position(|n| n.name == "Lena").unwrap();
    g.npcs[i].married = true;
    g.player.energy = 50;
    g.player.x = g.npcs[i].x + 1.0;
    g.player.y = g.npcs[i].y;
    g.command(Command::Talk);
    assert_eq!(g.player.energy, 60, "no kiss on the first hello");
    g.command(Command::Talk);
    assert_eq!(g.player.energy, 60, "double kissed the same day");
}

#[test]
fn the_east_path_reaches_the_meadows() {
    let mut g = Game::new_seeded(1);
    g.command(Command::MoveTo(45.5, 10.0));
    run(&mut g, 900);
    assert_eq!(g.loc, "meadows", "never crossed: at {:?}", (g.player.x, g.player.y));
    assert!(g.player.x < 6.0, "arrived at x={}", g.player.x);
    let names: Vec<&str> = g.ui_model().npcs.iter().map(|n| n.name).collect();
    assert!(names.contains(&"Wizard"), "no Wizard in the meadows: {:?}", names);
    // and walks back
    g.command(Command::MoveTo(1.5, 16.0));
    run(&mut g, 900);
    assert_eq!(g.loc, "farm");
    assert!(g.player.x > 42.0, "arrived back at x={}", g.player.x);
}

#[test]
fn the_wizard_slips_once_you_know_the_twins() {
    let mut g = Game::new_seeded(1);
    g.command(Command::MoveTo(45.5, 10.0));
    run(&mut g, 900);
    assert_eq!(g.loc, "meadows");
    // know both twins at 3 stars (they're parked on the farm)
    let (_, cast, _) = g.worlds.get_mut("farm").unwrap();
    cast.iter_mut().find(|n| n.id == 1).unwrap().friendship = 300;
    cast.iter_mut().find(|n| n.id == 2).unwrap().friendship = 300;
    // stand by the Wizard and talk
    let w = g.npcs.iter().position(|n| n.id == 15).unwrap();
    g.player.x = g.npcs[w].x + 1.0;
    g.player.y = g.npcs[w].y;
    g.command(Command::Talk);
    assert!(g.flags.contains("wizard_secret"), "no secret spilled");
    assert!(g.talk_log.iter().any(|l| l.contains("my girls")));
    // the twins react when you get home - once each
    g.command(Command::MoveTo(1.5, 16.0));
    run(&mut g, 900);
    assert_eq!(g.loc, "farm");
    let m = g.npcs.iter().position(|n| n.id == 1).unwrap();
    g.player.x = g.npcs[m].x + 1.0;
    g.player.y = g.npcs[m].y;
    g.command(Command::Talk);
    assert!(g.talk_log.iter().any(|l| l.contains("real dad")));
    g.command(Command::Talk);
    let told = g.talk_log.iter().filter(|l| l.contains("real dad")).count();
    assert_eq!(told, 1, "the reveal should fire once");
}
