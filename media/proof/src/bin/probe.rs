//! Prints what a reenactment paints, for whoever is tuning one.
//!
//! usage: probe RECIPE SEED SCRIPT [FROM TO EVERY] [ink]
//!
//! FROM and TO are seconds of the host's into the script and EVERY is ticks; `ink` adds each
//! cell's foreground beneath its row, with `_` for an underline and `!` for bold, and beneath
//! that the backdrop, when there is one.

use libshimmer::{Palette, Rgb, TICK};
use proof::Reenactment;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let ink = args.last().is_some_and(|arg| arg == "ink");
    let [recipe, seed, script, rest @ ..] = &args[..args.len() - usize::from(ink)] else {
        return Err("usage: probe RECIPE SEED SCRIPT [FROM TO EVERY] [ink]".into());
    };
    let mut reenactment = Reenactment::stage(
        recipe,
        seed.parse().map_err(|_| "SEED is a number")?,
        script,
    )?;
    let ticks = |seconds: f64| (seconds / TICK.as_secs_f64()).round() as u32;
    let number = |at: usize, default: f64| {
        rest.get(at).map_or(Ok(default), |arg| {
            arg.parse().map_err(|_| "FROM, TO and EVERY are numbers")
        })
    };
    let (from, to, every) = (
        ticks(number(0, 0.0)?),
        ticks(number(1, 1e9)?).min(reenactment.span),
        number(2, 1.0)? as u32,
    );
    let palette = Palette {
        fg: Rgb::new(208, 208, 208),
        bg: Rgb::new(14, 14, 17),
    };
    let started = std::time::Instant::now();
    reenactment.seek(from);
    eprintln!("sought {from} ticks in {:?}", started.elapsed());
    while reenactment.tick < to {
        let row = reenactment.row(palette);
        let text: String = row.cells().map(|(symbol, _)| symbol).collect();
        println!(
            "{:8.2}s {:?} {:.2} |{text}|",
            f64::from(reenactment.tick) * TICK.as_secs_f64(),
            reenactment.spell,
            reenactment.level
        );
        if ink {
            let inks: Vec<String> = row
                .cells()
                .map(|(_, ink)| {
                    let fg = ink.fg.map_or("------".into(), |fg| {
                        let [r, g, b] = fg.bytes();
                        format!("{r:02x}{g:02x}{b:02x}")
                    });
                    fg + if ink.underline.is_some() { "_" } else { "" }
                        + if ink.bold { "!" } else { "" }
                })
                .collect();
            println!("          {}", inks.join(" "));
            if !row.backdrop().is_empty() {
                let backdrop: Vec<String> = row
                    .backdrop()
                    .iter()
                    .map(|color| color.bytes().map(|byte| format!("{byte:02x}")).concat())
                    .collect();
                println!("        ░ {}", backdrop.join(" "));
            }
        }
        for _ in 0..every.max(1) {
            reenactment.step();
        }
    }
    Ok(())
}
