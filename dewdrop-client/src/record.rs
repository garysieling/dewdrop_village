//! Headless video recording - ported from game2's `client/record.rs`.
//! Runs the sim as fast as the CPU allows and encodes the rendered frames
//! into a video file - the same `View::render` the window uses, so a clip
//! is exactly what a player would have seen.
//!
//! "Play time" is measured in game frames (`FPS` per second of play); the
//! `--speedup` option compresses that into watch time. Sinks write GIF
//! (no external tools needed), APNG (lossless), a PNG frame sequence, or
//! pipe raw frames to an `ffmpeg` binary for mp4/webm. (game2's AVI
//! MJPEG+PCM sink is left out until dewdrop-audio exists - the Sink
//! trait's `finish` still takes an optional track so it ports back
//! cleanly.)
//!
//! A script file drives the player for test footage - one command per
//! line, `<frame> <verb> [args]`:
//!   120 walk 1 0     held walk until `stop`
//!   340 stop         stop walking
//!   360 moveto 30 20 walk to a map tile
//!   440 click 700 400   click the map through the camera
//!   700 look 40 60   move the camera to a map tile (stops following)
//!   710 follow      camera chases the player again
//!   500 pause        toggle pause
//!   750 cancel       drop a walk-to in progress

use std::collections::BTreeMap;
use std::io::Write;

use dewdrop_core::engine::Buffer;
use dewdrop_core::session::{Command, Game, FPS};
use super::{Art, View};

/// Which file the frames land in
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Format {
    /// Animated GIF - plays anywhere, quantized to 256 colours a frame
    Gif,
    /// Animated PNG - lossless, plays in browsers, larger files
    Apng,
    /// One PNG per frame in a directory - for post-hoc tooling
    Frames,
    /// Pipe raw frames to an `ffmpeg` binary (mp4, webm, ...)
    Ffmpeg,
}

/// The named time compressions: `--speed` takes one of these, `--speedup`
/// takes any number.
pub fn speed_preset(name: &str) -> Option<f64> {
    match name {
        "realtime" | "1x" => Some(1.0),
        "2x" => Some(2.0),
        "5x" => Some(5.0),
        "10x" => Some(10.0),
        "60x" => Some(60.0),
        _ => None,
    }
}

/// One line of a script: either a player Command or a camera move (the
/// camera lives in the View, not the Game, so it isn't a Command)
#[derive(Debug, Clone)]
pub enum ScriptOp {
    Cmd(Command),
    /// Move the camera to a map tile and stop following the player
    Look(i32, i32),
    /// Camera chases the player again after a `look`
    Follow,
}

/// Everything a recording run needs to know
pub struct RecordOpts {
    /// Seconds of play time to simulate
    pub play_secs: u64,
    /// Game-time compression: watch seconds = play_secs / speedup
    pub speedup: f64,
    /// Video frames per second in the output file
    pub fps: u32,
    /// Downscale factor for the output frames (1.0 = full size)
    pub scale: f32,
    pub format: Format,
    /// Output path (a directory for `Frames`)
    pub out: String,
    pub zoom: f32,
    /// Camera start in map tiles (default: on the player)
    pub cam: Option<(i32, i32)>,
    /// In-game speed flag
    pub game_speed: u32,
    /// A script of timed ops to feed the player and camera
    pub script: Vec<(u64, ScriptOp)>,
    /// Path to an ffmpeg binary for `Format::Ffmpeg`
    pub ffmpeg: String,
    /// Reserved for when dewdrop-audio lands (game2 had it on by default)
    pub audio: bool,
    /// Exact game-frame count; when set, overrides `play_secs`
    pub frames: Option<u64>,
}

impl Default for RecordOpts {
    fn default() -> Self {
        Self {
            play_secs: 10,
            speedup: 1.0,
            fps: 12,
            scale: 1.0,
            format: Format::Gif,
            out: String::new(),
            zoom: 1.0,
            cam: None,
            game_speed: 1,
            script: Vec::new(),
            ffmpeg: "ffmpeg".to_string(),
            audio: false,
            frames: None,
        }
    }
}

/// Game frames between captured frames: at 1x a 12fps video keeps every
/// fifth render, at 60x it keeps one in three hundred
pub fn capture_every(speedup: f64, fps: u32) -> u64 {
    ((FPS as f64 * speedup) / fps.max(1) as f64).round().max(1.0) as u64
}

