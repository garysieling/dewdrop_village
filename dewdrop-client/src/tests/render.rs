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
fn dialog_box_and_hud_draw() {
    let mut game = Game::new_seeded(MAP_SEED);
    let mut view = View::new(Art::load_fs("assets/rd", MAP_SEED));
    let m0 = game.ui_model();
    view.look_at(m0.player.x, m0.player.y);
    let quiet = view.render(&m0, (-1, -1));
    // stand beside a villager and talk - the box should appear
    game.player.x = game.npcs[0].x + 1.0;
    game.player.y = game.npcs[0].y;
    game.command(dewdrop_core::session::Command::Talk);
    let m1 = game.ui_model();
    assert!(!m1.talk_log.is_empty(), "talk should have landed");
    let chatted = view.render(&m1, (-1, -1));
    // the bottom strip (the box) differs once a line shows
    let band0 = &quiet.pixels[(quiet.height - 40) * quiet.width * 4..];
    let band1 = &chatted.pixels[(chatted.height - 40) * chatted.width * 4..];
    assert_ne!(band0, band1, "no dialogue box in the bottom band");
    // the HUD day line drew ink in the top-left corner either way
    let top0 = &quiet.pixels[..8 * quiet.width * 4];
    assert!(top0.chunks_exact(4).any(|p| p[0] > 200 && p[1] > 200),
        "HUD day text missing");
}

#[test]
fn heart_tags_mark_dating_engaged_and_married() {
    // stage Lena (farm cast) at each rung of the ladder and count the
    // heart-tag colours in the frame: pink dating, gold engaged, both
    // when married (answers-stars-marry.jpg)
    let hearts = |level: u32| {
        let mut game = Game::new_seeded(MAP_SEED);
        let i = game.npcs.iter().position(|n| n.name == "Lena").unwrap();
        game.npcs[i].dating = true;
        game.npcs[i].friendship = match level {
            1 => 600,
            2 => 1200,
            _ => 1500,
        };
        game.npcs[i].married = level >= 3;
        let m = game.ui_model();
        let n = m.npcs.iter().find(|n| n.name == "Lena").unwrap();
        assert_eq!(n.engaged, level == 2, "UiModel engaged flag wrong");
        let mut view = View::new(Art::load_fs("assets/rd", MAP_SEED));
        view.look_at(n.x, n.y);
        let buf = view.render(&m, (-1, -1));
        let count = |rgb: (u8, u8, u8)| {
            buf.pixels
                .chunks_exact(4)
                .filter(|p| (p[0], p[1], p[2]) == rgb)
                .count()
        };
        (count((240, 80, 110)), count((240, 160, 60)))
    };
    let (p1, g1) = hearts(1);
    let (p2, g2) = hearts(2);
    let (p3, g3) = hearts(3);
    assert!(p1 >= 6 && g1 == 0, "dating should be a pink heart only: {p1}/{g1}");
    assert!(p2 == 0 && g2 >= 6, "engaged should be a gold heart only: {p2}/{g2}");
    assert!(p3 >= 6 && g3 >= 6, "married should show both hearts: {p3}/{g3}");
}

