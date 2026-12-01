//! Pendula: a pendulum wave. Every letter hangs a pendulum a little shorter than the one before,
//! so that in one cycle each swings once more than its neighbor. Released together they drift out
//! of step into a travelling wave, then into pairs, threes and apparent disorder, and at the end
//! of the cycle fall back into line as though nothing had happened. Work is the passage of their
//! time.

use std::f64::consts::TAU;

use super::FABLE;
use crate::Spell;
use crate::kit::{AZURE, TANGERINE, hash, lag, real};
use crate::paint::{Ink, Palette};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Pendula",
    blurb: "pendulums drift out of step and back",
    credit: FABLE,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Pendula::new(seed)),
};

/// Seconds of the pendulums' time until they realign, and the swings the first makes in them.
const CYCLE: f64 = 48.0;
const SWINGS: f64 = 26.0;

struct Pendula {
    /// The pendulums' time, and how fast it runs.
    time: f64,
    pace: f64,
}

impl Pendula {
    fn new(seed: u64) -> Self {
        Self {
            time: CYCLE * hash(seed.cast_signed()),
            pace: 0.22,
        }
    }

    /// Where pendulum `i` hangs, from −1 at the left of its swing to 1 at the right.
    fn sway(&self, i: usize) -> f64 {
        (TAU * (SWINGS + real(i)) * self.time / CYCLE).cos()
    }
}

impl Shader for Pendula {
    fn tick(&mut self, stage: &Stage) {
        let work = stage.flow(/*window*/ 0.8) / 100.0;
        let pace = if stage.busy() {
            0.35 + 0.65 * work.min(1.0) + 0.3 * work.max(1.0).ln()
        } else {
            0.22
        };
        self.pace = lag(self.pace, pace, 0.8);
        self.time += TICK_SECS * self.pace;
    }

    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let grey = palette.grey(0.4);
        canvas.letters = stage.letters(|i, _| {
            let sway = self.sway(i);
            let hue = palette.legible(if sway < 0.0 { AZURE } else { TANGERINE });
            Ink::default()
                .fg(hue.blend(grey, sway.abs().powf(1.5)))
                .bold(sway.abs() > 0.92)
        });
        canvas.mark = vec![self.bullet(stage, palette)];
    }

    fn bullet(&self, stage: &Stage, palette: Palette) -> Ink {
        let sway = self.sway(0);
        let glyph = if sway < -0.38 {
            '╱'
        } else if sway > 0.38 {
            '╲'
        } else {
            '│'
        };
        Ink::of(glyph).fg(if stage.spell == Spell::Idle {
            palette.grey(0.6)
        } else {
            palette.legible(if sway < 0.0 { AZURE } else { TANGERINE })
        })
    }
}
