//! Palimpsest: vellum written on more than once. Each new caption is penned over the last, which
//! was scraped away but not quite: it stains the letters that now cover it and trails, faint, past
//! the end of a shorter line. Beneath every caption lies an older hand, a line of Archimedes. A
//! lamp passes along the vellum at the pace of the work, and under it the erased text fluoresces
//! and can be read. A letter that the new line shares with the old is underlined in gold.

use super::FABLE;
use crate::Spell;
use crate::kit::{GOLD, ICE, VIOLET, bump, cell, hash, real};
use crate::paint::{Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Palimpsest",
    blurb: "old captions ghost beneath the new",
    credit: FABLE,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Palimpsest::new(seed)),
};

/// "Give me a place to stand, and I will move the earth", as Pappus has Archimedes say it.
const UNDERTEXT: &str = "ΔΟΣ ΜΟΙ ΠΑ ΣΤΩ ΚΑΙ ΤΑΝ ΓΑΝ ΚΙΝΑΣΩ   ";
/// Cells of vellum past the caption, captions remembered, and the seconds that halve a memory.
const SPILL: usize = 14;
const LAYERS: usize = 3;
const MEMORY: f64 = 30.0;
/// The half-width of the lamp's pool, and the letters a second the quill writes.
const POOL: f64 = 5.0;
const QUILL: f64 = 28.0;
const SEPIA: Rgb = Rgb(168.0, 124.0, 78.0);
const VELLUM: Rgb = Rgb(240.0, 226.0, 196.0);

/// A scraped caption: a symbol a cell, blank where a letter was wider than one, and its age.
struct Ghost {
    text: Vec<char>,
    age: f64,
}

struct Palimpsest {
    /// Where in the undertext the vellum begins.
    offset: usize,
    undertext: Vec<char>,
    /// Scraped captions, the latest last, and the caption that covers them.
    ghosts: Vec<Ghost>,
    written: Vec<char>,
    seen: i64,
    /// The lamp's place along the vellum, which begins a pool's width before the first cell.
    lamp: f64,
}

impl Palimpsest {
    fn new(seed: u64) -> Self {
        let undertext: Vec<char> = UNDERTEXT.chars().collect();
        Self {
            offset: cell(hash(seed.cast_signed()) * real(undertext.len())),
            undertext,
            ghosts: Vec::new(),
            written: Vec::new(),
            seen: 0,
            lamp: 0.0,
        }
    }

    /// The erased symbol under `column`, and how much of it is left, from 0 to 1.
    fn under(&self, column: usize) -> (char, f64) {
        self.ghosts
            .iter()
            .rev()
            // the latest line to reach this far hides the older ones, its blanks too, so that
            // what shows through reads as one hand
            .find_map(|ghost| {
                let symbol = *ghost.text.get(column)?;
                Some((symbol, 0.9 * 0.5_f64.powf(ghost.age / MEMORY)))
            })
            .unwrap_or_else(|| {
                let symbol = self.undertext[(column + self.offset) % self.undertext.len()];
                (symbol, 0.6)
            })
    }

    /// How brightly the lamp lights `column`, from 0 to 1.
    fn lit(&self, column: usize) -> f64 {
        bump(real(column) + POOL - self.lamp, POOL)
    }
}

impl Shader for Palimpsest {
    fn tick(&mut self, stage: &Stage) {
        if stage.captions != self.seen {
            self.seen = stage.captions;
            let scraped = std::mem::replace(
                &mut self.written,
                stage
                    .caption
                    .iter()
                    .map(|letter| {
                        let mut symbols = letter.chars();
                        match (symbols.next(), symbols.next()) {
                            (Some(symbol), None) => symbol,
                            _ => ' ',
                        }
                    })
                    .collect(),
            );
            if !scraped.is_empty() {
                self.ghosts.push(Ghost {
                    text: scraped,
                    age: 0.0,
                });
                if self.ghosts.len() > LAYERS {
                    self.ghosts.remove(0);
                }
            }
        }
        for ghost in &mut self.ghosts {
            ghost.age += TICK_SECS;
        }
        let work = stage.flow(/*window*/ 0.8) / 100.0;
        let pace = match stage.spell {
            Spell::Busy => 3.0 + 5.0 * work.min(1.5),
            Spell::Wait => 1.5,
            Spell::Idle => 1.0,
        };
        let vellum = real(stage.caption.len() + 1 + SPILL) + 2.0 * POOL;
        self.lamp = (self.lamp + TICK_SECS * pace) % vellum;
    }

    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let glow = palette.legible(ICE);
        let pool = |lit: f64| VIOLET.blend(palette.bg, 0.22 * lit);
        canvas.letters = stage.letters(|i, letter| {
            let (old, left) = self.under(i);
            let lit = self.lit(i);
            // the quill reaches each letter in turn, and its ink dries from bright to matte
            let dry = stage.caption_t - real(i) / QUILL;
            let wet = (-dry / 1.2).exp();
            // under the lamp the new ink goes dull, and what it covers shows
            let ink = if dry < 0.0 {
                Ink::default().fg(palette.grey(0.22))
            } else {
                let matte = palette
                    .legible(VELLUM)
                    .blend(palette.grey(0.7), 0.55 + 0.45 * wet);
                Ink::default()
                    .fg(palette.grey(0.45).blend(matte, 0.6 * lit))
                    .bold(wet > 0.5)
            };
            if old == ' ' {
                return ink.bg(pool(lit));
            }
            let stain = SEPIA.blend(pool(lit), 0.2 * left);
            let ink = ink.bg(ICE.blend(stain, 0.45 * lit * left));
            let mut symbols = letter.chars();
            let kept = symbols.next().is_some_and(|symbol| {
                symbols.next().is_none() && symbol.eq_ignore_ascii_case(&old)
            });
            if kept {
                ink.underline(GOLD.blend(palette.bg, 0.4 + 0.6 * lit))
            } else {
                ink
            }
        });
        // a blank cell keeps the erased line from running into the caption
        let margin = stage.caption.len() + 1;
        canvas.tail = std::iter::once(Ink::default().bg(pool(self.lit(margin - 1))))
            .chain((0..SPILL).map(|k| {
                let column = margin + k;
                let (old, left) = self.under(column);
                let lit = self.lit(column);
                let faint = SEPIA.blend(palette.bg, 0.16 * left);
                Ink::of(old)
                    .fg(glow.blend(faint, lit * left.sqrt()))
                    .bg(pool(lit))
            }))
            .collect();
        canvas.mark = vec![self.bullet(stage, palette)];
    }

    fn bullet(&self, _stage: &Stage, palette: Palette) -> Ink {
        Ink::of('¶').fg(palette.legible(VELLUM).blend(palette.grey(0.5), 0.6))
    }
}
