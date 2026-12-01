//! Belousov: a Belousov-Zhabotinsky excitable chemical reactor. A six-by-four braille petri dish
//! spins a self-sustaining spiral rotor coupled to a one-dimensional reagent line across the
//! caption and backdrop, where quanta nucleate counter-propagating wavefronts that collide and
//! annihilate.

use unicode_width::UnicodeWidthStr;

use super::GEMINI;
use crate::Spell;
use crate::kit::{CYAN, Rng, VIOLET, WHITE, real, smooth};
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
/// Columns of the one-dimensional excitable reagent line.
const LINE: usize = 56;
/// Refractory ticks before an excited cell returns to rest (0 = rest, 1 = excited, 2..=6 = cool).
const REFRACT: u8 = 6;

const EXCITED: Rgb = Rgb(92.0, 245.0, 255.0);
const FERROIN: Rgb = Rgb(238.0, 66.0, 118.0);
const REDOX_VIOLET: Rgb = Rgb(148.0, 78.0, 226.0);
const INDIGO: Rgb = Rgb(26.0, 20.0, 64.0);

/// Unicode Braille dot masks for a 2x4 cell, indexed by row then column.
const BRAILLE_DOTS: [[u8; 2]; 4] = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];

fn braille(bits: u8) -> char {
    char::from_u32(0x2800 | u32::from(bits)).unwrap_or('⠀')
}

struct Belousov {
    rng: Rng,
    dish: [u8; DISH_W * DISH_H],
    line: [u8; LINE],
    accum: f64,
}

impl Belousov {
    fn new(seed: u64) -> Self {
        let mut reactor = Self {
            rng: Rng::new(seed),
            dish: [0; DISH_W * DISH_H],
            line: [0; LINE],
            accum: 0.0,
        };
        reactor.seed_spiral();
        reactor
    }

    /// Seeds an asymmetric broken wavefront in the 6x4 dish so a self-sustaining spiral forms.
    fn seed_spiral(&mut self) {
        self.dish = [0; DISH_W * DISH_H];
        self.dish[DISH_W + 2] = 1;
        self.dish[DISH_W + 3] = 1;
        self.dish[2 * DISH_W + 2] = 2;
        self.dish[2 * DISH_W + 3] = 2;
        self.dish[2 * DISH_W + 1] = 3;
        self.dish[3 * DISH_W + 2] = 3;
    }

    fn step_dish(&mut self) {
        let mut next = [0_u8; DISH_W * DISH_H];
        let mut active = false;
        for y in 0..DISH_H {
            for x in 0..DISH_W {
                let idx = y * DISH_W + x;
                let state = self.dish[idx];
                if state > 0 {
                    next[idx] = (state + 1) % (REFRACT + 1);
                    active = true;
                } else {
                    let excited = (x > 0 && self.dish[idx - 1] == 1)
                        || (x + 1 < DISH_W && self.dish[idx + 1] == 1)
                        || (y > 0 && self.dish[idx - DISH_W] == 1)
                        || (y + 1 < DISH_H && self.dish[idx + DISH_W] == 1);
                    if excited {
                        next[idx] = 1;
                        active = true;
                    }
                }
            }
        }
        self.dish = next;
        if !active {
            self.seed_spiral();
        }
    }

    fn step_line(&mut self, stage: &Stage) {
        let mut next = [0_u8; LINE];
        for (i, slot) in next.iter_mut().enumerate() {
            let state = self.line[i];
            if state > 0 {
                *slot = (state + 1) % (REFRACT + 1);
            } else {
                let left = i > 0 && self.line[i - 1] == 1;
                let right = i + 1 < LINE && self.line[i + 1] == 1;
                if left || right {
                    *slot = 1;
                }
            }
        }
        // Couple the petri dish's right rim into column 0 of the reagent line.
        if next[0] == 0 && (self.dish[DISH_W + 5] == 1 || self.dish[2 * DISH_W + 5] == 1) {
            next[0] = 1;
        }
        let span: usize = stage
            .caption
            .iter()
            .map(UnicodeWidthStr::width)
            .sum::<usize>()
            .clamp(4, LINE - 2);
        if stage.busy() {
            let odds = 0.14 + (stage.flow(0.4) / 360.0).min(0.24);
            if self.rng.chance(odds) {
                let idx = 2 + self.rng.below((span - 2).max(1));
                if next[idx] == 0 {
                    next[idx] = 1;
                }
            }
        } else if stage.spell == Spell::Wait && self.rng.chance(0.03) && next[0] == 0 {
            next[0] = 1;
        }
        self.line = next;
    }
}

