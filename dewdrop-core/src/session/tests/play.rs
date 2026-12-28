//! Player movement and commands.

use crate::session::*;

fn run(g: &mut Game, frames: u64) {
    for _ in 0..frames {
        g.update();
    }
}

#[test]
fn walk_moves_the_player() {
    let mut g = Game::new_seeded(1);
    let (x0, y0) = (g.player.x, g.player.y);
    g.command(Command::Walk(0.0, 1.0));
    run(&mut g, 30);
    assert!(g.player.y > y0, "walking down should move y");
    assert_eq!(g.player.x, x0);
    assert_eq!(g.player.facing, Dir::Down);
    assert!(g.player.moving);
}

#[test]
fn walls_stop_the_walk() {
    let mut g = Game::new_seeded(1);
    // the fence line is solid - walk south until it stops us (the door
    // path leaves through a gate, so use the east walk instead: the
    // meadow path is open; walk into the coop instead)
    g.command(Command::MoveTo(9.0, 13.0)); // inside the coop footprint
    run(&mut g, 600);
    assert!(!g.map.blocked_point(g.player.x, g.player.y),
        "the player should never end inside a wall");
}

#[test]
fn moveto_walks_to_the_tile() {
    let mut g = Game::new_seeded(1);
    g.command(Command::MoveTo(30.0, 14.0));
    run(&mut g, 600);
    let d = ((g.player.x - 30.0).abs(), (g.player.y - 14.0).abs());
    assert!(d.0 < 0.3 && d.1 < 0.3, "expected arrival, got {:?}", d);
}

#[test]
fn clickmap_converts_through_the_camera() {
    let mut g = Game::new_seeded(1);
    // camera at world-pixel (200, 100), zoom 2, click screen px (40, 20):
    // world = (200 + 40/2, 100 + 20/2) = (220, 110) -> tile (13.75, 6.875)
    g.command(Command::ClickMap { mx: 40, my: 20, cam_x: 200.0, cam_y: 100.0, zoom: 2.0 });
    let t = g.player.target.expect("click should set a target");
    assert!((t.0 - 13.75).abs() < 0.01 && (t.1 - 6.875).abs() < 0.01);
}

#[test]
fn pause_freezes_the_world() {
    let mut g = Game::new_seeded(1);
    g.command(Command::Walk(0.0, 1.0));
    g.command(Command::TogglePause);
    let (y, f) = (g.player.y, g.frame);
    run(&mut g, 30);
    assert_eq!(g.player.y, y);
    assert_eq!(g.frame, f);
    g.command(Command::TogglePause);
    run(&mut g, 10);
    assert!(g.frame > f);
}

#[test]
fn days_advance() {
    let mut g = Game::new_seeded(1);
    assert_eq!(g.day, 1);
    run(&mut g, DAY_FRAMES);
    assert_eq!(g.day, 2);
    assert!(g.tick_of_day < DAY_FRAMES);
}

#[test]
fn the_farm_edge_can_t_be_walked_off() {
    let mut g = Game::new_seeded(1);
    // the closed gates stand in the exit gaps - walking south down the
    // village path must stop at the gate, not wander off the world
    g.command(Command::MoveTo(24.0, 35.0));
    run(&mut g, 900);
    assert!(g.player.y < 33.5, "walked through the south gate (y={})", g.player.y);
    // and the meadow gate too
    let mut g = Game::new_seeded(1);
    g.command(Command::MoveTo(47.0, 10.0));
    run(&mut g, 900);
    assert!(g.player.x < 45.5, "walked through the meadow gate (x={})", g.player.x);
}

#[test]
fn shift_runs_faster() {
    let mut g = Game::new_seeded(1);
    g.command(Command::Walk(0.0, 1.0));
    run(&mut g, 60);
    let walked = g.player.y - 10.0;
    let mut g = Game::new_seeded(1);
    g.command(Command::Run(true));
    g.command(Command::Walk(0.0, 1.0));
    run(&mut g, 60);
    let ran = g.player.y - 10.0;
    assert!(ran > walked * 1.5, "run {} vs walk {}", ran, walked);
}

#[test]
fn running_eventually_cartwheels() {
    let mut g = Game::new_seeded(1);
    g.command(Command::Run(true));
    // sprint north into the house wall, off the door column (the door's
    // an exit now) - pushing against the wall still counts as running,
    // so the tumble keeps rolling
    g.player.x = 22.0;
    g.command(Command::Walk(0.0, -1.0));
    let mut saw = false;
    // 30s of sprinting: at ~1/300 odds a miss here is ~0.2% - near-sure
    for _ in 0..(FPS * 30) {
        g.update();
        if g.player.cartwheel > 0 {
            saw = true;
        }
    }
    assert!(saw, "30s of running should cartwheel at least once");
    // and the model exposes it so the view can spin the sprite
    let m = g.ui_model();
    assert!(m.player.cartwheel <= CARTWHEEL_FRAMES);
}

#[test]
fn customize_sets_name_and_look() {
    let mut g = Game::new_seeded(1);
    g.command(Command::Customize {
        name: "willow".into(),
        look: Look { skin: 3, hair: 1, top_color: 5, bottom_color: 2, shoe_style: 4, shoe_color: 4, ..Look::default() },
    });
    let m = g.ui_model();
    assert_eq!(m.player.name, "willow");
    assert_eq!(m.player.look.hat, 0);
    assert_eq!(m.player.look.top_color, 5);
}
