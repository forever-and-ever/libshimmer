//! Relay: an eight-bit shift register walks a local bus across the caption, arcing when a relay
//! closes. Under heavy output a second runner joins the bus a third of the caption ahead, and a
//! third under a torrent. Every 255 shifts the register has walked all its states and is back where
//! it began, and its lamps mark the lap in gold. A torrent is also when a moth can get into a relay: the contact fails to
//! close, and the register stalls on it until the moth is lifted off and taped into the log.

use super::DEEPSEEK;
use crate::kit::{AZURE, CORAL, CYAN, GOLD, ICE, Rng, STEEL, SUN, WHITE, frac, lag, smooth};
use crate::paint::{Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Relay",
    blurb: "a relay register walks the bus",
    credit: DEEPSEEK,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Relay::new(seed)),
};

const SHIFT: u64 = 12;
const BUS_HALF_WIDTH: usize = 4;
/// Seconds a closing relay arcs, and seconds the runner's wake fades behind it.
const ARC: f64 = 0.2;
const WAKE: f64 = 0.2;
/// The quantum rate, in hundreds a second, at which each runner joins the bus: the first is always
/// on it.
const RUNNERS: [f64; 3] = [-1.0, 0.9, 1.7];
/// The shifts in which the register walks all its states, and the seconds its lamps mark the lap.
const PERIOD: u64 = 255;
const LAP: f64 = 1.5;
/// The odds that a relay closing under a torrent closes on a moth, the seconds of work the moth
/// holds the contact open, and the seconds its page of the log then shows.
const BUG: f64 = 1.0 / 1500.0;
const STALL: f64 = 4.0;
const LOG: f64 = 6.0;
const MOTH: Rgb = Rgb(206.0, 180.0, 138.0);

struct Relay {
    bits: u8,
    seen: u64,
    /// Shifts the register has made, and when it last came back to where it began.
    shifts: u64,
    lapped: f64,
    /// When a relay last closed, and when the register last shifted.
    pulse: f64,
    shifted: f64,
    /// The quantum rate in hundreds a second, smoothed.
    load: f64,
    /// The moths' own draws, the seconds of work one has held a contact open, and when the last
    /// went into the log.
    luck: Rng,
    moth: Option<f64>,
    logged: f64,
}

impl Relay {
    fn new(seed: u64) -> Self {
        Self {
            // any state but zero, which the register never leaves
            bits: seed.to_le_bytes()[0] | 1,
            seen: 0,
            shifts: 0,
            lapped: f64::NEG_INFINITY,
            pulse: f64::NEG_INFINITY,
            shifted: f64::NEG_INFINITY,
            load: 0.0,
            luck: Rng::new(!seed),
            moth: None,
            logged: f64::NEG_INFINITY,
        }
    }
}

