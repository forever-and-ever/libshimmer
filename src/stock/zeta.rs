//! Zeta: the critical line of Riemann's zeta function, read through Hardy's Z, which is real there
//! and vanishes exactly where zeta does. The line scrolls past at the pace of the work, gold where
//! Z is positive and blue where it is negative, and every zero that crosses is a spark. The first
//! lies at height 14.13; a long job climbs to where they crowd.

use std::f64::consts::{PI, TAU};

use super::FABLE;
use crate::Spell;
use crate::kit::{AZURE, GOLD, WHITE, bump, cell, hash, real};
use crate::paint::{BACKDROP, Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Zeta",
    blurb: "zeros pass on the critical line",
    credit: FABLE,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Zeta::new(seed)),
};

/// Height a column spans, height a quantum climbs, and height a second of any bout climbs.
const STRIDE: f64 = 0.22;
const CLIMB: f64 = 0.004;
const CREEP: f64 = 0.03;
/// Columns before the first letter: the mark and its space.
const LEAD: usize = 2;

/// Hardy's Z at height `t`, by the Riemann–Siegel formula with its first correction: good to a
/// few hundredths from the first zero on, and better with height.
fn hardy(t: f64) -> f64 {
    let theta = t / 2.0 * (t / TAU).ln() - t / 2.0 - PI / 8.0
        + 1.0 / (48.0 * t)
        + 7.0 / (5760.0 * t.powi(3));
    let root = (t / TAU).sqrt();
    let terms = cell(root);
    let sum: f64 = (1..=terms)
        .map(|n| (theta - t * real(n).ln()).cos() / real(n).sqrt())
        .sum();
    let p = root - real(terms);
    let (above, below) = ((TAU * (p * p - p - 1.0 / 16.0)).cos(), (TAU * p).cos());
    // both vanish at p = ¼ and ¾, where the quotient tends to ½
    let correction = if below.abs() < 1e-9 {
        0.5
    } else {
        above / below
    };
    let sign = if terms.is_multiple_of(2) { -1.0 } else { 1.0 };
    2.0 * sum + sign * correction / root.sqrt()
}

struct Zeta {
    /// The height at the line's first column.
    height: f64,
}

impl Zeta {
    fn new(seed: u64) -> Self {
        Self {
            height: 12.0 + 40.0 * hash(seed.cast_signed()),
        }
    }
}

/// Z at every column and one past, and how near a zero each column lies, from 0 to 1.
fn survey(height: f64) -> (Vec<f64>, Vec<f64>) {
    let field: Vec<f64> = (0..=BACKDROP)
        .map(|column| hardy(height + STRIDE * real(column)))
        .collect();
    let zero = |a: usize| {
        let (here, next) = (field[a], field[a + 1]);
        (here * next < 0.0).then(|| real(a) + here / (here - next))
    };
    let sparks = (0..BACKDROP)
        .map(|column| {
            [column.checked_sub(1), Some(column)]
                .into_iter()
                .filter_map(|a| zero(a?))
                .map(|at| bump(real(column) - at, 0.8))
                .fold(0.0, f64::max)
        })
        .collect();
    (field, sparks)
}

fn hue(z: f64) -> Rgb {
    if z < 0.0 { AZURE } else { GOLD }
}

impl Shader for Zeta {
    fn tick(&mut self, stage: &Stage) {
        if stage.spell != Spell::Idle {
            self.height += CREEP * TICK_SECS + CLIMB * f64::from(stage.fresh());
        }
    }

    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let (field, sparks) = survey(self.height);
        let grey = palette.grey(0.5);
        let hot = palette.legible(WHITE);
        canvas.backdrop = (0..BACKDROP)
            .map(|column| {
                let z = field[column];
                let tint = hue(z).blend(palette.bg, 0.3 * (z.abs() / 2.5).tanh());
                WHITE.blend(tint, 0.3 * sparks[column])
            })
            .collect();
        canvas.letters = stage.letters(|i, _| {
            let column = (i + LEAD).min(BACKDROP - 1);
            let (z, spark) = (field[column], sparks[column]);
            let ink = palette
                .legible(hue(z))
                .blend(grey, 0.25 + 0.75 * (z.abs() / 2.0).tanh());
            Ink::default().fg(hot.blend(ink, spark)).bold(spark > 0.5)
        });
        canvas.mark = vec![
            Ink::of('ζ')
                .fg(hot.blend(palette.legible(hue(field[0])), sparks[0]))
                .bold(sparks[0] > 0.5),
        ];
    }

    fn bullet(&self, _stage: &Stage, palette: Palette) -> Ink {
        Ink::of('ζ').fg(palette.legible(hue(hardy(self.height))))
    }
}