/// Parse a script file: `<frame> <verb> [args...]`, `#` comments, blanks ok
pub fn parse_script(text: &str) -> Result<Vec<(u64, ScriptOp)>, String> {
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let err = |why: &str| format!("script line {}: {} ({:?})", n + 1, why, line);
        let mut it = line.split_whitespace();
        let frame: u64 =
            it.next().and_then(|v| v.parse().ok()).ok_or_else(|| err("bad frame number"))?;
        let verb = it.next().ok_or_else(|| err("missing verb"))?;
        let num = |it: &mut std::str::SplitWhitespace| -> Result<f32, String> {
            it.next().and_then(|v| v.parse().ok()).ok_or_else(|| err("bad number"))
        };
        let op = match verb {
            "walk" => ScriptOp::Cmd(Command::Walk(num(&mut it)?, num(&mut it)?)),
            "stop" => ScriptOp::Cmd(Command::Walk(0.0, 0.0)),
            "moveto" => ScriptOp::Cmd(Command::MoveTo(num(&mut it)?, num(&mut it)?)),
            "click" => ScriptOp::Cmd(Command::ClickMap {
                mx: num(&mut it)? as i32,
                my: num(&mut it)? as i32,
                cam_x: 0.0,
                cam_y: 0.0,
                zoom: 1.0, // filled in at apply time
            }),
            "look" => ScriptOp::Look(num(&mut it)? as i32, num(&mut it)? as i32),
            "follow" => ScriptOp::Follow,
            "pause" => ScriptOp::Cmd(Command::TogglePause),
            "talk" => ScriptOp::Cmd(Command::Talk),
            "use" => ScriptOp::Cmd(Command::Interact),
            "give" => ScriptOp::Cmd(Command::Give),
            "buy" => ScriptOp::Cmd(Command::Buy),
            "sell" => ScriptOp::Cmd(Command::Sell),
            "cycle" => ScriptOp::Cmd(Command::CycleItem),
            "ride" => ScriptOp::Cmd(Command::Ride),
            "run" => ScriptOp::Cmd(Command::Run(true)),
            "walk_on" => ScriptOp::Cmd(Command::Run(false)),
            "cancel" => ScriptOp::Cmd(Command::CancelApproach),
            "choice" => ScriptOp::Cmd(Command::Choice(num(&mut it)? as usize)),
            "weather" => {
                let w = match it.next().ok_or_else(|| err("bad weather"))? {
                    "rain" => dewdrop_core::session::Weather::Rain,
                    _ => dewdrop_core::session::Weather::Sunny,
                };
                ScriptOp::Cmd(Command::SetWeather(w))
            }
            _ => return Err(err("unknown verb")),
        };
        out.push((frame, op));
    }
    out.sort_by_key(|(f, _)| *f);
    Ok(out)
}

/// The output path when `--out` isn't passed: `play-10s.gif` for a
/// --play-time run, `play-60f.gif` when --frames set the length.
pub fn default_out(format_name: &str, frames: Option<u64>, play_secs: u64) -> String {
    let ext = match format_name {
        "gif" => "gif",
        "apng" => "png",
        "frames" => "",
        "webm" => "webm",
        "mov" => "mov",
        _ => "mp4",
    };
    let len = match frames {
        Some(f) => format!("{}f", f),
        None => format!("{}s", play_secs),
    };
    if ext.is_empty() {
        format!("evidence/videos/{}", len)
    } else {
        format!("evidence/videos/play-{}.{}", len, ext)
    }
}

/// What a frame lands in. `push` takes the buffer by value - the GIF sink
/// quantizes it in place. `finish` gets an optional soundtrack for when
/// audio lands.
trait Sink {
    fn push(&mut self, buf: Buffer) -> std::io::Result<()>;
    fn finish(self: Box<Self>, audio: Option<&[i16]>) -> std::io::Result<()>;
}

/// gif crate's encoder over a File
struct GifSink {
    enc: gif::Encoder<std::fs::File>,
    delay_cs: u16,
}

