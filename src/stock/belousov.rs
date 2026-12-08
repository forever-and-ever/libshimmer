//! Belousov: a Belousov-Zhabotinsky reaction. In the mark a spiral wave turns in a dish of braille
//! dots, six by four, now and then stumbling, dying and starting the other way round. Its turns
//! set off waves in the line of reagent under the caption, which run to the far end and out past
//! it. The line is an excitable medium in Barkley's model: a wave is a sharp front of oxidation
//! with a slow recovery behind it, it cannot enter ground that is still recovering, and two that
//! meet annihilate. Work quickens the whole reaction and strikes sparks along the line, each of
//! which sends a front both ways. The catalyst is ferroin, red at rest and blue oxidized, and the
//! colors are its.

use unicode_width::UnicodeWidthStr;

use super::GEMINI;
use crate::Spell;
use crate::kit::{Rng, WHITE, ramp, real, smooth};
use crate::paint::{BACKDROP, Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Belousov",
    blurb: "chemical waves collide and vanish",
    credit: GEMINI,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Belousov::new(seed)),
};

const DISH_W: usize = 6;
const DISH_H: usize = 4;
const DISH: usize = DISH_W * DISH_H;
/// The dish's cells beside the line.
const RIM: [usize; 2] = [2 * DISH_W - 1, 3 * DISH_W - 1];
/// Columns of the mark and the space after it, which the line starts beyond.
const LEAD: usize = DISH_W / 2 + 1;
/// The phase from which a dish cell comes back to rest, the odds that one takes a phase less or
/// more to, and the odds a step that a stray spark lights a cell.
const REFRACT: u8 = 6;
const WOBBLE: f64 = 0.2;
const STRAY: f64 = 0.01;

/// Grid points of the line to a column, the columns it runs on past the caption, and its steps to
/// a tick.
const GRAIN: usize = 8;
const EXIT: usize = 10;
const STEPS: usize = 8;
/// Barkley's medium, with activator u and catalyst v: u̇ = u(1 − u)(u − (v + SILL)/GATE)/SNAP +
/// SEEP·u″, and v̇ = u − v. Lengths are columns, and BEAT of its time passes in a step of the
/// dish: the spiral then turns too fast for the line to follow, which takes every other wave.
const GATE: f64 = 0.5;
const SILL: f64 = 0.02;
const SNAP: f64 = 0.02;
const SEEP: f64 = 0.55;
const BEAT: f64 = 0.25;
/// Sparks a second that brisk work strikes, and the most times over that harder work does.
const SPARKS: f64 = 0.25;
const FERVOR: f64 = 3.0;

/// The catalyst oxidized, half recovered, and reduced.
const FERRIIN: Rgb = Rgb(104.0, 164.0, 255.0);
const DUSK: Rgb = Rgb(132.0, 100.0, 214.0);
const FERROIN: Rgb = Rgb(206.0, 96.0, 72.0);

/// Unicode Braille dot masks for a 2x4 cell, indexed by row then column.
const BRAILLE_DOTS: [[u8; 2]; 4] = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];

fn braille(bits: u8) -> char {
    char::from_u32(0x2800 | u32::from(bits)).unwrap_or('⠀')
}

struct Belousov {
    rng: Rng,
    /// Each dish cell's phase, 0 at rest and 1 excited, and the phase from which it comes back to
    /// rest.
    phase: [u8; DISH],
    span: [u8; DISH],
    /// Dish steps owed.
    owed: f64,
    /// The line's activator and catalyst at each grid point.
    u: Vec<f64>,
    v: Vec<f64>,
}

impl Belousov {
    fn new(seed: u64) -> Self {
        let mut reactor = Self {
            rng: Rng::new(seed),
            phase: [0; DISH],
            span: [REFRACT; DISH],
            owed: 0.0,
            u: Vec::new(),
            v: Vec::new(),
        };
        reactor.seed(false);
        reactor
    }

