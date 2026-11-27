//! Video recorder: plays the farm headless - faster than anyone could
//! watch - and writes what the window would have shown to a video file.
//! Ported from game2's record_video.
//!
//!   cargo run -p dewdrop-client --bin record_video -- --play-time 20 --speedup 4 --out evidence/videos/farm.gif
//!
//! Flags: --play-time SECS   game-seconds to simulate (default 10)
//!        --frames N         or an exact game-frame count (overrides --play-time)
//!        --speed PRESET     realtime | 1x | 2x | 5x | 10x | 60x (default realtime)
//!        --speedup X        or any number: watch time = play-time / X
//!        --fps N            output frames per second (default 12)
//!        --scale F          downscale frames, e.g. 0.5 for half size (default 1)
//!        --format FMT       gif | apng | frames | mp4 | webm (default gif)
//!        --ffmpeg-path P    ffmpeg binary for mp4/webm
//!        --script FILE      timed ops - see client::record docs
//!        --game-speed N     in-game clock (default 1)
//!        --zoom F --cam X,Y --seed N --out PATH
//!
//! Examples:
//!   --play-time 10                       a ten-second clip, as played
//!   --play-time 1800 --speedup 60        half an hour in 30s of footage
//!   --script jobs/walkabout.txt          drive the player from a file

use dewdrop_client::{self as client, Art, Format, RecordOpts};

fn arg<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).map(|s| s.as_str())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut opts = RecordOpts::default();
    opts.play_secs = arg(&args, "--play-time").and_then(|v| v.parse().ok()).unwrap_or(opts.play_secs);
    opts.frames = arg(&args, "--frames").and_then(|v| v.parse().ok());
    if let Some(s) = arg(&args, "--speed") {
        match client::speed_preset(s) {
            Some(v) => opts.speedup = v,
            None => {
                eprintln!("unknown --speed {} (realtime|1x|2x|5x|10x|60x)", s);
                std::process::exit(2);
            }
        }
    }
    opts.speedup = arg(&args, "--speedup").and_then(|v| v.parse().ok()).unwrap_or(opts.speedup);
    opts.fps = arg(&args, "--fps").and_then(|v| v.parse().ok()).unwrap_or(opts.fps);
    opts.scale = arg(&args, "--scale").and_then(|v| v.parse().ok()).unwrap_or(opts.scale);
    opts.zoom = arg(&args, "--zoom").and_then(|v| v.parse().ok()).unwrap_or(opts.zoom);
    opts.cam = arg(&args, "--cam")
        .and_then(|v| v.split_once(','))
        .and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)));
    opts.game_speed = arg(&args, "--game-speed").and_then(|v| v.parse().ok()).unwrap_or(opts.game_speed);
    opts.format = match arg(&args, "--format").unwrap_or("gif") {
        "gif" => Format::Gif,
        "apng" => Format::Apng,
        "frames" => Format::Frames,
        "ffmpeg" | "mp4" | "webm" | "mov" => Format::Ffmpeg,
        other => {
            eprintln!("unknown --format {} (gif|apng|frames|mp4|webm)", other);
            std::process::exit(2);
        }
    };
    let die = |why: &str| -> ! {
        eprintln!("{}", why);
        std::process::exit(2)
    };
    if opts.fps == 0 || opts.fps > 240 {
        die("--fps must be 1-240");
    }
    if opts.speedup <= 0.0 {
        die("--speedup must be positive");
    }
    if !(0.05..=4.0).contains(&opts.scale) {
        die("--scale must be 0.05-4.0");
    }
    if let Some(p) = arg(&args, "--ffmpeg-path") {
        opts.ffmpeg = p.to_string();
    }
    if let Some(s) = arg(&args, "--script") {
        match std::fs::read_to_string(s)
            .map_err(|e| e.to_string())
            .and_then(|t| client::parse_script(&t))
        {
            Ok(ops) => opts.script = ops,
            Err(e) => {
                eprintln!("can't read script {}: {}", s, e);
                std::process::exit(2);
            }
        }
    }
    let seed: u64 = arg(&args, "--seed").and_then(|v| v.parse().ok()).unwrap_or(1);
    opts.out = arg(&args, "--out").map(|s| s.to_string()).unwrap_or_else(|| {
        client::default_out(arg(&args, "--format").unwrap_or("gif"), opts.frames, opts.play_secs)
    });
    if opts.format == Format::Ffmpeg && opts.out.starts_with('-') {
        die("ffmpeg reads a leading '-' in --out as one of its own flags");
    }
    if let Some(dir) = std::path::Path::new(&opts.out).parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).ok();
    }

    let art = Art::load_fs("assets/rd", seed);
    if let Err(e) = client::run_recording(art, opts, seed) {
        eprintln!("recording failed: {}", e);
        std::process::exit(1);
    }
}
