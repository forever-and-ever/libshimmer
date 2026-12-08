//! Orrery: four brass-and-enamel planets orbit a central sun in a four-cell octant plane and
//! project their transits across the caption ecliptic. Work drives the clockwork crank, waiting
//! coasts into sidereal drift, and whenever the planets align in syzygy a golden corona sweeps
//! the line. The clockwork carries one thing more, on a far longer period: a comet, which falls in
//! from past the caption's end, rounds the sun and goes back out, its tail always away from the
//! sun, so that it trails on the way in and leads on the way out.

use std::f64::consts::TAU;

use unicode_width::UnicodeWidthStr;

use super::GEMINI;
use crate::Spell;
use crate::kit::{OCTANTS, Rng, WHITE, bump, glow, lag, real, smooth};
use crate::paint::{BACKDROP, Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Orrery",
    blurb: "clockwork planets sweep into syzygy",
    credit: GEMINI,
    needs: Glyphs::OCTANTS,
    listens: false,
    summon: |seed| Box::new(Orrery::new(seed)),
};

const SUN_GOLD: Rgb = Rgb(255.0, 224.0, 96.0);
const BRASS: Rgb = Rgb(178.0, 148.0, 86.0);
const COMA: Rgb = Rgb(190.0, 232.0, 255.0);
/// Orrery seconds between the comet's perihelia, and the orrery seconds of its fall from past
/// the caption's end to the sun.
const COMET: f64 = 900.0;
const FALL: f64 = 12.0;

struct Planet {
    /// Semi-major orbital radius in octant pixels (half-width of the 8-pixel plane is 3.7).
    radius: f64,
    /// Angular speed in radians per orrery second.
    speed: f64,
    color: Rgb,
}

const PLANETS: [Planet; 4] = [
    Planet {
        radius: 1.35,
        speed: 2.55,
        color: Rgb(255.0, 206.0, 92.0), // Mercury-gold
    },
    Planet {
        radius: 2.15,
        speed: 1.18,
        color: Rgb(76.0, 214.0, 255.0), // Terra-cyan
    },
    Planet {
        radius: 2.95,
        speed: 0.62,
        color: Rgb(246.0, 112.0, 74.0), // Mars-rust
    },
    Planet {
        radius: 3.65,
        speed: 0.31,
        color: Rgb(186.0, 134.0, 255.0), // Saturn-violet
    },
];

struct Orrery {
    angles: [f64; PLANETS.len()],
    corona: f64,
    /// Orrery seconds the clockwork has run, and those at which the comet next rounds the sun.
    clock: f64,
    perihelion: f64,
}

impl Orrery {
    fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let mut angles = [0.0; PLANETS.len()];
        for (i, angle) in angles.iter_mut().enumerate() {
            *angle = rng.unit() * TAU + real(i) * 0.8;
        }
        Self {
            angles,
            corona: 0.0,
            clock: 0.0,
            perihelion: COMET * (0.25 + 0.75 * rng.unit()),
        }
    }
}