impl Shader for Relay {
    fn tick(&mut self, stage: &Stage) {
        let target = stage.quanta / SHIFT;
        if !stage.busy() {
            self.seen = target;
            self.load = lag(self.load, 0.0, /*tau*/ 1.5);
            return;
        }
        self.load = lag(
            self.load,
            stage.flow(/*window*/ 0.5) / 100.0,
            /*tau*/ 1.5,
        );
        if let Some(held) = self.moth {
            self.seen = target;
            self.moth = Some(held + TICK_SECS).filter(|&held| held < STALL);
            if self.moth.is_none() {
                self.logged = stage.t;
            }
            return;
        }
        while self.seen < target {
            self.seen += 1;
            // x⁸ + x⁶ + x⁵ + x⁴ + 1 is primitive: the register visits all 255 states
            let feedback =
                ((self.bits >> 7) ^ (self.bits >> 5) ^ (self.bits >> 4) ^ (self.bits >> 3)) & 1;
            // a relay closes when a 1 follows a 0 onto the bus
            if feedback == 1 && self.bits & 1 == 0 {
                self.pulse = stage.t;
                if self.load > RUNNERS[2] && self.luck.chance(BUG) {
                    self.moth = Some(0.0);
                    self.seen = target;
                    return;
                }
            }
            self.bits = self.bits << 1 | feedback;
            self.shifts += 1;
            self.shifted = stage.t;
            if self.shifts.is_multiple_of(PERIOD) {
                self.lapped = stage.t;
            }
        }
    }

    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let busy = stage.busy();
        let grey = palette.grey(/*alpha*/ 0.6);
        let width = stage.caption.len();
        let head = if width == 0 {
            0
        } else {
            usize::try_from(self.shifts).unwrap_or_default() % width
        };
        let arc = busy && stage.t - self.pulse < ARC;
        let wake = 0.42 * (1.0 - (stage.t - self.shifted) / WAKE).max(0.0);
        // a stalled register leaves its bus all but dark
        let power = if self.moth.is_some() { 0.3 } else { 1.0 };
        let moth = Ink::of('ж').fg(palette.legible(MOTH));
        let (hot, cool) = (palette.legible(WHITE), palette.legible(ICE));
        canvas.letters = stage.letters(|i, _| {
            let mut ink = Ink::default().fg(grey);
            if self.moth.is_some() && i == head {
                let fault = busy && frac(stage.t / 0.7) < 0.5;
                return if fault {
                    moth.bg(CORAL.blend(palette.bg, 0.4))
                } else {
                    moth
                };
            }
            if !busy {
                return ink;
            }
            let mut shade = palette.bg;
            for (runner, &joins) in RUNNERS.iter().enumerate() {
                let present = power * smooth(joins - 0.1, joins + 0.1, self.load);
                let at = (head + runner * width / RUNNERS.len()) % width;
                // each runner carries the register three relays on
                let bit = (self
                    .bits
                    .rotate_left(3 * u32::try_from(runner).unwrap_or_default())
                    >> (i % 8))
                    & 1
                    == 1;
                let lit = present > 0.5;
                if i == at {
                    ink = ink.fg(hot.blend(grey, present)).bold(ink.bold || lit);
                    shade = if arc { SUN } else { AZURE }.blend(shade, 0.42 * present);
                } else if i.abs_diff(at) <= BUS_HALF_WIDTH && bit {
                    ink = ink.fg(cool.blend(grey, present)).bold(ink.bold || lit);
                    shade = AZURE.blend(shade, 0.13 * present);
                }
                if (i + 1) % width == at {
                    shade = AZURE.blend(shade, wake * present);
                }
            }
            if shade == palette.bg {
                ink
            } else {
                ink.bg(shade)
            }
        });
        let lap = busy && stage.t - self.lapped < LAP;
        canvas.mark = (0..3)
            .map(|bit| {
                let on = lap || (self.bits >> bit) & 1 == 1;
                let lamp = if lap { GOLD } else { CYAN };
                Ink::of(if on { '●' } else { '○' })
                    .fg(if on { lamp } else { STEEL })
                    .bold(busy && on)
            })
            .collect();
        let page = (stage.t - self.logged) / LOG;
        if page < 1.0 {
            let fade = |color: Rgb| color.blend(palette.bg, (3.0 * (1.0 - page)).min(1.0));
            let paper = fade(palette.grey(0.6));
            canvas.tail = vec![
                Ink::default(),
                Ink::of('[').fg(paper),
                moth.fg(fade(palette.legible(MOTH))),
                Ink::of(']').fg(paper),
            ];
        }
    }

    fn bullet(&self, stage: &Stage, palette: Palette) -> Ink {
        if self.moth.is_some() {
            return Ink::of('ж').fg(palette.legible(MOTH));
        }
        let busy = stage.busy();
        let arc = busy && stage.t - self.pulse < ARC;
        Ink::of(if arc { 'ϟ' } else { '⌁' })
            .fg(if busy {
                if arc { SUN } else { CYAN }
            } else {
                palette.grey(/*alpha*/ 0.6)
            })
            .bold(busy)
    }
}
