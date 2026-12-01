//! Mandelbrot: a line through a Misiurewicz point of the Mandelbrot set, zoomed without end. At
//! such a point the set is self-similar: magnify by the modulus of the point's multiplier, turn by
//! its argument, and the same picture returns. So the line turns as the zoom deepens, the zoom
//! wraps where the picture repeats, and bands of escape time pour out of the caption's middle
//! forever, at the pace of the work. Columns the orbit never leaves are the set itself, in white.

use super::FABLE;
use crate::Spell;
use crate::kit::{WHITE, cell, frac, hash, lag, real};
use crate::paint::{BACKDROP, Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Mandelbrot",
    blurb: "a zoom that never reaches the coast",
    credit: FABLE,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Mandelbrot::new(seed)),
};

type Complex = (f64, f64);

fn add(a: Complex, b: Complex) -> Complex {
    (a.0 + b.0, a.1 + b.1)
}

fn sub(a: Complex, b: Complex) -> Complex {
    (a.0 - b.0, a.1 - b.1)
}

fn mul(a: Complex, b: Complex) -> Complex {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

fn div(a: Complex, b: Complex) -> Complex {
    let norm = b.0 * b.0 + b.1 * b.1;
    let (re, im) = mul(a, (b.0, -b.1));
    (re / norm, im / norm)
}

/// A Misiurewicz point near `near`: its critical orbit lands, after `pre` steps, on a cycle of
/// `period`.
struct Anchor {
    near: Complex,
    pre: usize,
    period: usize,
}

/// The tip of a filament at i, the hub of three arms, and the eye of a spiral above seahorse valley.
const ANCHORS: [Anchor; 3] = [
    Anchor {
        near: (0.0, 1.0),
        pre: 2,
        period: 2,
    },
    Anchor {
        near: (-0.101_096_363_845_622, 0.956_286_510_809_142),
        pre: 4,
        period: 1,
    },
    Anchor {
        near: (-0.708_490_620_242_924, 0.308_536_586_931_476),
        pre: 10,
        period: 2,
    },
];

/// The width of a column at the shallow end of the zoom, small enough that the set is
/// self-similar to within what a column can show.
const FIELD: f64 = 2e-5;
/// The colors the bands of escape time cycle through: night, sea, foam, sand, earth.
const BANDS: [Rgb; 5] = [
    Rgb(0.0, 7.0, 100.0),
    Rgb(32.0, 107.0, 203.0),
    Rgb(237.0, 255.0, 255.0),
    Rgb(255.0, 170.0, 0.0),
    Rgb(60.0, 20.0, 10.0),
];
/// The most steps an orbit is followed, and the modulus squared past which it has escaped.
const PATIENCE: usize = 600;
const ESCAPED: f64 = 1e6;

impl Anchor {
    /// The point itself, by Newton's method on the equation that the orbit lands, and the
    /// multiplier of the cycle it lands on.
    fn settle(&self) -> (Complex, Complex) {
        let step = |z: Complex, c: Complex| add(mul(z, z), c);
        let mut c = self.near;
        for _ in 0..40 {
            let (mut z, mut slope) = ((0.0, 0.0), (0.0, 0.0));
            let mut landed = (z, slope);
            for k in 0..self.pre + self.period {
                if k == self.pre {
                    landed = (z, slope);
                }
                slope = add(mul((2.0, 0.0), mul(z, slope)), (1.0, 0.0));
                z = step(z, c);
            }
            c = sub(c, div(sub(z, landed.0), sub(slope, landed.1)));
        }
        let mut z = (0..self.pre).fold((0.0, 0.0), |z, _| step(z, c));
        let mut multiplier = (1.0, 0.0);
        for _ in 0..self.period {
            multiplier = mul(multiplier, (2.0 * z.0, 2.0 * z.1));
            z = step(z, c);
        }
        (c, multiplier)
    }
}

/// The steps the orbit of 0 under `c` takes to escape, smoothed to a real; none if it stays.
fn escape(c: Complex) -> Option<f64> {
    let mut z = (0.0, 0.0);
    for step in 0..PATIENCE {
        z = add(mul(z, z), c);
        let norm = z.0 * z.0 + z.1 * z.1;
        if norm > ESCAPED {
            return Some(real(step) + 1.0 - (norm.ln() / 2.0).log2());
        }
    }
    None
}

struct Mandelbrot {
    point: Complex,
    /// How much the picture magnifies before it repeats, as a logarithm; the angle it turns
    /// through meanwhile; and the steps of escape it gains.
    span: f64,
    twist: f64,
    period: f64,
    /// The line's heading at the shallow end, and the palette's phase.
    heading: f64,
    tint: f64,
    /// The zoom's depth within the span, and its pace.
    depth: f64,
    pace: f64,
}

impl Mandelbrot {
    fn new(seed: u64) -> Self {
        let seed = seed.cast_signed();
        let anchor = &ANCHORS[cell(3.0 * hash(seed.wrapping_add(2))).min(2)];
        let (point, multiplier) = anchor.settle();
        Self {
            point,
            span: multiplier.0.hypot(multiplier.1).ln(),
            twist: multiplier.1.atan2(multiplier.0),
            period: real(anchor.period),
            heading: std::f64::consts::TAU * hash(seed),
            tint: hash(seed.wrapping_add(1)),
            depth: 0.0,
            pace: 0.1,
        }
    }

    /// The escape time at `offset` columns from the middle, less what the depth has added: a
    /// number that the wrap of the zoom leaves unchanged.
    fn shade(&self, offset: f64) -> Option<f64> {
        let turn = self.heading - self.twist * self.depth / self.span;
        let reach = offset * FIELD * (-self.depth).exp();
        let c = add(self.point, (reach * turn.cos(), reach * turn.sin()));
        Some(escape(c)? - self.period * self.depth / self.span)
    }

    /// The band of escape time `shade`, around a cycle of colors.
    fn band(&self, shade: f64) -> Rgb {
        let x = real(BANDS.len()) * frac(self.tint + 0.11 * shade);
        let k = cell(x).min(BANDS.len() - 1);
        BANDS[(k + 1) % BANDS.len()].blend(BANDS[k], frac(x))
    }
}

impl Shader for Mandelbrot {
    fn tick(&mut self, stage: &Stage) {
        let work = stage.flow(/*window*/ 0.8) / 100.0;
        let pace = match stage.spell {
            Spell::Busy => 0.2 + 0.35 * work.min(1.0) + 0.2 * work.max(1.0).ln(),
            Spell::Wait => 0.08,
            Spell::Idle => 0.05,
        };
        self.pace = lag(self.pace, pace, 1.0);
        self.depth = (self.depth + TICK_SECS * self.pace).rem_euclid(self.span);
    }

    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        // the zoom's middle is the caption's, past the mark and its space
        let middle = 2.0 + real(stage.caption.len()) / 2.0;
        canvas.backdrop = (0..BACKDROP)
            .map(|column| match self.shade(real(column) + 0.5 - middle) {
                Some(shade) => self.band(shade).blend(palette.bg, 0.45),
                None => palette.bg,
            })
            .collect();
        canvas.letters = stage.letters(|i, _| match self.shade(real(i) + 2.5 - middle) {
            Some(shade) => Ink::default().fg(palette.legible(WHITE.blend(self.band(shade), 0.4))),
            None => Ink::default().fg(palette.legible(WHITE)).bold(true),
        });
        canvas.mark = vec![self.bullet(stage, palette)];
    }

    fn bullet(&self, _stage: &Stage, palette: Palette) -> Ink {
        let hue = self
            .shade(0.0)
            .map_or(WHITE, |shade| WHITE.blend(self.band(shade), 0.4));
        Ink::of('❖').fg(palette.legible(hue))
    }
}
