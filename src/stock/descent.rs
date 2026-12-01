//! Descent: a marble rolls downhill on a loss that will not hold still. The caption is the
//! landscape, cool in its valleys and warm on its ridges, and the marble is the bright letter. It
//! rolls without slipping, so it is slow to start and slow to stop: it swings through a valley
//! and up the far side before it settles. The work is the learning rate, which is how hard the
//! slope pulls: a trickle lets the marble sink into the nearest basin, brisk work carries it over
//! the rim into the next, and all the while the ground shifts, so there is always somewhere lower
//! to be. The mark is the loss curve.

use super::FABLE;
use crate::Spell;
use crate::kit::{
    BARS, CORAL, MINT, STEEL, TANGERINE, WHITE, bump, lag, noise, ramp, real, smooth,
};
use crate::paint::{Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Descent",
    blurb: "a marble rolls down a shifting loss",
    credit: FABLE,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Descent::new(seed)),
};

/// Letters a second squared that a unit of slope pulls a sliding ball at a brisk rate. A marble
/// that rolls without slipping spends two sevenths of the pull on its spin.
const PULL: f64 = 90.0;
const ROLLING: f64 = 5.0 / 7.0;
/// Seconds in which rolling friction takes the marble's speed to 1/e.
const COAST: f64 = 3.0;
/// Seconds a bar of the loss curve covers, and its bars.
const EPOCH: f64 = 0.6;
const CURVE: usize = 5;

struct Descent {
    seed: i64,
    /// The marble's letter and its velocity in letters a second.
    at: f64,
    velocity: f64,
    rate: f64,
    /// The landscape's own time.
    shift: f64,
    /// Each letter's glow from the ball's passing.
    wake: Vec<f64>,
    /// The loss curve, the newest bar last, and the seconds and the loss gathered toward the next.
    curve: [f64; CURVE],
    epoch: (f64, f64),
}

impl Descent {
    fn new(seed: u64) -> Self {
        Self {
            seed: seed.cast_signed(),
            at: 0.0,
            velocity: 0.0,
            rate: 0.0,
            shift: 0.0,
            wake: Vec::new(),
            curve: [0.5; CURVE],
            epoch: (0.0, 0.0),
        }
    }

    /// The loss at letter `x`, from 0 to 1: long swells and shorter ones, each a pair that
    /// drifts both ways at once, so that the ground changes shape and goes nowhere.
    fn loss(&self, x: f64) -> f64 {
        let (s, t) = (self.seed, self.shift);
        let swell = |weight: f64, wave: f64, drift: f64, salt: i64| {
            weight
                * (noise(wave * x + drift * t, s.wrapping_add(salt))
                    + noise(wave * x - drift * t, s.wrapping_add(salt + 1)))
        };
        smooth(
            0.2,
            0.8,
            swell(0.3, 0.1, 0.06, 0) + swell(0.2, 0.21, 0.09, 2),
        )
    }
}

fn terrain(loss: f64) -> Rgb {
    ramp(&[MINT, STEEL, TANGERINE, CORAL], loss)
}

impl Shader for Descent {
    fn tick(&mut self, stage: &Stage) {
        let n = stage.caption.len();
        self.wake.resize(n, 0.0);
        let work = stage.flow(/*window*/ 0.8) / 100.0;
        let rate = match stage.spell {
            Spell::Busy => 0.25 + 0.75 * work.min(1.0) + 0.3 * work.max(1.0).ln(),
            Spell::Wait => 0.15,
            Spell::Idle => 0.05,
        };
        self.rate = lag(self.rate, rate, 0.6);
        self.shift += TICK_SECS * (0.3 + self.rate);
        let slope = self.loss(self.at + 0.5) - self.loss(self.at - 0.5);
        self.velocity -= TICK_SECS * (ROLLING * PULL * self.rate * slope + self.velocity / COAST);
        self.at += TICK_SECS * self.velocity;
        let end = real(n.saturating_sub(1));
        if self.at < 0.0 || self.at > end {
            self.at = self.at.clamp(0.0, end);
            self.velocity *= -0.5;
        }
        let fade = (-TICK_SECS / 0.35_f64).exp();
        for (i, wake) in self.wake.iter_mut().enumerate() {
            *wake = (*wake * fade).max(bump(real(i) - self.at, 1.3));
        }
        self.epoch = (
            self.epoch.0 + TICK_SECS,
            self.epoch.1 + TICK_SECS * self.loss(self.at),
        );
        if self.epoch.0 >= EPOCH {
            self.curve.rotate_left(1);
            self.curve[CURVE - 1] = self.epoch.1 / self.epoch.0;
            self.epoch = (0.0, 0.0);
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "A loss is in [0, 1]; rounding its scaled value deliberately selects a block glyph."
    )]
    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let grey = palette.grey(0.5);
        let hot = palette.legible(WHITE);
        canvas.letters = stage.letters(|i, _| {
            let ground = palette
                .legible(terrain(self.loss(real(i))))
                .blend(grey, 0.6);
            let wake = self.wake.get(i).copied().unwrap_or(0.0);
            let ink = Ink::default().fg(hot.blend(ground, wake)).bold(wake > 0.7);
            if wake > 0.7 {
                ink.bg(palette.fg.blend(palette.bg, 0.16 * wake))
            } else {
                ink
            }
        });
        canvas.mark = self
            .curve
            .iter()
            .map(|&loss| {
                Ink::of(BARS[(7.0 * loss).round() as usize])
                    .fg(palette.legible(terrain(loss)).blend(grey, 0.75))
            })
            .collect();
    }

    fn bullet(&self, _stage: &Stage, palette: Palette) -> Ink {
        Ink::of('●').fg(palette.legible(terrain(self.loss(self.at))))
    }
}