/// png crate's APNG encoder; num/den hold the per-frame delay fraction
struct ApngSink {
    w: png::Writer<std::io::BufWriter<std::fs::File>>,
    num: u16,
    den: u16,
}

/// `out/frame-00000.png`, `frame-00001.png`, ...
struct FramesSink {
    dir: std::path::PathBuf,
    n: u32,
}

/// Raw RGBA frames piped to an ffmpeg child's stdin.
struct FfmpegSink {
    child: std::process::Child,
    video_path: String,
    pushed: u64,
}

impl Drop for FfmpegSink {
    // an error mid-run mustn't leave an ffmpeg holding an open pipe
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

fn open_sink(opts: &RecordOpts, w: usize, h: usize, n_frames: u64) -> std::io::Result<Box<dyn Sink>> {
    let other = |e: String| std::io::Error::new(std::io::ErrorKind::Other, e);
    match opts.format {
        Format::Gif => {
            let f = std::fs::File::create(&opts.out)?;
            let mut enc =
                gif::Encoder::new(f, w as u16, h as u16, &[]).map_err(|e| other(format!("gif encoder: {}", e)))?;
            enc.set_repeat(gif::Repeat::Infinite).map_err(|e| other(e.to_string()))?;
            // 2cs floor: viewers clamp shorter delays to ~50fps anyway
            Ok(Box::new(GifSink {
                enc,
                delay_cs: (100.0 / opts.fps.max(1) as f64).round().max(2.0) as u16,
            }))
        }
        Format::Apng => {
            let f = std::io::BufWriter::new(std::fs::File::create(&opts.out)?);
            let mut enc = png::Encoder::new(f, w as u32, h as u32);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.set_compression(png::Compression::Fast);
            enc.set_animated(n_frames.max(1) as u32, 0).map_err(|e| other(e.to_string()))?;
            let mut w = enc.write_header().map_err(|e| other(e.to_string()))?;
            w.set_frame_delay(1, opts.fps.max(1) as u16).map_err(|e| other(e.to_string()))?;
            Ok(Box::new(ApngSink { w, num: 1, den: opts.fps.max(1) as u16 }))
        }
        Format::Frames => {
            let dir = std::path::PathBuf::from(&opts.out);
            std::fs::create_dir_all(&dir)?;
            Ok(Box::new(FramesSink { dir, n: 0 }))
        }
        Format::Ffmpeg => {
            let container: &'static str = if opts.out.ends_with(".webm") { "webm" } else { "mp4" };
            let codec: &[&str] = if container == "webm" {
                &["-c:v", "libvpx-vp9", "-b:v", "2M"]
            } else {
                &["-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "20"]
            };
            let child = std::process::Command::new(&opts.ffmpeg)
                .args([
                    "-loglevel",
                    "error",
                    "-y",
                    "-f",
                    "rawvideo",
                    "-pix_fmt",
                    "rgba",
                    "-s",
                    &format!("{}x{}", w, h),
                    "-r",
                    &opts.fps.max(1).to_string(),
                    "-i",
                    "-",
                ])
                .args(codec)
                .args(["-f", container])
                .arg(&opts.out)
                .stdin(std::process::Stdio::piped())
                .spawn()
                .map_err(|e| {
                    other(format!(
                        "can't run {}: {} - install ffmpeg or pass --ffmpeg-path",
                        opts.ffmpeg, e
                    ))
                })?;
            Ok(Box::new(FfmpegSink { child, video_path: opts.out.clone(), pushed: 0 }))
        }
    }
}

impl Sink for GifSink {
    fn push(&mut self, mut buf: Buffer) -> std::io::Result<()> {
        let mut frame =
            gif::Frame::from_rgba_speed(buf.width as u16, buf.height as u16, &mut buf.pixels, 10);
        frame.delay = self.delay_cs;
        self.enc
            .write_frame(&frame)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))
    }
    fn finish(self: Box<Self>, _audio: Option<&[i16]>) -> std::io::Result<()> {
        Ok(())
    }
}

impl Sink for ApngSink {
    fn push(&mut self, buf: Buffer) -> std::io::Result<()> {
        self.w
            .set_frame_delay(self.num, self.den)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;
        self.w
            .write_image_data(&buf.pixels)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))
    }
    fn finish(self: Box<Self>, _audio: Option<&[i16]>) -> std::io::Result<()> {
        self.w
            .finish()
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))
    }
}