impl Shader for Orrery {
    fn tick(&mut self, stage: &Stage) {
        let crank = if stage.busy() {
            1.0 + (stage.flow(0.6) / 75.0).min(2.2)
        } else if stage.spell == Spell::Wait {
            0.22
        } else {
            // Shimmer time already runs at 1/4x at rest; keep a gentle sidereal coast.
            0.45
        };

        self.clock += crank * TICK_SECS;
        if self.clock > self.perihelion + FALL {
            self.perihelion += COMET;
        }
        let (mut cx, mut cy) = (0.0, 0.0);
        for (angle, planet) in self.angles.iter_mut().zip(&PLANETS) {
            *angle = (*angle + planet.speed * crank * TICK_SECS).rem_euclid(TAU);
            cx += angle.cos();
            cy += angle.sin();
        }
        // Kuramoto order parameter approaches 1.0 as planets align in syzygy.
        let order = cx.hypot(cy) / real(PLANETS.len());
        let syzygy = smooth(0.76, 0.96, order);
        self.corona = lag(self.corona, syzygy, 0.24);
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Octant pixel coordinates are clamped into 0..=7 and 0..=3 before indexing the 8x4 plane."
    )]
    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let sun = palette.legible(SUN_GOLD);
        let hot = palette.legible(WHITE);
        let brass = palette.legible(BRASS);

        // Four-cell (8x4) foreshortened Keplerian orbital plane.
        let mut bits = [0_usize; 4];
        let mut colors = [None; 4];
        let mut plot = |px: usize, py: usize, color: Rgb| {
            let cell = px / 2;
            bits[cell] |= 1 << (2 * py + (px % 2));
            colors[cell] = Some(color);
        };
        for py in 1..=2 {
            for px in 3..=4 {
                plot(px, py, sun);
            }
        }
        let mut order = [0, 1, 2, 3];
        order.sort_by(|&a, &b| self.angles[a].sin().total_cmp(&self.angles[b].sin()));
        for idx in order {
            let planet = &PLANETS[idx];
            let th = self.angles[idx];
            let px = (3.5 + planet.radius * th.cos()).round().clamp(0.0, 7.0) as usize;
            let py = (1.5 + 0.48 * planet.radius * th.sin())
                .round()
                .clamp(0.0, 3.0) as usize;
            plot(px, py, palette.legible(planet.color));
        }

        canvas.mark = (0..4)
            .map(|c| {
                let tone = colors[c].unwrap_or(brass);
                let fg = if self.corona > 0.5 {
                    hot.blend(tone, self.corona * 0.6)
                } else {
                    tone
                };
                Ink::of(OCTANTS[bits[c]])
                    .fg(fg)
                    .bold(self.corona > 0.55 || c == 1 || c == 2)
            })
            .collect();

        // Project planetary longitudes along visual columns of the caption ecliptic.
        let total_cols: usize = stage.caption.iter().map(UnicodeWidthStr::width).sum();
        let ecliptic = real(total_cols.saturating_sub(1).max(1));
        let base = palette.grey(0.76);
        // the comet's distance from the sun, out of 1 at the caption's end: near the sun it falls
        // as a parabola does
        let comet = Some((self.clock - self.perihelion).abs() / FALL)
            .filter(|&fall| fall < 1.0)
            .map(|fall| fall.powf(2.0 / 3.0));
        let coma = palette.legible(COMA);
        // how brightly the comet's head and its tail show `past` columns beyond the head: the
        // nearer the sun, the longer the tail it blows away from it
        let streak = |distance: f64, past: f64| {
            let length = 2.5 + 9.0 * (1.0 - distance);
            let tail = if past > 0.0 {
                (-2.5 * past / length).exp() * smooth(length, 0.5 * length, past)
            } else {
                0.0
            };
            (bump(past, 0.8), tail)
        };
        let mut col_x = 0.0;
        canvas.letters = stage.letters(|_, letter| {
            let w_cols = real(letter.width());
            let center = col_x + 0.5 * (w_cols - 1.0).max(0.0);
            col_x += w_cols;

            let (mut fg, mut bold, mut ul, mut best_w) = (base, false, None, 0.0);
            for (&th, planet) in self.angles.iter().zip(&PLANETS) {
                let target = (0.5 + 0.46 * th.cos()) * ecliptic;
                let front = th.sin() >= 0.0;
                let weight = bump(center - target, if front { 2.1 } else { 1.5 })
                    * if front { 1.0 } else { 0.45 };
                if weight > best_w {
                    best_w = weight;
                    let p_col = palette.legible(planet.color);
                    fg = p_col.blend(base, (weight * 0.92).clamp(0.0, 1.0));
                    bold = front && weight > 0.62;
                    ul = (front && weight > 0.42).then_some(p_col);
                }
            }
            if let Some(distance) = comet {
                let (head, tail) = streak(distance, center - (distance * (ecliptic + 4.0) - 1.0));
                fg = hot.blend(coma.blend(fg, 0.85 * tail), head);
                bold |= head > 0.5;
            }
            if self.corona > 0.08 {
                fg = hot
                    .blend(sun, 0.5)
                    .blend(fg, (self.corona * 0.78).clamp(0.0, 1.0));
                if self.corona > 0.52 {
                    bold = true;
                    ul = Some(sun);
                }
            }
            let ink = Ink::default().fg(fg).bold(bold);
            match ul {
                Some(color) => ink.underline(color),
                None => ink,
            }
        });

        // Subtle zodiacal haze around the sun mark and a restrained coronal sweep during syzygy.
        let span = (total_cols + 10).clamp(16, 44).min(BACKDROP);
        let dark = palette.bg.luma() < 0.5;
        let haze = Rgb(188.0, 138.0, 44.0);
        canvas.backdrop = (0..span)
            .map(|c| {
                let x = real(c);
                let fade = smooth(real(span), real(span.saturating_sub(6)), x);
                let sun_glow = glow(x - 1.5, 4.0) * 0.11;
                let flash = self.corona * (0.14 + 0.08 * (x * 0.35 - stage.t * 5.0).sin());
                let alpha = (if dark { sun_glow + flash } else { flash * 0.5 }) * fade;
                let sky = haze.blend(palette.bg, alpha.clamp(0.0, 0.22));
                // the caption begins past the mark's four cells and its blank
                let (head, tail) = comet.map_or((0.0, 0.0), |distance| {
                    streak(distance, x - 5.0 - (distance * (ecliptic + 4.0) - 1.0))
                });
                coma.blend(sky, (0.5 * head + 0.3 * tail) * fade)
            })
            .collect();
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "The bullet's orbital y pixel is clamped into 0..=3."
    )]
    fn bullet(&self, _stage: &Stage, palette: Palette) -> Ink {
        let th = self.angles[0];
        let px = usize::from(th.cos() >= 0.0);
        let py = (1.5 + 1.3 * th.sin()).round().clamp(0.0, 3.0) as usize;
        let bits = (1 << 2) | (1 << 5) | (1 << (2 * py + px));
        let fg = if self.corona > 0.4 {
            palette.legible(WHITE)
        } else {
            palette.legible(PLANETS[0].color)
        };
        Ink::of(OCTANTS[bits]).fg(fg).bold(self.corona > 0.4)
    }
}
