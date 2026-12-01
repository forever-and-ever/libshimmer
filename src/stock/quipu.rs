//! Quipu: four pendant cords tally the output in base four, a knot for every dozen quanta, and the
//! caption's letters hang beside them as cords of the same four dyes. Each knot tied plucks a cord
//! of its dye, the harder the higher its place, and the swing passes from cord to cord along the
//! caption, ripples widening, crossing and fading. A trickle of work plucks them one at a time; hard work
//! keeps the whole quipu swaying.

use super::DEEPSEEK;
use crate::kit::{CORAL, CYAN, Rng, SUN, VIOLET, WHITE};
use crate::paint::{Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Quipu",
    blurb: "four knotted cords tally the output",
    credit: DEEPSEEK,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Quipu::new(seed)),
};

const KNOTS: [char; 4] = ['┆', '┼', '╫', '※'];
/// The cords' dyes, the highest place first.
const CORDS: [Rgb; 4] = [SUN, CORAL, CYAN, VIOLET];
/// Quanta a knot tallies, and the most knots a tick ties.
const KNOT: u32 = 12;
const TIES: u32 = 6;
/// Seconds a fresh knot shows white.
const FRESH: f64 = 0.25;
/// A cord's swing: its pull back to rest and its neighbors' pull on it, each per second squared
/// for a unit of swing, and the share of its speed it loses a second.
const GRAVITY: f64 = 30.0;
const TENSION: f64 = 144.0;
const DRAG: f64 = 3.0;
/// The speed a units knot plucks a cord to, forward or back, and how many times harder each
/// higher place plucks.
const PLUCK: f64 = 14.0;
const HEFT: f64 = 1.5;

struct Quipu {
    rng: Rng,
    /// Knots tied so far, and quanta toward the next.
    tally: u64,
    owed: u32,
    /// When each place was last knotted, the units first.
    tied: [f64; 4],
    /// Each letter's cord: its swing and its speed.
    swing: Vec<f64>,
    speed: Vec<f64>,
}

impl Quipu {
    fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            tally: 0,
            owed: 0,
            tied: [f64::NEG_INFINITY; 4],
            swing: Vec::new(),
            speed: Vec::new(),
        }
    }

    /// Ties a knot at `t` and plucks one of the caption's cords of its place's dye.
    fn tie(&mut self, t: f64) {
        self.tally += 1;
        // the knot goes on the highest place that changed: every place below it came untied
        let place = usize::try_from(self.tally.trailing_zeros() / 2)
            .unwrap_or_default()
            .min(CORDS.len() - 1);
        self.tied[place] = t;
        let width = self.speed.len();
        let dye = CORDS.len() - 1 - place;
        let cord = if width > dye {
            dye + CORDS.len() * self.rng.below((width - dye).div_ceil(CORDS.len()))
        } else {
            self.rng.below(width)
        };
        let pluck = PLUCK * HEFT.powi(i32::try_from(place).unwrap_or_default());
        self.speed[cord] += if self.rng.chance(0.5) { pluck } else { -pluck };
    }
}

impl Shader for Quipu {
    fn tick(&mut self, stage: &Stage) {
        let width = stage.caption.len();
        self.swing.resize(width, 0.0);
        self.speed.resize(width, 0.0);
        if stage.busy() && width > 0 {
            self.owed = (self.owed + stage.fresh()).min(TIES * KNOT);
            while self.owed >= KNOT {
                self.owed -= KNOT;
                self.tie(stage.t);
            }
        }
        for i in 0..width {
            // an end cord has one neighbor
            let here = self.swing[i];
            let left = i.checked_sub(1).map_or(here, |left| self.swing[left]);
            let right = self.swing.get(i + 1).copied().unwrap_or(here);
            let pull = TENSION * (left + right - 2.0 * here) - GRAVITY * here;
            self.speed[i] += TICK_SECS * (pull - DRAG * self.speed[i]);
        }
        for (swing, speed) in self.swing.iter_mut().zip(&self.speed) {
            *swing = (*swing + TICK_SECS * speed).clamp(-3.0, 3.0);
        }
    }

    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let busy = stage.busy();
        let grey = palette.grey(/*alpha*/ 0.6);
        canvas.mark = CORDS
            .iter()
            .zip((0..CORDS.len()).rev())
            .map(|(&cord, place)| {
                let digit = usize::try_from(self.tally >> (2 * place) & 3).unwrap_or_default();
                let fresh = (1.0 - (stage.t - self.tied[place]) / FRESH).max(0.0);
                Ink::of(KNOTS[digit])
                    .fg(if busy { WHITE.blend(cord, fresh) } else { grey })
                    .bold(busy && digit > 0)
            })
            .collect();
        canvas.letters = stage.letters(|i, _| {
            let cord = CORDS[i % CORDS.len()];
            let swing = self.swing.get(i).copied().unwrap_or(0.0);
            // a cord catches the light as it swings forward
            let lit = swing.clamp(0.0, 1.0);
            let ink = Ink::default()
                .fg(cord.blend(if lit > 0.5 { WHITE } else { grey }, 0.3 + 0.55 * lit))
                .bold(lit > 0.55);
            if busy {
                ink.bg(cord.blend(palette.bg, 0.04 + 0.16 * lit + 0.05 * swing.abs().min(1.0)))
            } else {
                ink
            }
        });
    }

    fn bullet(&self, stage: &Stage, palette: Palette) -> Ink {
        Ink::of('┆')
            .fg(if stage.busy() {
                CORDS[usize::try_from(self.tally % 4).unwrap_or_default()]
            } else {
                palette.grey(/*alpha*/ 0.6)
            })
            .bold(stage.busy())
    }
}
