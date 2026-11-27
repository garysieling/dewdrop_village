//! The desktop window and the headless frame dump - the dev front-end.
//!
//!   cargo run -p dewdrop-client --bin dewdrop_ui                    window
//!   cargo run -p dewdrop-client --bin dewdrop_ui -- --dump-frame N  headless
//!
//! Flags: --dump-frame N   run N frames, write the frame to --out, exit
//!        --out PATH       .png or .bmp (default dump.png)
//!        --seed N         world seed (default 1)
//!        --zoom F         camera zoom (default 1)
//!        --cam x,y        camera start in map tiles (default: the player)
//!        --focus K        player|house|coop|well - centre the shot on it
//!        --frames N       interactive run length cap
//! Env:   DEWDROP_DUMP_WALK=dx,dy - hold a walk direction during a dump,
//!        like game2's GAME2_DUMP_WALK

use dewdrop_client::{self as client, Art, View};
use dewdrop_core::engine::Buffer;
use dewdrop_core::session::{Command, Dir, Game, Look, StructKind, Weather, LOOK_OPTIONS};

fn arg<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).map(|s| s.as_str())
}

fn dump_frame(args: &[String]) -> ! {
    let n: u64 = arg(args, "--dump-frame").and_then(|v| v.parse().ok()).unwrap_or(0);
    let seed: u64 = arg(args, "--seed").and_then(|v| v.parse().ok()).unwrap_or(1);
    let out = arg(args, "--out").unwrap_or("dump.png").to_string();
    let mut game = Game::new_seeded(seed);
    // DEWDROP_LOOK=name,skin,hair,hat,shirt,pants,shoes - shot a custom farmer
    if let Ok(v) = std::env::var("DEWDROP_LOOK") {
        let p: Vec<u8> = v.split(',').skip(1).filter_map(|s| s.parse().ok()).collect();
        if p.len() == 6 {
            let name = v.split(',').next().unwrap_or("").to_string();
            let look = Look {
                skin: p[0], hair: p[1], hat: p[2],
                shirt: p[3], pants: p[4], shoes: p[5],
            };
            game.command(Command::Customize { name, look });
        }
    }
    // DEWDROP_SCENE=1 - stage a jealousy scene for a dump-frame shot
    if std::env::var("DEWDROP_SCENE").is_ok() {
        game.pending_choice = Some(dewdrop_core::session::PendingChoice {
            npc: 2,
            prompt: "Cleo saw the flower! \"I saw that. I SAW that. What do you say?\""
                .to_string(),
            options: [
                "It's just a flower, relax.",
                "You're right. I'm sorry.",
                "I can see whoever I want!",
            ],
        });
    }
    if let Some(w) = arg(args, "--weather") {
        let w = match w {
            "rain" => Weather::Rain,
            _ => Weather::Sunny,
        };
        game.command(Command::SetWeather(w));
    }
    let mut view = View::new(Art::load_fs("assets/rd", seed));
    view.art.set_player_look(&game.player.look);
    view.zoom = arg(args, "--zoom").and_then(|v| v.parse().ok()).unwrap_or(2.0);

    // camera: --cam, else --focus, else the player
    if let Some((x, y)) = arg(args, "--cam")
        .and_then(|v| v.split_once(','))
        .and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))
    {
        view.look_at(x, y);
    } else {
        let m = game.ui_model();
        let (tx, ty) = match arg(args, "--focus").unwrap_or("player") {
            "house" => m
                .structures
                .iter()
                .find(|s| s.kind == StructKind::House)
                .map(|s| (s.x as f32 + s.w as f32 / 2.0, s.y as f32 + s.h as f32 / 2.0)),
            "coop" => m
                .structures
                .iter()
                .find(|s| s.kind == StructKind::Coop)
                .map(|s| (s.x as f32 + s.w as f32 / 2.0, s.y as f32 + s.h as f32 / 2.0)),
            "well" => m
                .structures
                .iter()
                .find(|s| s.kind == StructKind::Well)
                .map(|s| (s.x as f32, s.y as f32)),
            _ => Some((m.player.x, m.player.y)),
        }
        .unwrap_or((m.player.x, m.player.y));
        view.look_at(tx, ty);
    }

    // a held walk during the dump, for action shots
    let held = std::env::var("DEWDROP_DUMP_WALK").ok().and_then(|v| {
        v.split_once(',').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))
    });
    if let Some((dx, dy)) = held {
        game.command(Command::Walk(dx, dy));
    }

    for _ in 0..n {
        game.update();
    }
    let buf = view.render(&game.ui_model(), (-1, -1));
    let res = if out.ends_with(".bmp") { buf.save_bmp(&out) } else { client::save_png(&out, &buf) };
    match res {
        Ok(()) => {
            client::sayln!("{}x{} frame at tick {} -> {}", buf.width, buf.height, n, out);
            std::process::exit(0);
        }
        Err(e) => {
            eprintln!("dump failed: {}", e);
            std::process::exit(1);
        }
    }
}