    /// Sets a broken wavefront in the dish, which curls into a spiral; `mirrored`, it turns the
    /// other way.
    fn seed(&mut self, mirrored: bool) {
        self.phase = [0; DISH];
        for (x, y, phase) in [
            (2, 1, 1),
            (3, 1, 1),
            (2, 2, 2),
            (3, 2, 2),
            (1, 2, 3),
            (2, 3, 3),
        ] {
            let x = if mirrored { DISH_W - 1 - x } else { x };
            self.phase[y * DISH_W + x] = phase;
        }
    }

    /// Lights dish cell `i`, to recover in its own time.
    fn light(&mut self, i: usize) {
        self.phase[i] = 1;
        self.span[i] = if self.rng.chance(WOBBLE) {
            REFRACT - 1 + 2 * u8::from(self.rng.chance(0.5))
        } else {
            REFRACT
        };
    }

    /// Steps the dish: a lit cell recovers, a resting one beside a lit one lights, and a dish with
    /// no cell lit, where nothing more can happen, is seeded anew. Whether the wave has reached
    /// the rim.
    fn turn(&mut self) -> bool {
        let was = self.phase;
        for i in 0..DISH {
            let x = i % DISH_W;
            if was[i] > 0 {
                self.phase[i] = if was[i] < self.span[i] { was[i] + 1 } else { 0 };
            } else if (x > 0 && was[i - 1] == 1)
                || (x + 1 < DISH_W && was[i + 1] == 1)
                || (i >= DISH_W && was[i - DISH_W] == 1)
                || (i + DISH_W < DISH && was[i + DISH_W] == 1)
            {
                self.light(i);
            }
        }
        if self.rng.chance(STRAY) {
            self.spark();
        }
        if !self.phase.contains(&1) {
            let mirrored = self.rng.chance(0.5);
            self.seed(mirrored);
        }
        RIM.iter().any(|&i| self.phase[i] == 1)
    }

    /// A spark lands in the dish.
    fn spark(&mut self) {
        let i = self.rng.below(DISH);
        if self.phase[i] == 0 {
            self.light(i);
        }
    }

    /// Excites `column` of the line.
    fn strike(&mut self, column: usize) {
        let points = column * GRAIN..(column + 1) * GRAIN;
        if let Some(points) = self.u.get_mut(points) {
            points.fill(1.0);
        }
    }

    /// Steps the line by `dt` of its time, by Barkley's scheme, which holds u in [0, 1] at any
    /// step.
    fn react(&mut self, dt: f64) {
        let snap = dt / SNAP;
        let seep = SEEP * dt * real(GRAIN * GRAIN);
        let mut left = self.u.first().copied().unwrap_or(0.0);
        for i in 0..self.u.len() {
            let (u, v) = (self.u[i], self.v[i]);
            let right = self.u.get(i + 1).copied().unwrap_or(u);
            let push = snap * (u - (v + SILL) / GATE);
            let fired = if push <= 0.0 {
                u / (1.0 - (1.0 - u) * push)
            } else {
                (u + u * push) / (1.0 + u * push)
            };
            self.v[i] = v + dt * (u - v);
            self.u[i] = (fired + seep * (left - 2.0 * u + right)).clamp(0.0, 1.0);
            left = u;
        }
    }

    /// Column `c` of the line: how sharply a front stands in it, and how far its catalyst is
    /// oxidized, each out of 1.
    fn column(&self, c: usize) -> (f64, f64) {
        let points = c * GRAIN..(c + 1) * GRAIN;
        let front = self
            .u
            .get(points.clone())
            .map_or(0.0, |u| u.iter().copied().fold(0.0, f64::max));
        let oxidized = self
            .v
            .get(points)
            .map_or(0.0, |v| v.iter().sum::<f64>() / real(GRAIN));
        let oxidized = (oxidized / (GATE - SILL)).min(1.0);
        (front * (1.0 - oxidized), oxidized)
    }
}

/// The columns of the caption.
fn width(stage: &Stage) -> usize {
    stage.caption.iter().map(UnicodeWidthStr::width).sum()
}