impl Shader for Belousov {
    fn tick(&mut self, stage: &Stage) {
        let hz = if stage.busy() {
            5.5 + (stage.flow(0.5) / 22.0).min(6.5)
        } else if stage.spell == Spell::Wait {
            2.2
        } else {
            // Shimmer time already runs at 1/4x at rest.
            2.4
        };
        self.accum += hz * TICK_SECS;
        while self.accum >= 1.0 {
            self.accum -= 1.0;
            self.step_dish();
            self.step_line(stage);
        }
    }

    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let excited = palette.legible(EXCITED);
        let hot = palette.legible(WHITE);
        let ferroin = palette.legible(FERROIN);
        let violet = palette.legible(REDOX_VIOLET);
        let rest_grey = palette.grey(0.72);

        let indicator = |state: u8| match state {
            1 => hot.blend(excited, 0.45),
            2 => excited,
            3 => ferroin,
            4 => violet.blend(ferroin, 0.5),
            5 => violet,
            6 => violet.blend(INDIGO, 0.45),
            _ => rest_grey,
        };

        // Three-cell 6x4 Braille petri dish showing the spinning 2D spiral rotor.
        canvas.mark = (0..3)
            .map(|cell| {
                let (mut bits, mut has_ex, mut has_ref) = (0_u8, false, false);
                for (y, row_dots) in BRAILLE_DOTS.iter().enumerate() {
                    for (dx, &mask) in row_dots.iter().enumerate() {
                        let s = self.dish[y * DISH_W + 2 * cell + dx];
                        if s == 1 || s == 2 {
                            bits |= mask;
                        }
                        has_ex |= s == 1;
                        has_ref |= s == 2 || s == 3;
                    }
                }
                let fg = if has_ex {
                    excited
                } else if has_ref {
                    ferroin
                } else {
                    violet
                };
                Ink::of(braille(bits)).fg(fg).bold(has_ex)
            })
            .collect();

        let mut col = 0_usize;
        canvas.letters = stage.letters(|_, letter| {
            let state = self.line[col.min(LINE - 1)];
            col += letter.width();
            let ink = Ink::default().fg(indicator(state)).bold(state == 1);
            match state {
                1 => ink.underline(excited),
                3 => ink.underline(ferroin.blend(palette.bg, 0.65)),
                _ => ink,
            }
        });

        let span = (col + 10).clamp(18, LINE).min(BACKDROP);
        let dark = palette.bg.luma() < 0.5;
        canvas.backdrop = (0..span)
            .map(|c| {
                // Keep the three-cell Braille petri dish and separator crisp against the terminal bg.
                if c < 4 {
                    return palette.bg;
                }
                let state = self.line[(c - 4).min(LINE - 1)];
                let fade = smooth(real(span), real(span.saturating_sub(6)), real(c));
                let (tone, alpha) = match state {
                    1 => (excited, if dark { 0.20 } else { 0.13 }),
                    2 => (ferroin, if dark { 0.17 } else { 0.11 }),
                    3 => (violet, if dark { 0.13 } else { 0.08 }),
                    4..=6 => (INDIGO, if dark { 0.10 } else { 0.04 }),
                    _ => (INDIGO, if dark { 0.07 } else { 0.02 }),
                };
                tone.blend(palette.bg, alpha * fade)
            })
            .collect();
    }

    fn bullet(&self, _stage: &Stage, palette: Palette) -> Ink {
        let state = self.dish[DISH_W + 3];
        let fg = match state {
            1 => palette.legible(CYAN),
            2 | 3 => palette.legible(FERROIN),
            _ => palette.legible(VIOLET),
        };
        Ink::of(if state == 1 { '◉' } else { '●' })
            .fg(fg)
            .bold(state == 1)
    }
}
