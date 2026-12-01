//! Relay: an eight-bit shift register walks a local bus across the caption, arcing when a relay
//! closes. Under heavy output a second runner joins the bus a third of the caption ahead, and a
//! third under a torrent.

use super::DEEPSEEK;
use crate::kit::{AZURE, CYAN, ICE, STEEL, SUN, WHITE, lag, smooth};
use crate::paint::{Ink, Palette};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage};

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

struct Relay {
    bits: u8,
    seen: u64,
    /// When a relay last closed, and when the register last shifted.
    pulse: f64,
    shifted: f64,
    /// The quantum rate in hundreds a second, smoothed.
    load: f64,
}

impl Relay {
    fn new(seed: u64) -> Self {
        Self {
            // any state but zero, which the register never leaves
            bits: seed.to_le_bytes()[0] | 1,
            seen: 0,
            pulse: f64::NEG_INFINITY,
            shifted: f64::NEG_INFINITY,
            load: 0.0,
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
        while self.seen < target {
            self.seen += 1;
            // x⁸ + x⁶ + x⁵ + x⁴ + 1 is primitive: the register visits all 255 states
            let feedback =
                ((self.bits >> 7) ^ (self.bits >> 5) ^ (self.bits >> 4) ^ (self.bits >> 3)) & 1;
            // a relay closes when a 1 follows a 0 onto the bus
            if feedback == 1 && self.bits & 1 == 0 {
                self.pulse = stage.t;
            }
            self.bits = self.bits << 1 | feedback;
            self.shifted = stage.t;
        }
    }

    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let busy = stage.busy();
        let grey = palette.grey(/*alpha*/ 0.6);
        let width = stage.caption.len();
        let head = if width == 0 {
            0
        } else {
            usize::try_from(stage.quanta / SHIFT).unwrap_or_default() % width
        };
        let arc = busy && stage.t - self.pulse < ARC;
        let wake = 0.42 * (1.0 - (stage.t - self.shifted) / WAKE).max(0.0);
        canvas.letters = stage.letters(|i, _| {
            let mut ink = Ink::default().fg(grey);
            if !busy {
                return ink;
            }
            let mut shade = palette.bg;
            for (runner, &joins) in RUNNERS.iter().enumerate() {
                let present = smooth(joins - 0.1, joins + 0.1, self.load);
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
                    ink = ink.fg(WHITE.blend(grey, present)).bold(ink.bold || lit);
                    shade = if arc { SUN } else { AZURE }.blend(shade, 0.42 * present);
                } else if i.abs_diff(at) <= BUS_HALF_WIDTH && bit {
                    ink = ink.fg(ICE.blend(grey, present)).bold(ink.bold || lit);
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
        canvas.mark = (0..3)
            .map(|bit| {
                let on = (self.bits >> bit) & 1 == 1;
                Ink::of(if on { '●' } else { '○' })
                    .fg(if on { CYAN } else { STEEL })
                    .bold(busy && on)
            })
            .collect();
    }

    fn bullet(&self, stage: &Stage, palette: Palette) -> Ink {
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
