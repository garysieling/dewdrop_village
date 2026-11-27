//! Draw tests: render a UiModel and assert on what the frame contains,
//! plus recorder smoke tests (gif/apng/frame-sequence output files).

use crate::{run_recording, Art, Format, RecordOpts, View};
use dewdrop_core::session::Game;

const MAP_SEED: u64 = 7;

fn rendered(seed: u64) -> dewdrop_core::engine::Buffer {
    let game = Game::new_seeded(seed);
    let m = game.ui_model();
    let mut view = View::new(Art::load_fs("assets/rd", seed));
    view.look_at(m.player.x, m.player.y);
    view.render(&m, (-1, -1))
}

#[test]
fn renders_a_varied_frame() {
    let buf = rendered(MAP_SEED);
    // a real frame: not a flat fill - count distinct packed colours
    let mut colors = std::collections::HashSet::new();
    for px in buf.pixels.chunks_exact(4) {
        colors.insert((px[0], px[1], px[2]));
    }
    assert!(colors.len() > 8, "frame looks flat: {} colours", colors.len());
}

#[test]
fn frame_contains_grass_and_structures() {
    let buf = rendered(MAP_SEED);
    // grass green shows up somewhere, and so does something not-grass
    let mut grass = 0usize;
    let mut other = 0usize;
    for px in buf.pixels.chunks_exact(4) {
        if px[1] > 130 && px[0] < 130 && px[2] < 110 {
            grass += 1;
        } else {
            other += 1;
        }
    }
    assert!(grass > 1000, "no grass in frame");
    assert!(other > 1000, "nothing but grass in frame");
}

#[test]
fn walk_moves_the_drawn_player() {
    let mut game = Game::new_seeded(MAP_SEED);
    let mut view = View::new(Art::load_fs("assets/rd", MAP_SEED));
    // player centred: frames differ once they walk
    let m0 = game.ui_model();
    view.look_at(m0.player.x, m0.player.y);
    let before = view.render(&m0, (-1, -1));
    game.command(dewdrop_core::session::Command::Walk(1.0, 0.0));
    for _ in 0..60 {
        game.update();
    }
    let m1 = game.ui_model();
    view.look_at(m1.player.x, m1.player.y);
    let after = view.render(&m1, (-1, -1));
    assert_ne!(before.pixels, after.pixels);
}

#[test]
fn recorder_writes_gif_and_apng() {
    let dir = std::env::temp_dir().join(format!("dewdrop-rec-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (format, name, magic) in [
        (Format::Gif, "t.gif", b"GIF8".as_slice()),
        (Format::Apng, "t.png", b"\x89PNG".as_slice()),
    ] {
        let out = dir.join(name).to_string_lossy().to_string();
        run_recording(
            Art::load_fs("assets/rd", MAP_SEED),
            RecordOpts { play_secs: 1, out: out.clone(), format, ..Default::default() },
            MAP_SEED,
        )
        .unwrap();
        let bytes = std::fs::read(&out).unwrap();
        assert!(bytes.len() > magic.len() && &bytes[..magic.len()] == magic, "{} bad magic", name);
    }
    // the APNG must carry an acTL chunk to animate
    let apng = std::fs::read(dir.join("t.png")).unwrap();
    assert!(apng.windows(4).any(|w| w == b"acTL"), "no animation control chunk");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn recorder_writes_frame_sequences() {
    let dir = std::env::temp_dir().join(format!("dewdrop-frames-{}", std::process::id()));
    let out = dir.to_string_lossy().to_string();
    run_recording(
        Art::load_fs("assets/rd", MAP_SEED),
        RecordOpts { play_secs: 1, out: out.clone(), format: Format::Frames, ..Default::default() },
        MAP_SEED,
    )
    .unwrap();
    // 1s at 60fps game / 12fps video = 5 frames + the probe frame
    let n = std::fs::read_dir(&dir).unwrap().count();
    assert!(n >= 5, "only {} frames written", n);
    let _ = std::fs::remove_dir_all(&dir);
}
