//! Writes what a reenactment paints, for `../hype.py`: each tick's paint on the wire, behind its
//! length as a little-endian u16.
//!
//! usage: film RECIPE SEED SCRIPT FROM TO FG BG
//!
//! FROM and TO are seconds of the host's into the script, and FG and BG the terminal's default
//! colors, each RRGGBB.

use std::io::{self, BufWriter, Write as _};

use libshimmer::TICK;
use proof::{Reenactment, ground};

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [recipe, seed, script, from, to, fg, bg] = &args[..] else {
        return Err("usage: film RECIPE SEED SCRIPT FROM TO FG BG".into());
    };
    let mut reenactment = Reenactment::stage(
        recipe,
        seed.parse().map_err(|_| "SEED is a number")?,
        script,
    )?;
    let ticks = |seconds: &str| {
        seconds
            .parse()
            .map(|seconds: f64| (seconds / TICK.as_secs_f64()).round() as u32)
            .map_err(|_| "FROM and TO are numbers")
    };
    let color = |hex: &str| u32::from_str_radix(hex, 16).map_err(|_| "FG and BG are RRGGBB");
    let (from, to) = (ticks(from)?, ticks(to)?);
    if to > reenactment.span {
        return Err(format!(
            "TO is past the script's {} ticks",
            reenactment.span
        ));
    }
    let palette = ground(color(fg)?, color(bg)?);
    reenactment.seek(from);
    let mut out = BufWriter::new(io::stdout().lock());
    let mut write = |bytes: &[u8]| out.write_all(bytes).map_err(|error| error.to_string());
    while reenactment.tick < to {
        let painted = reenactment.painted(palette);
        write(&(painted.len() as u16).to_le_bytes())?;
        write(&painted)?;
        reenactment.step();
    }
    out.flush().map_err(|error| error.to_string())
}