/// The start-of-game screen: type a name, cycle the look rows, watch the
/// paper doll walk. Enter starts with the pick; Escape skips it (the
/// design's default farmer).
#[cfg(not(target_arch = "wasm32"))]
fn pick_farmer(win: &mut minifb::Window, w: usize, h: usize) -> (String, Look) {
    use minifb::Key;
    const KEYS: &[(Key, char)] = &[
        (Key::A, 'a'), (Key::B, 'b'), (Key::C, 'c'), (Key::D, 'd'), (Key::E, 'e'),
        (Key::F, 'f'), (Key::G, 'g'), (Key::H, 'h'), (Key::I, 'i'), (Key::J, 'j'),
        (Key::K, 'k'), (Key::L, 'l'), (Key::M, 'm'), (Key::N, 'n'), (Key::O, 'o'),
        (Key::P, 'p'), (Key::Q, 'q'), (Key::R, 'r'), (Key::S, 's'), (Key::T, 't'),
        (Key::U, 'u'), (Key::V, 'v'), (Key::W, 'w'), (Key::X, 'x'), (Key::Y, 'y'),
        (Key::Z, 'z'), (Key::Space, ' '),
    ];
    let mut name = String::new();
    let mut look = Look { skin: 1, hair: 2, hat: 1, shirt: 0, pants: 0, shoes: 0 };
    let mut sel = 0usize; // 0 = name row, then the six look slots
    let rows = ["NAME", "SKIN", "HAIR", "HAT", "SHIRT", "PANTS", "SHOES"];
    let mut f = 0u64;
    while win.is_open() {
        if win.is_key_pressed(Key::Enter, minifb::KeyRepeat::No)
            || win.is_key_pressed(Key::Escape, minifb::KeyRepeat::No)
        {
            return (name.trim().to_string(), look);
        }
        if win.is_key_pressed(Key::Up, minifb::KeyRepeat::No) {
            sel = (sel + rows.len() - 1) % rows.len();
        }
        if win.is_key_pressed(Key::Down, minifb::KeyRepeat::No) {
            sel = (sel + 1) % rows.len();
        }
        let (l, r) = (
            win.is_key_pressed(Key::Left, minifb::KeyRepeat::No),
            win.is_key_pressed(Key::Right, minifb::KeyRepeat::No),
        );
        if sel > 0 && (l || r) {
            let slot = sel - 1;
            let n = LOOK_OPTIONS[slot];
            let cur = match slot {
                0 => &mut look.skin,
                1 => &mut look.hair,
                2 => &mut look.hat,
                3 => &mut look.shirt,
                4 => &mut look.pants,
                _ => &mut look.shoes,
            };
            *cur = if r { (*cur + 1) % n } else { (*cur + n - 1) % n };
        }
        if sel == 0 {
            for &(k, c) in KEYS {
                if win.is_key_pressed(k, minifb::KeyRepeat::No) && name.len() < 12 {
                    name.push(c);
                }
            }
            if win.is_key_pressed(Key::Backspace, minifb::KeyRepeat::No) {
                name.pop();
            }
        }

        // draw the screen
        let mut b = Buffer::filled(w, h, 26, 40, 30);
        b.rect(0, h as i32 - 90, w as i32, 90, 36, 52, 36);
        client::text::text_sh(&mut b, 24, 18, 4, (252, 240, 180), "WHO ARE YOU?");
        for (i, row) in rows.iter().enumerate() {
            let y = 90 + i as i32 * 26;
            let on = i == sel;
            let rgb = if on { (252, 224, 110) } else { (214, 216, 204) };
            if on {
                client::text::text_sh(&mut b, 26, y, 2, (252, 224, 110), ">");
            }
            client::text::text_sh(&mut b, 44, y, 2, rgb, row);
            let value = if i == 0 {
                let caret = if f / 30 % 2 == 0 { "_" } else { "" };
                if name.is_empty() { format!("{}", caret) } else { format!("{}{}", name, caret) }
            } else {
                let slot = i - 1;
                let cur = match slot {
                    0 => look.skin, 1 => look.hair, 2 => look.hat,
                    3 => look.shirt, 4 => look.pants, _ => look.shoes,
                };
                let t = client::LOOK_TABLES[slot].1;
                format!("< {} >", t[cur as usize % t.len()].0)
            };
            client::text::text_sh(&mut b, 150, y, 2, rgb, &value);
        }
        // the paper doll, walking in place
        let fr = (f / 12 % 4) as u8;
        let doll = client::figure(&look, Dir::Down, fr);
        let scale = 7;
        let px = w as i32 - doll.width as i32 * scale - 80;
        let py = h as i32 - doll.height as i32 * scale - 120;
        for yy in 0..doll.height as i32 * scale {
            for xx in 0..doll.width as i32 * scale {
                let si = ((yy / scale) as usize * doll.width + (xx / scale) as usize) * 4;
                if doll.pixels[si + 3] == 0 {
                    continue;
                }
                let di = ((py + yy) as usize * w + (px + xx) as usize) * 4;
                b.pixels[di..di + 4].copy_from_slice(&doll.pixels[si..si + 4]);
            }
        }
        client::text::text_sh(&mut b, 24, h as i32 - 34, 2, (200, 208, 190),
            "ARROWS CHOOSE - TYPE YOUR NAME - ENTER STARTS");
        let _ = win.update_with_buffer(&client::to_u32(&b), w, h);
        f += 1;
    }
    (String::new(), look)
}