/// Real art dir: unit tests run with the crate dir as cwd, so the
/// repo-root-relative "assets/rd" the binaries use finds nothing here.
fn rd_dir() -> String {
    format!("{}/../assets/rd", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn new_cast_strips_load() {
    // #48 phase A: jerry/ria/raina had placeholder figures until their
    // walk strips landed - npc_frame must find the generated art
    let art = Art::load_fs(&rd_dir(), MAP_SEED);
    for name in ["jerry", "ria", "raina"] {
        let frames = art
            .npc_strips
            .get(name)
            .unwrap_or_else(|| panic!("missing {}-walk.png", name));
        assert!(frames.len() >= 16, "{} strip has {} cells", name, frames.len());
    }
}

#[test]
fn paper_doll_uses_generated_strips() {
    // #48 phase B: the picker doll composites generated walk-strip
    // cells retinted to the look, not the procedural 16x24 rects
    let art = Art::load_fs(&rd_dir(), MAP_SEED);
    assert!(!art.pd.is_empty(), "no paper-doll strips loaded");
    let look = dewdrop_core::session::Look {
        gender: 1, top: 2, top_pattern: 1, ..Default::default()
    };
    let b = art.figure(&look, dewdrop_core::session::Dir::Down, 0);
    assert_eq!(b.width, crate::art::WALK_CELL_W, "generated cell size");
    assert!(b.pixels.chunks_exact(4).any(|p| p[3] > 0), "empty doll");
}

#[test]
fn the_picker_look_builds_a_walk_strip() {
    let mut art = Art::load_fs("assets/rd", MAP_SEED);
    art.set_player_look(&dewdrop_core::session::Look {
        skin: 2, hair: 3, hat: 1, top: 0, top_color: 4,
        bottom: 0, bottom_color: 2, shoe_style: 1, shoe_color: 1,
        ..dewdrop_core::session::Look::default()
    });
    assert_eq!(art.player.len(), 16, "paper doll builds a full strip");
    let f = art.player_frame(dewdrop_core::session::Dir::Down, true, 6);
    assert!(f.pixels.chunks_exact(4).any(|p| p[3] > 0), "empty frame");
    // and the look actually colours it: shirt purple-ish somewhere
    assert!(f.pixels.chunks_exact(4).any(|p| p[0] > 120 && p[2] > 120),
        "look colours missing");
}

#[test]
fn the_pasture_mammals_and_hens_have_sprites() {
    let art = Art::load_fs("assets/rd", MAP_SEED);
    for (name, spr) in [
        ("goat", &art.goat[0]), ("cow", &art.cow[0]), ("sheep", &art.sheep[0]),
        ("hen-white", &art.critter[0]), ("hen-brown", &art.critter[2]),
        ("chick", &art.chick[0]),
    ] {
        assert!(
            spr.pixels.chunks_exact(4).any(|p| p[3] > 0),
            "{name} sprite is empty"
        );
    }
    // the two hen colourways actually differ
    assert_ne!(art.critter[0].pixels, art.critter[2].pixels);
}

#[test]
fn the_new_look_rows_change_the_figure() {
    use dewdrop_core::session::{Dir, Look};
    let mut art = Art::load_fs("assets/rd", MAP_SEED);
    let base = Look::default();
    let mut pixels = |look: &Look| {
        art.set_player_look(look);
        art.figure(look, Dir::Down, 0).pixels.clone()
    };
    let base_px = pixels(&base);
    // hair length: long falls reach lower than short
    let long = Look { hair_len: 2, ..base };
    assert_ne!(pixels(&long), base_px, "hair length drew nothing new");
    // curl texture marks the crown
    let curly = Look { hair_tex: 3, ..base };
    assert_ne!(pixels(&curly), base_px, "curl texture drew nothing new");
    // rainbow hair repaints every strand pixel - no plain hair colour left
    let rainbow = Look { hair: 6, ..base };
    let rp = pixels(&rainbow);
    assert!(rp.chunks_exact(4).any(|p| p[0] > 200 && p[1] < 120 && p[3] > 0),
        "rainbow strands missing");
    // skirt top + socks + crocs all differ from the base dress look
    for look in [
        Look { top: 4, ..base },
        Look { bottom: 1, socks: 2, ..base },
        Look { shoe_style: 4, shoe_color: 1, ..base },
    ] {
        assert_ne!(pixels(&look), base_px, "look variant drew nothing new");
    }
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

#[test]
fn the_new_pets_draw_their_marks() {
    use crate::art::pet_sprite;
    use dewdrop_core::session::Dir;
    // unicorn: white coat, a gold horn pixel, rainbow mane colours
    let uni = pet_sprite(4, 4, Dir::Down);
    let px: Vec<[u8; 4]> = uni.pixels.chunks_exact(4).map(|p| [p[0], p[1], p[2], p[3]]).collect();
    assert!(px.iter().any(|p| p[0] > 220 && p[1] > 170 && p[2] < 110), "no gold horn");
    let rainbow = [(235, 80, 80), (240, 220, 80), (90, 190, 90), (90, 150, 230), (170, 100, 210)];
    for &(r, g, b) in &rainbow {
        assert!(px.iter().any(|p| (p[0] as i32 - r as i32).abs() < 30
            && (p[1] as i32 - g as i32).abs() < 30
            && (p[2] as i32 - b as i32).abs() < 30), "missing rainbow colour {r},{g},{b}");
    }
    // bay horse: the red saddle blanket is unmistakable
    let horse = pet_sprite(4, 0, Dir::Down);
    let px: Vec<[u8; 4]> = horse.pixels.chunks_exact(4).map(|p| [p[0], p[1], p[2], p[3]]).collect();
    assert!(px.iter().any(|p| (p[0] as i32 - 200).abs() < 30
        && (p[1] as i32 - 55).abs() < 40
        && (p[2] as i32 - 55).abs() < 40), "no saddle blanket");
    // pit bull: wider body than a lab
    let lab = pet_sprite(2, 0, Dir::Down);
    let pit = pet_sprite(2, 4, Dir::Down);
    assert_eq!(lab.width, pit.width);
    let body_row = |b: &dewdrop_core::engine::Buffer, y: usize| -> usize {
        (0..b.width).filter(|&x| b.pixels[(y * b.width + x) * 4 + 3] > 0).count()
    };
    assert!(body_row(&pit, 8) > body_row(&lab, 8), "pit bull isn't stockier");
}

#[test]
fn the_font_picker_changes_the_ink() {
    use crate::text::text_st;
    use dewdrop_core::engine::Buffer as TB;
    let draw = |style: u8| {
        let mut b = TB::new(60, 12);
        text_st(&mut b, 2, 2, 2, (250, 246, 230), "HI!", style);
        b
    };
    let print = draw(0);
    let bubble = draw(1);
    let marker = draw(2);
    // every style inks something
    for b in [&print, &bubble, &marker] {
        assert!(b.pixels.chunks_exact(4).any(|p| p[3] > 0));
    }
    // BUBBLE wobbles: its ink doesn't sit exactly on PRINT's grid
    assert_ne!(print.pixels, bubble.pixels, "bubble should wobble");
    // MARKER is thicker: more ink than PRINT
    let ink = |b: &TB| b.pixels.chunks_exact(4).filter(|p| p[3] > 0).count();
    assert!(ink(&marker) > ink(&print), "marker should be bolder");
}