impl Shader for Belousov {
    fn tick(&mut self, stage: &Stage) {
        let width = width(stage);
        let columns = (width + EXIT).min(BACKDROP - LEAD);
        self.u.resize(columns * GRAIN, 0.0);
        self.v.resize(columns * GRAIN, 0.0);
        let hz = if stage.busy() {
            5.5 + (stage.flow(0.5) / 22.0).min(6.5)
        } else if stage.spell == Spell::Wait {
            2.2
        } else {
            // Shimmer time already runs at 1/4x at rest.
            2.4
        };
        let turned = hz * TICK_SECS;
        self.owed += turned;
        while self.owed >= 1.0 {
            self.owed -= 1.0;
            if self.turn() {
                self.strike(0);
            }
        }
        let sparks = SPARKS * (stage.flow(0.5) / 100.0).min(FERVOR);
        if stage.busy() && self.rng.chance(sparks * TICK_SECS) {
            // one spark in six lands in the dish
            match self.rng.below(6 * width.max(1)) {
                column if column < 5 * width => self.strike(column / 5),
                _ => self.spark(),
            }
        }
        for _ in 0..STEPS {
            self.react(turned * BEAT / real(STEPS));
        }
    }

    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let hot = palette.legible(WHITE);
        let (ferriin, dusk) = (palette.legible(FERRIIN), palette.legible(DUSK));
        let grey = palette.grey(if stage.busy() { 0.62 } else { 0.5 });
        // at rest the reduced catalyst lends the letters a little of its red
        let rest = if stage.spell == Spell::Idle {
            grey
        } else {
            palette.legible(FERROIN).blend(grey, 0.16)
        };
        let ink = |c: usize| {
            let (front, oxidized) = self.column(c);
            let tint = ramp(&[rest, dusk, ferriin], oxidized.powf(0.8));
            Ink::default().fg(hot.blend(tint, front)).bold(front > 0.5)
        };

        // the dish: three cells of braille, lit where the wave is excited or lately was
        canvas.mark = (0..DISH_W / 2)
            .map(|cell| {
                let (mut bits, mut crest, mut wake) = (0_u8, false, false);
                for (y, row) in BRAILLE_DOTS.iter().enumerate() {
                    for (dx, &mask) in row.iter().enumerate() {
                        let phase = self.phase[y * DISH_W + 2 * cell + dx];
                        if phase == 1 || phase == 2 {
                            bits |= mask;
                        }
                        crest |= phase == 1;
                        wake |= phase == 2 || phase == 3;
                    }
                }
                let fg = if crest {
                    hot
                } else if wake {
                    ferriin
                } else {
                    dusk
                };
                Ink::of(braille(bits)).fg(fg).bold(crest)
            })
            .collect();

        let mut column = 0_usize;
        canvas.letters = stage.letters(|_, letter| {
            let ink = ink(column);
            column += letter.width();
            ink
        });

        // the reagent glows under the whole line where it is oxidized, and thins out past the
        // caption
        let span = (LEAD + self.u.len() / GRAIN).min(BACKDROP);
        let depth = if palette.bg.luma() < 0.5 { 0.22 } else { 0.14 };
        canvas.backdrop = (0..span)
            .map(|c| {
                let Some(c) = c.checked_sub(LEAD) else {
                    return palette.bg;
                };
                let (front, oxidized) = self.column(c);
                let thin = smooth(real(span), real(span.saturating_sub(EXIT)), real(LEAD + c));
                let tone = ramp(&[DUSK, FERRIIN], oxidized);
                tone.blend(palette.bg, depth * (oxidized + 0.5 * front).min(1.0) * thin)
            })
            .collect();
    }

    fn bullet(&self, _stage: &Stage, palette: Palette) -> Ink {
        let phase = self.phase[DISH_W + 3];
        let fg = match phase {
            1 => palette.legible(WHITE),
            2 | 3 => palette.legible(FERRIIN),
            _ => palette.legible(DUSK),
        };
        Ink::of(if phase == 1 { '◉' } else { '●' })
            .fg(fg)
            .bold(phase == 1)
    }
}