impl Sink for FramesSink {
    fn push(&mut self, buf: Buffer) -> std::io::Result<()> {
        let other =
            |e: png::EncodingError| std::io::Error::new(std::io::ErrorKind::Other, e.to_string());
        let path = self.dir.join(format!("frame-{:05}.png", self.n));
        self.n += 1;
        let f = std::io::BufWriter::new(std::fs::File::create(path)?);
        let mut enc = png::Encoder::new(f, buf.width as u32, buf.height as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        let mut w = enc.write_header().map_err(other)?;
        w.write_image_data(&buf.pixels).map_err(other)
    }
    fn finish(self: Box<Self>, _audio: Option<&[i16]>) -> std::io::Result<()> {
        Ok(())
    }
}

impl Sink for FfmpegSink {
    fn push(&mut self, buf: Buffer) -> std::io::Result<()> {
        self.pushed += 1;
        let stdin = self
            .child
            .stdin
            .as_mut()
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::Other, "ffmpeg stdin closed"))?;
        stdin.write_all(&buf.pixels)
    }
    fn finish(mut self: Box<Self>, audio: Option<&[i16]>) -> std::io::Result<()> {
        let other = |e: String| std::io::Error::new(std::io::ErrorKind::Other, e);
        drop(self.child.stdin.take());
        if !self.child.wait()?.success() {
            let _ = std::fs::remove_file(&self.video_path);
            return Err(other("ffmpeg video pass failed".into()));
        }
        if audio.is_some() {
            return Err(other("audio tracks wait on dewdrop-audio".into()));
        }
        Ok(())
    }
}

/// One scripted op's effect on the run: camera ops touch the View,
/// commands go to the game, and `walk` arms the held-key resend
fn apply_op(op: &ScriptOp, game: &mut Game, view: &mut View, held_walk: &mut Option<(f32, f32)>) {
    match op {
        ScriptOp::Look(tx, ty) => {
            view.follow = false;
            view.look_at(*tx as f32, *ty as f32);
        }
        ScriptOp::Follow => view.follow = true,
        // a `stop` lifts the key; the held resend below walks a real `walk`
        ScriptOp::Cmd(Command::Walk(dx, dy)) => {
            *held_walk = if *dx == 0.0 && *dy == 0.0 { None } else { Some((*dx, *dy)) };
        }
        ScriptOp::Cmd(Command::ClickMap { mx, my, .. }) => game.command(Command::ClickMap {
            mx: *mx,
            my: *my,
            cam_x: view.cam_x,
            cam_y: view.cam_y,
            zoom: view.zoom,
        }),
        ScriptOp::Cmd(c) => game.command(c.clone()),
    }
}

