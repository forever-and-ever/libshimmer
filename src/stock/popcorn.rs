//! Popcorn: every letter is a kernel, and the work is the heat. Each kernel pops at a heat of its
//! own, most of them close together: the pan warms, a few go early, then nearly all at once, then
//! the stragglers, and one in twenty never does. When the pan falls quiet the bowl is emptied and
//! the next batch goes in. Some batches are more alike than others, and a hot flame under a full
//! pan of like kernels pops them faster than the pan can hold: the batch spills over its side.

use super::FABLE;
use crate::Spell;
use crate::kit::{CORAL, Rng, TANGERINE, WHITE, cell, chance, ramp, real, salt};
use crate::paint::{Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Popcorn",
    blurb: "kernels pop: a few, then all at once",
    credit: FABLE,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Popcorn::new(seed)),
};

/// The quanta of heat at which a kernel pops, and how far kernels differ.
const HEAT: f64 = 420.0;
const SPREAD: f64 = 110.0;
/// The odds a kernel is a dud, and the seconds a quiet pan waits before it is emptied.
const DUD: f64 = 0.05;
/// Quanta of heat a second that a wait still gives.
const PILOT: f64 = 8.0;
const QUIET: f64 = 1.6;
/// The pops within about a third of a second that fill the pan to its brim, as a share of its
/// kernels and at the fewest, and the most pieces that land outside it.
const BRIM: f64 = 0.3;
const FEWEST: f64 = 5.0;
const SPILL: usize = 6;
const KERNEL: Rgb = Rgb(214.0, 142.0, 36.0);
const FLUFF: Rgb = Rgb(255.0, 246.0, 220.0);

struct Kernel {
    /// The heat at which it pops, infinite for a dud, and when it did.
    pops_at: f64,
    popped: Option<f64>,
}

struct Popcorn {
    rng: Rng,
    /// A kernel under every letter; a change of caption leaves the pan as it is.
    kernels: Vec<Kernel>,
    heat: f64,
    /// Seconds the pan has been quiet, and when a kernel last popped.
    quiet: f64,
    latest: f64,
    /// The pops still crowding the pan, and when each piece that spilled out of it landed.
    rush: f64,
    spilt: Vec<f64>,
    /// The batches' own draws, and how far this batch's kernels differ, as a share of [`SPREAD`].
    luck: Rng,
    unlike: f64,
}

impl Popcorn {
    fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            kernels: Vec::new(),
            heat: 0.0,
            quiet: 0.0,
            latest: f64::NEG_INFINITY,
            rush: 0.0,
            spilt: Vec::new(),
            luck: Rng::new(!seed),
            unlike: 1.0,
        }
    }

    /// A fresh kernel for the pan as hot as it is: one dropped into a hot pan still takes a moment.
    fn kernel(&mut self) -> Kernel {
        // three draws make a fair bell
        let bell = 2.0 * (self.rng.unit() + self.rng.unit() + self.rng.unit() - 1.5);
        let soonest = self.heat + 150.0 * self.rng.unit();
        Kernel {
            pops_at: if self.rng.chance(DUD) {
                f64::INFINITY
            } else {
                (HEAT + SPREAD * self.unlike * bell).max(soonest)
            },
            popped: None,
        }
    }
}

impl Shader for Popcorn {
    fn tick(&mut self, stage: &Stage) {
        self.kernels.truncate(stage.caption.len());
        while self.kernels.len() < stage.caption.len() {
            let kernel = self.kernel();
            self.kernels.push(kernel);
        }
        if stage.spell == Spell::Idle {
            return;
        }
        // a wait turns the flame down to a pilot light
        self.heat += if stage.busy() {
            f64::from(stage.fresh())
        } else {
            0.4 * f64::from(stage.fresh()) + PILOT * TICK_SECS
        };
        let crowd = self.rush * (-TICK_SECS / 0.3_f64).exp();
        self.rush = crowd;
        for kernel in &mut self.kernels {
            if kernel.popped.is_none() && self.heat >= kernel.pops_at {
                kernel.popped = Some(stage.t);
                self.latest = stage.t;
                self.rush += 1.0;
            }
        }
        let brim = (BRIM * real(self.kernels.len())).max(FEWEST);
        if self.rush > crowd.max(brim) && self.spilt.len() < SPILL {
            self.spilt.push(stage.t);
        }
        let spent = self
            .kernels
            .iter()
            .all(|kernel| kernel.popped.is_some() || kernel.pops_at.is_infinite());
        if spent {
            self.quiet += TICK_SECS;
            if self.quiet > QUIET {
                // the bowl is emptied, and the next batch goes into a cold pan
                self.kernels.clear();
                self.spilt.clear();
                (self.heat, self.quiet) = (0.0, 0.0);
                self.unlike = 0.6 + self.luck.unit();
            }
        }
    }

    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let warmth = (self.heat / HEAT).min(1.0);
        let n = real(stage.caption.len());
        // the bowl empties from the left over the last of the quiet
        let emptied = n * (self.quiet - 1.0) / (QUIET - 1.0);
        let tick = salt(cell(stage.t / TICK_SECS));
        canvas.letters = stage.letters(|i, _| {
            let Some(kernel) = self.kernels.get(i) else {
                return Ink::default();
            };
            if real(i) < emptied {
                return Ink::default().fg(palette.grey(0.3));
            }
            if let Some(at) = kernel.popped {
                let age = stage.t - at;
                let burst = (-age / 0.1).exp();
                let bounce = 0.25 * (-age / 0.5).exp() * (18.0 * age).sin().abs();
                let ink = Ink::default()
                    .fg(palette
                        .legible(FLUFF)
                        .blend(palette.grey(0.6), 1.0 - bounce))
                    .bold(true);
                if burst > 0.03 {
                    ink.bg(WHITE.blend(palette.bg, 0.55 * burst))
                } else {
                    ink
                }
            } else {
                let rattles = kernel.pops_at.is_finite()
                    && chance(
                        tick ^ salt(i).wrapping_mul(7919),
                        0.02 + 0.25 * warmth * warmth,
                    );
                let heat = 0.25 + 0.5 * warmth + 0.25 * f64::from(rattles);
                Ink::default().fg(palette.legible(KERNEL).blend(palette.grey(0.4), heat))
            }
        });
        canvas.mark = vec![self.bullet(stage, palette)];
        if !self.spilt.is_empty() {
            let spilt = self.spilt.iter().map(|&landed| {
                let age = stage.t - landed;
                let bounce = (-age / 0.5).exp() * (18.0 * age).sin().abs();
                Ink::of('✽')
                    .fg(palette
                        .legible(FLUFF)
                        .blend(palette.grey(0.6), 0.6 + 0.4 * bounce))
                    .bold(age < 0.4)
            });
            canvas.tail = std::iter::once(Ink::default()).chain(spilt).collect();
        }
    }

    fn bullet(&self, stage: &Stage, palette: Palette) -> Ink {
        let warmth = (self.heat / HEAT).min(1.0);
        Ink::of('◠')
            .fg(palette.legible(ramp(&[palette.grey(0.5), TANGERINE, CORAL], warmth)))
            .bold(stage.t - self.latest < 0.12)
    }
}
