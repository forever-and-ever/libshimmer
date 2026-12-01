//! Descent: a heavy ball rolls downhill on a loss that will not hold still. The caption is the
//! landscape, cool in its valleys and warm on its ridges, and the ball is the bright letter. The
//! work is the learning rate: a trickle lets the ball sink into the nearest basin, brisk work
//! swings it through and over the rim into the next, and all the while the ground shifts, so
//! there is always somewhere lower to be. The mark is the loss curve.

use super::FABLE;
use crate::Spell;
use crate::kit::{
    BARS, CORAL, MINT, Rng, STEEL, TANGERINE, WHITE, bump, lag, noise, ramp, real, smooth,
};
use crate::paint::{Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Descent",
    blurb: "a ball rolls down a shifting loss",
    credit: FABLE,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Descent::new(seed)),
};

/// The step a unit of slope earns at a brisk rate, and the share of its velocity the ball keeps.
const STEP: f64 = 4.5;
const MOMENTUM: f64 = 0.9;
/// Seconds a bar of the loss curve covers, and its bars.
const EPOCH: f64 = 0.6;
const CURVE: usize = 5;

struct Descent {
    seed: i64,
    rng: Rng,
    /// The ball's letter and its velocity in letters a tick.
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
            rng: Rng::new(seed),
            at: 0.0,
            velocity: 0.0,
            rate: 0.0,
            shift: 0.0,
            wake: Vec::new(),
            curve: [0.5; CURVE],
            epoch: (0.0, 0.0),
        }
    }

    /// The loss at letter `x`, from 0 to 1.
    fn loss(&self, x: f64) -> f64 {
        let (s, t) = (self.seed, self.shift);
        let raw = 0.55 * noise(0.16 * x + 0.2 * t, s)
            + 0.3 * noise(0.37 * x - 0.3 * t, s.wrapping_add(1))
            + 0.15 * noise(0.9 * x + 0.5 * t, s.wrapping_add(2));
        smooth(0.25, 0.75, raw)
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
            Spell::Busy => 0.25 + 0.75 * work.min(1.0) + 0.5 * work.max(1.0).ln(),
            Spell::Wait => 0.15,
            Spell::Idle => 0.05,
        };
        self.rate = lag(self.rate, rate, 0.6);
        self.shift += TICK_SECS * (0.3 + 1.4 * self.rate);
        let slope = (self.loss(self.at + 0.25) - self.loss(self.at - 0.25)) / 0.5;
        // each step sees the slope through a noisy batch
        let batch = self.rng.unit() + self.rng.unit() + self.rng.unit() - 1.5;
        self.velocity = MOMENTUM * self.velocity - STEP * self.rate * (slope + 0.035 * batch);
        self.at += self.velocity;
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
