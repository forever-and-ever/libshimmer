//! Waterwheel: Malkus's leaky wheel, whose motion obeys Lorenz's equations exactly. The letters are
//! buckets around its rim, water pours in at the top at the rate of the work, and every bucket
//! leaks. A trickle turns the wheel steadily one way. Brisk work overfills it: the heavy side
//! swings past the bottom, the wheel slows, hesitates, and reverses, at moments no one can call.
//! The mark turns with it.

use std::array::from_fn;
use std::f64::consts::TAU;

use super::FABLE;
use crate::Spell;
use crate::kit::{AZURE, CYAN, ICE, Rng, cell, frac, lag, ramp, real, smooth};
use crate::paint::{Ink, Palette};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Waterwheel",
    blurb: "a leaky wheel can't pick a direction",
    credit: FABLE,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Waterwheel::new(seed)),
};

/// The wheel's friction against its leak, Lorenz's σ.
const BRAKE: f64 = 10.0;
const TURNS: [char; 4] = ['◴', '◷', '◶', '◵'];

/// Lorenz's flow with β = 1, the wheel's: the spin, and the water's imbalance from side to side
/// and from top to bottom, under `inflow`, his ρ.
fn flow([spin, side, top]: [f64; 3], inflow: f64) -> [f64; 3] {
    [
        BRAKE * (side - spin),
        inflow * spin - side - spin * top,
        spin * side - top,
    ]
}

struct Waterwheel {
    rng: Rng,
    wheel: [f64; 3],
    /// The angle the wheel has turned through.
    turn: f64,
    inflow: f64,
    pace: f64,
}

impl Waterwheel {
    fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        Self {
            wheel: [2.0 * rng.unit() - 1.0, 0.0, 0.0],
            rng,
            turn: 0.0,
            inflow: 0.5,
            pace: 0.3,
        }
    }
}

impl Shader for Waterwheel {
    fn tick(&mut self, stage: &Stage) {
        let work = stage.flow(/*window*/ 0.8) / 100.0;
        // a wait leaves the tap dripping, enough to keep the wheel turning one way
        let (inflow, pace) = match stage.spell {
            Spell::Busy => (
                11.5 + 7.5 * work.min(1.0) + 6.0 * work.max(1.0).ln(),
                0.3 + 0.2 * work.min(2.0),
            ),
            Spell::Wait => (12.0, 0.2),
            Spell::Idle => (0.5, 0.3),
        };
        self.inflow = lag(self.inflow, inflow, 1.5);
        self.pace = lag(self.pace, pace, 1.0);
        // a breath of air, so that a wheel at rest can start either way
        self.wheel[0] += 0.02 * (self.rng.unit() - 0.5);
        let h = TICK_SECS * self.pace;
        let step =
            |slope: [f64; 3], h: f64| -> [f64; 3] { from_fn(|k| self.wheel[k] + h * slope[k]) };
        let k1 = flow(self.wheel, self.inflow);
        let k2 = flow(step(k1, h / 2.0), self.inflow);
        let k3 = flow(step(k2, h / 2.0), self.inflow);
        let k4 = flow(step(k3, h), self.inflow);
        self.wheel =
            from_fn(|k| self.wheel[k] + h / 6.0 * (k1[k] + 2.0 * k2[k] + 2.0 * k3[k] + k4[k]));
        self.turn += h * self.wheel[0];
    }

    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let [_, side, top] = self.wheel;
        let n = real(stage.caption.len());
        let scale = 0.45 * self.inflow.max(8.0);
        let stops = [palette.grey(0.4), AZURE, CYAN, ICE].map(|stop| palette.legible(stop));
        canvas.letters = stage.letters(|i, _| {
            // the bucket's place in the room, from the top of the wheel
            let angle = TAU * real(i) / n + self.turn;
            let water = (side * angle.sin() + (self.inflow - top) * angle.cos()) / scale;
            let level = smooth(-0.3, 0.9, water);
            Ink::default().fg(ramp(&stops, level)).bold(level > 0.8)
        });
        canvas.mark = vec![self.bullet(stage, palette)];
    }

    fn bullet(&self, _stage: &Stage, palette: Palette) -> Ink {
        let spin = (self.wheel[0].abs() / 8.0).min(1.0);
        Ink::of(TURNS[cell(4.0 * frac(self.turn / TAU)).min(3)])
            .fg(palette.legible(CYAN).blend(palette.grey(0.5), spin))
            .bold(spin > 0.9)
    }
}
