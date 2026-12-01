//! Chladni: sand on a bowed string. The string stands in one of its modes, and every grain of sand
//! on it jitters as hard as the string moves beneath it, so the grains wander until they reach the
//! nodes, where nothing moves, and stay. The work bows the string and now and then shifts the
//! mode, and the sand hurries to the new nodes. The underline is the string; the mark names the
//! mode.

use std::f64::consts::{PI, TAU};

use super::FABLE;
use crate::Spell;
use crate::kit::{Rng, STEEL, VIOLET, lag, real, smooth};
use crate::paint::{Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Chladni",
    blurb: "sand gathers where a string is still",
    credit: FABLE,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Chladni::new(seed)),
};

const GRAINS: usize = 72;
/// Quanta between changes of mode, and the farthest a grain jumps in a tick, in string lengths.
const TUNE: f64 = 330.0;
const KICK: f64 = 0.04;
const DIGITS: [char; 10] = ['0', '1', '2', '3', '4', '5', '6', '7', '8', '9'];
const SAND: Rgb = Rgb(236.0, 204.0, 136.0);

struct Chladni {
    rng: Rng,
    /// Where each grain lies along the string, from 0 to 1.
    grains: Vec<f64>,
    mode: usize,
    /// Quanta since the mode changed, and how hard the string is bowed.
    bowed: f64,
    drive: f64,
}

impl Chladni {
    fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        Self {
            grains: (0..GRAINS).map(|_| rng.unit()).collect(),
            mode: 2 + rng.below(3),
            rng,
            bowed: 0.0,
            drive: 0.0,
        }
    }

    /// How far the string swings at `x` along it, from 0 at a node to 1.
    fn swing(&self, x: f64) -> f64 {
        (PI * real(self.mode) * x).sin().abs()
    }
}

impl Shader for Chladni {
    fn tick(&mut self, stage: &Stage) {
        let work = stage.flow(/*window*/ 0.8) / 100.0;
        let drive = match stage.spell {
            Spell::Busy => (0.35 + 0.65 * work.sqrt()).min(1.6),
            Spell::Wait => 0.12,
            Spell::Idle => 0.0,
        };
        self.drive = lag(self.drive, drive, 0.4);
        // a short string cannot show a high mode
        let highest = (stage.caption.len() / 3).clamp(2, 7);
        self.bowed += f64::from(stage.fresh());
        if self.bowed >= TUNE || self.mode > highest {
            self.bowed = 0.0;
            let other = 2 + self.rng.below(highest - 1);
            self.mode = if other >= self.mode && highest > 2 {
                (other + 1).min(highest)
            } else {
                other
            };
        }
        for k in 0..GRAINS {
            let x = self.grains[k];
            let jump = KICK * self.drive * self.swing(x) * (2.0 * self.rng.unit() - 1.0);
            // the ends are fixed, and sand that reaches one turns back
            self.grains[k] = (x + jump).abs().min(2.0 - (x + jump).abs()).clamp(0.0, 1.0);
        }
    }

    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let n = real(stage.caption.len());
        let grey = palette.grey(0.38);
        let sand = palette.legible(SAND);
        let string = palette.legible(VIOLET);
        // the string blurs between its two extremes
        let flicker = 0.8 + 0.2 * (TAU * 11.0 * stage.t).sin();
        canvas.letters = stage.letters(|i, _| {
            let middle = real(i) + 0.5;
            let heap: f64 = self
                .grains
                .iter()
                .map(|x| (1.0 - (x * n - middle).abs()).max(0.0))
                .sum::<f64>()
                * n
                / real(GRAINS);
            let level = smooth(1.0, 3.2, heap);
            let swing = self.swing(middle / n) * self.drive.min(1.0);
            Ink::default()
                .fg(sand.blend(palette.legible(STEEL).blend(grey, 0.3 * swing), level))
                .bold(level > 0.6)
                .underline(string.blend(palette.bg, 0.12 + 0.75 * swing * flicker))
        });
        canvas.mark = vec![
            Ink::of('∿').fg(string.blend(palette.grey(0.5), self.drive.min(1.0))),
            Ink::of(DIGITS[self.mode.min(9)]).fg(sand),
        ];
    }

    fn bullet(&self, _stage: &Stage, palette: Palette) -> Ink {
        Ink::of('∿').fg(palette
            .legible(VIOLET)
            .blend(palette.grey(0.5), self.drive.min(1.0)))
    }
}
