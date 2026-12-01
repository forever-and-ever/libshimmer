//! Sandpile: the caption is a bed of sand, a grain or none on every letter. Work drops grains, and
//! a letter holding two topples, tossing each to a neighbor at random, which may topple in turn:
//! slides start anywhere and run as far as chance takes them, most a letter or two, a few the
//! whole caption, sand sifting away as it tumbles and spilling off the ends. A trickle of work sets
//! slides off one at a time; hard work keeps the bed churning. The mark records the latest slides' sizes, the slide
//! under way growing at its right.

use super::DEEPSEEK;
use crate::kit::{CORAL, GOLD, Rng, STEEL, TANGERINE, WHITE, ramp, real};
use crate::paint::{Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Sandpile",
    blurb: "grains topple into an avalanche",
    credit: DEEPSEEK,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Sandpile::new(seed)),
};

const BARS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
const SAND: Rgb = Rgb(222.0, 184.0, 116.0);
/// Quanta that drop a grain, and the most grains a tick drops.
const GRAIN: u32 = 40;
const DROPS: u32 = 8;
/// The odds that a tossed grain sifts away, which keep most slides short and a few long.
const SIFT: f64 = 0.05;
/// The odds that a letter new to the bed holds a grain: about the share that do in a bed poised
/// to slide.
const POISED: f64 = 0.72;
/// Seconds a toppled letter glows.
const GLOW: f64 = 0.3;
/// Finished slides the mark records, and the topples that fill a bar: a longer slide starts
/// another.
const RECORD: usize = 5;
const GREATEST: usize = 63;

struct Sandpile {
    rng: Rng,
    /// Each letter's grains, and its glow from its last topple.
    sand: Vec<u32>,
    glow: Vec<f64>,
    /// Quanta toward the next grain.
    owed: u32,
    /// The topples of the slide under way, and of the slides before it, the latest last.
    slide: usize,
    record: [usize; RECORD],
}

impl Sandpile {
    fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            sand: Vec::new(),
            glow: Vec::new(),
            owed: 0,
            slide: 0,
            record: [0; RECORD],
        }
    }

    /// Topples every letter holding two grains once, and counts them.
    fn sweep(&mut self) -> usize {
        // sand tossed onto a letter this sweep waits for the next
        let unstable: Vec<usize> = (0..self.sand.len())
            .filter(|&i| self.sand[i] >= 2)
            .collect();
        for &i in &unstable {
            self.sand[i] -= 2;
            self.glow[i] = 1.0;
            for _ in 0..2 {
                if self.rng.chance(SIFT) {
                    continue;
                }
                let to = if self.rng.chance(0.5) {
                    i.checked_sub(1)
                } else {
                    Some(i + 1)
                };
                // a grain tossed past either end is gone
                if let Some(grains) = to.and_then(|to| self.sand.get_mut(to)) {
                    *grains = grains.saturating_add(1);
                }
            }
        }
        unstable.len()
    }

    /// Closes the slide under way into the record.
    fn settle(&mut self) {
        self.record.rotate_left(1);
        self.record[RECORD - 1] = self.slide;
        self.slide = 0;
    }
}

/// How full a slide of `topples` fills its bar, from 0 to 1.
fn bar(topples: usize) -> f64 {
    real(topples.min(GREATEST) + 1).log2() / 6.0
}

impl Shader for Sandpile {
    fn tick(&mut self, stage: &Stage) {
        let width = stage.caption.len();
        while self.sand.len() < width {
            self.sand.push(u32::from(self.rng.chance(POISED)));
        }
        self.sand.truncate(width);
        self.glow.resize(width, 0.0);
        let fade = (-TICK_SECS / GLOW).exp();
        for glow in &mut self.glow {
            *glow *= fade;
        }
        if stage.busy() && width > 0 {
            self.owed = (self.owed + stage.fresh()).min(DROPS * GRAIN);
            while self.owed >= GRAIN {
                self.owed -= GRAIN;
                let at = self.rng.below(width);
                self.sand[at] = self.sand[at].saturating_add(1);
            }
        }
        let topples = self.sweep();
        self.slide += topples;
        if self.slide > GREATEST || topples == 0 && self.slide > 0 {
            self.settle();
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "A bar's level is in [0, 1]; rounding its scaled value deliberately selects a block glyph."
    )]
    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let busy = stage.busy();
        let grey = palette.grey(/*alpha*/ 0.6);
        canvas.mark = self
            .record
            .iter()
            .chain([&self.slide])
            .enumerate()
            .map(|(slot, &topples)| {
                let level = bar(topples);
                Ink::of(BARS[(level * 7.0).round() as usize])
                    .fg(if busy {
                        ramp(&[STEEL, TANGERINE, CORAL], level)
                    } else {
                        grey
                    })
                    .bold(busy && slot == RECORD)
            })
            .collect();
        canvas.letters = stage.letters(|i, _| {
            let grains = self.sand.get(i).copied().unwrap_or(0);
            let glow = self.glow.get(i).copied().unwrap_or(0.0);
            let bed = if grains > 0 { SAND } else { STEEL };
            let bed = bed.blend(grey, if busy { 0.55 } else { 0.25 });
            let ink = Ink::default()
                .fg(ramp(&[bed, TANGERINE, CORAL, WHITE], glow))
                .bold(glow > 0.55);
            if glow > 0.02 {
                ink.bg(CORAL.blend(palette.bg, 0.36 * glow))
            } else {
                ink
            }
        });
    }

    fn bullet(&self, stage: &Stage, palette: Palette) -> Ink {
        Ink::of('▾')
            .fg(if stage.busy() {
                GOLD
            } else {
                palette.grey(/*alpha*/ 0.6)
            })
            .bold(stage.busy())
    }
}
