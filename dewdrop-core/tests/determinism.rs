//! The determinism guard: two runs of one seed, same commands, must end
//! in byte-identical state. `DEWDROP_DET_FRAMES=N` runs it longer.

use dewdrop_core::session::{Command, Game};

#[test]
fn same_seed_same_commands_same_state() {
    let frames: u64 = std::env::var("DEWDROP_DET_FRAMES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(600);
    for seed in [1u64, 7, 42] {
        let mut a = Game::new_seeded(seed);
        let mut b = Game::new_seeded(seed);
        for f in 0..frames {
            // the same script on both: walk around, click a target,
            // pause/unpause once
            match f {
                10 => {
                    a.command(Command::Walk(1.0, 0.5));
                    b.command(Command::Walk(1.0, 0.5));
                }
                120 => {
                    a.command(Command::Walk(0.0, 0.0));
                    b.command(Command::Walk(0.0, 0.0));
                }
                200 => {
                    a.command(Command::MoveTo(30.0, 20.0));
                    b.command(Command::MoveTo(30.0, 20.0));
                }
                400 => {
                    a.command(Command::TogglePause);
                    b.command(Command::TogglePause);
                }
                430 => {
                    a.command(Command::TogglePause);
                    b.command(Command::TogglePause);
                }
                _ => {}
            }
            a.update();
            b.update();
        }
        assert_eq!(
            a.state_digest(),
            b.state_digest(),
            "seed {} diverged after {} frames",
            seed,
            frames
        );
    }
}

#[test]
fn different_seeds_differ() {
    let a = Game::new_seeded(1);
    let b = Game::new_seeded(2);
    assert_ne!(a.state_digest(), b.state_digest());
}