#[cfg(not(target_arch = "wasm32"))]
fn window(args: &[String]) {
    use minifb::{Key, MouseButton, MouseMode, Window, WindowOptions};

    let seed: u64 = arg(args, "--seed").and_then(|v| v.parse().ok()).unwrap_or(1);
    let cap: Option<u64> = arg(args, "--frames").and_then(|v| v.parse().ok());
    let mut game = Game::new_seeded(seed);
    let mut view = View::new(Art::load_fs("assets/rd", seed));
    view.zoom = arg(args, "--zoom").and_then(|v| v.parse().ok()).unwrap_or(2.0);
    {
        let m = game.ui_model();
        view.look_at(m.player.x, m.player.y);
    }

    let mut win = match Window::new(
        "Dewdrop Village",
        view.w,
        view.h,
        WindowOptions { resize: true, ..WindowOptions::default() },
    ) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("can't open the window: {}", e);
            std::process::exit(1);
        }
    };
    win.set_target_fps(60);

    // who are you? - unless --no-pick (scripted/screenshot runs)
    if !args.iter().any(|a| a == "--no-pick") {
        let (name, look) = pick_farmer(&mut win, view.w, view.h);
        game.command(Command::Customize { name, look });
        view.art.set_player_look(&look);
    }

    let mut frame: u64 = 0;
    let mut spoken = 0usize;
    let mut happened = 0usize;
    while win.is_open() && !win.is_key_down(Key::Escape) && cap.map_or(true, |c| frame < c) {
        // WASD / arrows: held-direction walk, like the game2 window
        let mut d = (0.0f32, 0.0f32);
        if win.is_key_down(Key::W) || win.is_key_down(Key::Up) {
            d.1 -= 1.0;
        }
        if win.is_key_down(Key::S) || win.is_key_down(Key::Down) {
            d.1 += 1.0;
        }
        if win.is_key_down(Key::A) || win.is_key_down(Key::Left) {
            d.0 -= 1.0;
        }
        if win.is_key_down(Key::D) || win.is_key_down(Key::Right) {
            d.0 += 1.0;
        }
        game.command(Command::Walk(d.0, d.1));
        // Shift runs (and running sometimes turns into a cartwheel)
        game.command(Command::Run(
            win.is_key_down(Key::LeftShift) || win.is_key_down(Key::RightShift),
        ));
        if win.is_key_pressed(Key::P, minifb::KeyRepeat::No) {
            game.command(Command::TogglePause);
        }
        if win.is_key_pressed(Key::E, minifb::KeyRepeat::No) {
            game.command(Command::Talk);
        }
        if win.is_key_pressed(Key::F, minifb::KeyRepeat::No) {
            game.command(Command::Interact);
        }
        if win.is_key_pressed(Key::G, minifb::KeyRepeat::No) {
            game.command(Command::Give);
        }
        if win.is_key_pressed(Key::B, minifb::KeyRepeat::No) {
            game.command(Command::Buy);
        }
        if win.is_key_pressed(Key::Q, minifb::KeyRepeat::No) {
            game.command(Command::CycleItem);
        }
        // scripted scenes answer with 1/2/3
        if win.is_key_pressed(Key::Key1, minifb::KeyRepeat::No) {
            game.command(Command::Choice(0));
        }
        if win.is_key_pressed(Key::Key2, minifb::KeyRepeat::No) {
            game.command(Command::Choice(1));
        }
        if win.is_key_pressed(Key::Key3, minifb::KeyRepeat::No) {
            game.command(Command::Choice(2));
        }
        // click-to-move, through the camera
        if win.get_mouse_down(MouseButton::Left) {
            if let Some((mx, my)) = win.get_mouse_pos(MouseMode::Clamp) {
                game.command(Command::ClickMap {
                    mx: mx as i32,
                    my: my as i32,
                    cam_x: view.cam_x,
                    cam_y: view.cam_y,
                    zoom: view.zoom,
                });
            }
        }
        game.update();
        let m = game.ui_model();
        // talk transcript prints to the console until a HUD lands
        for line in &m.talk_log[spoken..] {
            client::sayln!("  {}", line);
        }
        spoken = m.talk_log.len();
        for line in &m.event_log[happened..] {
            client::sayln!("* {}", line);
        }
        happened = m.event_log.len();
        let buf = view.render(&m, (-1, -1));
        win.update_with_buffer(&client::to_u32(&buf), buf.width, buf.height)
            .unwrap_or(());
        frame += 1;
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--dump-frame") {
        dump_frame(&args);
    }
    #[cfg(not(target_arch = "wasm32"))]
    window(&args);
    #[cfg(target_arch = "wasm32")]
    {
        eprintln!("dewdrop_ui is a native tool - the page runs the game");
        std::process::exit(2);
    }
}
