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
use dewdrop_core::session::{Command, Game, StructKind, Weather};

fn arg<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).map(|s| s.as_str())
}

fn dump_frame(args: &[String]) -> ! {
    let n: u64 = arg(args, "--dump-frame").and_then(|v| v.parse().ok()).unwrap_or(0);
    let seed: u64 = arg(args, "--seed").and_then(|v| v.parse().ok()).unwrap_or(1);
    let out = arg(args, "--out").unwrap_or("dump.png").to_string();
    let mut game = Game::new_seeded(seed);
    if let Some(w) = arg(args, "--weather") {
        let w = match w {
            "rain" => Weather::Rain,
            _ => Weather::Sunny,
        };
        game.command(Command::SetWeather(w));
    }
    let mut view = View::new(Art::load_fs("assets/rd", seed));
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
        if win.is_key_pressed(Key::P, minifb::KeyRepeat::No) {
            game.command(Command::TogglePause);
        }
        if win.is_key_pressed(Key::E, minifb::KeyRepeat::No) {
            game.command(Command::Talk);
        }
        if win.is_key_pressed(Key::F, minifb::KeyRepeat::No) {
            game.command(Command::Interact);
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
