//! dewdrop-client: everything that turns a `UiModel` into pixels. Uses
//! only `dewdrop-core`'s public API - a frame is drawn from the model
//! alone, so the window, the recorder and the wasm page all render the
//! same thing.

/// A `println!` that doesn't panic when stdout's closed: headless dumps
/// and recordings write progress to pipes the reader may drop mid-run.
#[macro_export]
macro_rules! sayln {
    ($($arg:tt)*) => {{
        use std::io::Write;
        let _ = writeln!(std::io::stdout(), $($arg)*);
    }};
}

mod art;
mod draw;
pub mod record;
pub mod text;
mod view;

#[cfg(test)]
mod tests;

pub use art::{figure, palette_rgb, pet_sprite, Art};
pub use draw::{save_png, to_u32};
pub use record::{
    capture_every, default_out, parse_script, run_recording, speed_preset, Format, RecordOpts,
    ScriptOp,
};
pub use view::View;