/// Play the game with no window for `play_secs` of play time, rendering a
/// video frame every `capture_every` game frames. Returns the output path.
pub fn run_recording(mut art: Art, mut opts: RecordOpts, seed: u64) -> std::io::Result<String> {
    let mut game = Game::new_seeded(seed);
    // DEWDROP_LOOK=name,slot,... - same hook as the window's dump path
    if let Ok(v) = std::env::var("DEWDROP_LOOK") {
        let p: Vec<u8> = v.split(',').skip(1).filter_map(|s| s.parse().ok()).collect();
        // 13 slots predates the font row - a missing font means PRINT
        if (13..=dewdrop_core::session::LOOK_OPTIONS.len()).contains(&p.len()) {
            let name = v.split(',').next().unwrap_or("").to_string();
            let look = dewdrop_core::session::Look {
                gender: p[0], skin: p[1], hair: p[2], hat: p[3],
                top: p[4], top_color: p[5], top_pattern: p[6],
                bottom: p[7], bottom_color: p[8], shoes: p[9],
                eyes: p[10], pet: p[11], pet_kind: p[12],
                font: *p.get(13).unwrap_or(&0),
            };
            game.command(dewdrop_core::session::Command::Customize { name, look });
            art.set_player_look(&look);
        }
    }
    // DEWDROP_PET=name - name the follower pet and max its hearts
    if let Ok(v) = std::env::var("DEWDROP_PET") {
        for c in game.critters.iter_mut() {
            if dewdrop_core::session::npcs::is_pet(c.kind) && !c.stray {
                c.name = v.clone();
                c.hearts = 5;
            }
        }
    }
    // DEWDROP_BARN=ready - offer + resources so a scripted `use` builds
    if std::env::var("DEWDROP_BARN").is_ok_and(|v| v == "ready") {
        game.barn_offer = true;
        game.gold = 2000;
        game.player.bag = vec![
            (dewdrop_core::session::ItemKind::Wood, 300),
            (dewdrop_core::session::ItemKind::Rock, 150),
        ];
    }
    // DEWDROP_OLIVIA=1 - stage the 2-star magazine scene (same as the
    // window's dump path): village, 9am, Olivia at 2 stars, at her door
    if std::env::var("DEWDROP_OLIVIA").is_ok() {
        use dewdrop_core::session::DAY_FRAMES;
        game.day = 1;
        game.tick_of_day = 9 * (DAY_FRAMES / 24) + 1;
        game.loc = "village";
        let (map, npcs, critters) = game.worlds.remove("village").unwrap();
        game.worlds.insert(
            "farm",
            (
                std::mem::replace(&mut game.map, map),
                std::mem::replace(&mut game.npcs, npcs),
                std::mem::replace(&mut game.critters, critters),
            ),
        );
        game.player.x = 10.5;
        game.player.y = 27.5;
        for n in game.npcs.iter_mut() {
            if n.id == 4 {
                n.friendship = 200;
            }
        }
    }
    // DEWDROP_MARYS=1 - stage a shot on Mary's Farm (same as the
    // window's dump path): swap the farm and marys_farm worlds
    if std::env::var("DEWDROP_MARYS").is_ok() {
        game.loc = "marys_farm";
        let (map, npcs, critters) = game.worlds.remove("marys_farm").unwrap();
        game.worlds.insert(
            "farm",
            (
                std::mem::replace(&mut game.map, map),
                std::mem::replace(&mut game.npcs, npcs),
                std::mem::replace(&mut game.critters, critters),
            ),
        );
        game.player.x = 34.0;
        game.player.y = 18.0;
    }
    // DEWDROP_DUCK=1 - stage an adopted duck by the pen (same as the
    // window's dump path)
    if std::env::var("DEWDROP_DUCK").is_ok() {
        use dewdrop_core::session::npcs::Critter;
        if game.loc != "marys_farm" {
            game.loc = "marys_farm";
            let (map, npcs, critters) = game.worlds.remove("marys_farm").unwrap();
            game.worlds.insert(
                "farm",
                (
                    std::mem::replace(&mut game.map, map),
                    std::mem::replace(&mut game.npcs, npcs),
                    std::mem::replace(&mut game.critters, critters),
                ),
            );
        }
        game.gold = game.gold.saturating_sub(1500);
        game.flags.insert("mary_duck".to_string());
        game.critters.push(Critter::chick(5, 0, 29.5, 23.5));
        game.player.x = 29.5;
        game.player.y = 21.5;
    }
    game.speed = opts.game_speed;
    let mut view = View::new(art);
    view.zoom = opts.zoom;
    view.follow = true;
    match opts.cam {
        Some((tx, ty)) => view.look_at(tx as f32, ty as f32),
        None => {
            let m = game.ui_model();
            view.look_at(m.player.x, m.player.y);
        }
    }

    let mut script: BTreeMap<u64, Vec<ScriptOp>> = BTreeMap::new();
    for (f, op) in std::mem::take(&mut opts.script) {
        script.entry(f).or_default().push(op);
    }
    let mut held_walk: Option<(f32, f32)> = None;
    // ops keyed to the first frame run before its render
    if let Some(ops) = script.remove(&0) {
        for op in &ops {
            apply_op(op, &mut game, &mut view, &mut held_walk);
        }
    }

    let every = capture_every(opts.speedup, opts.fps);
    let total_frames = opts.frames.unwrap_or(opts.play_secs * FPS as u64);
    let n_frames = total_frames.div_ceil(every);

    // a probe frame sizes the sinks (and the scale option) before the run
    let m0 = game.ui_model();
    let probe = view.render(&m0, (-1, -1));
    let probe = if (opts.scale - 1.0).abs() < f32::EPSILON { probe } else { probe.scaled(opts.scale) };
    let mut sink = open_sink(&opts, probe.width, probe.height, n_frames)?;
    sink.push(probe)?;

    let mut captured = 1u64;
    for f in 1..total_frames {
        if let Some(ops) = script.remove(&f) {
            for op in &ops {
                apply_op(op, &mut game, &mut view, &mut held_walk);
            }
        }
        if let Some((dx, dy)) = held_walk {
            game.command(Command::Walk(dx, dy));
        }
        game.update();
        if f % every == 0 {
            let model = game.ui_model();
            let buf = view.render(&model, (-1, -1));
            sink.push(if (opts.scale - 1.0).abs() < f32::EPSILON {
                buf
            } else {
                buf.scaled(opts.scale)
            })?;
            captured += 1;
            if captured % 25 == 0 {
                sayln!("{}/{} frames ({}% of play time)", captured, n_frames, f * 100 / total_frames.max(1));
            }
        }
    }
    if let Some((&f, _)) = script.iter().next() {
        eprintln!(
            "warning: script ops at frame {}+ never ran (recording ends at {})",
            f,
            total_frames - 1
        );
    }
    sink.finish(None)?;
    if opts.format == Format::Frames {
        sayln!("{} video frames over {} game frames -> {}", captured, total_frames, opts.out);
    } else {
        let size = std::fs::metadata(&opts.out).map(|m| m.len()).unwrap_or(0);
        sayln!(
            "{} video frames over {} game frames -> {} ({} bytes)",
            captured,
            total_frames,
            opts.out,
            size
        );
    }
    Ok(opts.out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_capture_every_scales_with_speedup() {
        // 60fps game, 12fps video: every 5th frame at 1x, 300th at 60x
        assert_eq!(capture_every(1.0, 12), 5);
        assert_eq!(capture_every(60.0, 12), 300);
        assert_eq!(capture_every(1.0, 60), 1);
        assert_eq!(capture_every(0.0, 12), 1);
    }

    #[test]
    fn test_parse_script_commands() {
        let s = "# a comment\n\n120 walk 1 0\n340 stop\n360 moveto 30 20\n440 click 700 400\n500 pause\n700 look 40 60\n750 cancel\n";
        let ops = parse_script(s).unwrap();
        assert_eq!(ops.len(), 7);
        assert!(matches!(ops[0], (120, ScriptOp::Cmd(Command::Walk(dx, dy))) if dx == 1.0 && dy == 0.0));
        assert!(matches!(ops[1], (340, ScriptOp::Cmd(Command::Walk(dx, dy))) if dx == 0.0 && dy == 0.0));
        assert!(matches!(ops[2], (360, ScriptOp::Cmd(Command::MoveTo(x, y))) if x == 30.0 && y == 20.0));
        assert!(matches!(ops[3], (440, ScriptOp::Cmd(Command::ClickMap { mx: 700, my: 400, .. }))));
        assert!(matches!(ops[4], (500, ScriptOp::Cmd(Command::TogglePause))));
        assert!(matches!(ops[5], (700, ScriptOp::Look(40, 60))));
        assert!(matches!(ops[6], (750, ScriptOp::Cmd(Command::CancelApproach))));
        assert!(parse_script("oops").is_err());
        assert!(parse_script("10 frobnicate").is_err());
    }

    #[test]
    fn test_script_sorts_by_frame() {
        let ops = parse_script("300 moveto 1 1\n10 pause\n").unwrap();
        assert_eq!(ops[0].0, 10);
        assert_eq!(ops[1].0, 300);
    }

    #[test]
    fn test_default_out_names() {
        assert_eq!(default_out("gif", Some(60), 10), "evidence/videos/play-60f.gif");
        assert_eq!(default_out("gif", None, 10), "evidence/videos/play-10s.gif");
        assert_eq!(default_out("frames", Some(60), 10), "evidence/videos/60f");
        assert_eq!(default_out("mp4", None, 5), "evidence/videos/play-5s.mp4");
    }

    #[test]
    fn test_speed_presets() {
        assert_eq!(speed_preset("realtime"), Some(1.0));
        assert_eq!(speed_preset("60x"), Some(60.0));
        assert_eq!(speed_preset("ludicrous"), None);
    }
}
