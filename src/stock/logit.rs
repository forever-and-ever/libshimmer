//! Logit: the caption as a language model emits it, one token at a time. The mark is the next
//! token's distribution: a few candidates jostle, the work cools them, and one takes all; its token
//! lands on the caption as a chip of its own color and the next draw begins. A finished line is
//! stale context, paler under the pass that writes over it.

use super::FABLE;
use crate::Spell;
use crate::kit::{BARS, cell, hash, hsl, lag, noise, real, salt};
use crate::paint::{Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Logit",
    blurb: "a distribution collapses to a token",
    credit: FABLE,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Logit::new(seed)),
};

/// Quanta that draw one token, seconds a finished line holds, and the candidates the mark shows.
const COST: f64 = 45.0;
const HOLD: f64 = 1.2;
const CANDIDATES: usize = 4;

struct Logit {
    seed: i64,
    /// Each letter's token, and the caption they were cut from.
    tokens: Vec<usize>,
    cut: i64,
    pass: usize,
    /// Tokens this pass has emitted, and the draw of the next, from 0 to 1.
    emitted: usize,
    draw: f64,
    /// Seconds the finished line has held, and the latest token's flash.
    held: f64,
    flash: f64,
}

impl Logit {
    fn new(seed: u64) -> Self {
        Self {
            seed: seed.cast_signed(),
            tokens: Vec::new(),
            cut: 0,
            pass: 0,
            emitted: 0,
            draw: 0.0,
            held: 0.0,
            flash: 0.0,
        }
    }

    /// Cuts the caption into tokens: a blank opens the token of the word after it, and a piece of
    /// two to four letters closes one.
    fn tokenize(&mut self, stage: &Stage) {
        self.tokens.clear();
        let (mut token, mut left, mut gap) = (0, 0, true);
        for (i, letter) in stage.caption.iter().enumerate() {
            let blank = letter.trim().is_empty();
            if i > 0 && !gap && (blank || left == 0) {
                token += 1;
            }
            if !blank {
                left = if gap || left == 0 {
                    1 + cell(3.0 * hash(self.seed ^ salt(i)))
                } else {
                    left - 1
                };
            }
            gap = blank;
            self.tokens.push(token);
        }
    }

    fn count(&self) -> usize {
        self.tokens.last().map_or(0, |last| last + 1)
    }

    /// The color of `token` as `pass` emits it: neighbors a golden angle apart.
    fn hue(&self, pass: usize, token: usize) -> Rgb {
        let base = hash(self.seed.wrapping_add(salt(pass)));
        hsl(base + 0.381_966 * real(token), 0.7, 0.66)
    }

    /// The candidates' shares of the next draw, and which of them wins it.
    fn odds(&self, t: f64) -> ([f64; CANDIDATES], usize) {
        let winner =
            cell(real(CANDIDATES) * hash(self.seed ^ salt(self.emitted + 131 * self.pass)))
                .min(CANDIDATES - 1);
        let heat = 1.1 - 0.9 * self.draw;
        let mut odds: [f64; CANDIDATES] = std::array::from_fn(|k| {
            let logit = 2.2 * noise(2.6 * t + 9.7 * real(k), self.seed.wrapping_add(salt(k)))
                + if k == winner {
                    5.0 * self.draw * self.draw
                } else {
                    0.0
                };
            (logit / heat).exp()
        });
        let sum: f64 = odds.iter().sum();
        for share in &mut odds {
            *share /= sum;
        }
        (odds, winner)
    }
}

impl Shader for Logit {
    fn tick(&mut self, stage: &Stage) {
        if stage.captions != self.cut {
            self.cut = stage.captions;
            self.tokenize(stage);
            (self.emitted, self.draw, self.held) = (0, 0.0, 0.0);
        }
        self.flash = lag(self.flash, 0.0, 0.25);
        if stage.spell == Spell::Idle || self.tokens.is_empty() {
            return;
        }
        if self.emitted == self.count() {
            self.held += TICK_SECS;
            if self.held > HOLD {
                self.pass += 1;
                (self.emitted, self.held) = (0, 0.0);
            }
            return;
        }
        // a wait still thinks, slowly
        let musing = if stage.spell == Spell::Wait {
            0.35 * TICK_SECS
        } else {
            0.0
        };
        self.draw += f64::from(stage.fresh()) / COST + musing;
        if self.draw >= 1.0 {
            (self.emitted, self.draw, self.flash) = (self.emitted + 1, 0.0, 1.0);
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "A share is in [0, 1]; rounding its scaled value deliberately selects a block glyph."
    )]
    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let grey = palette.grey(0.5);
        let live = stage.spell != Spell::Idle && self.emitted < self.count();
        let (odds, winner) = self.odds(stage.t);
        let next = self.hue(self.pass, self.emitted);
        canvas.mark = odds
            .iter()
            .enumerate()
            .map(|(k, &share)| {
                let level = if live { share.powf(0.8) } else { 0.12 };
                Ink::of(BARS[(7.0 * level).round() as usize]).fg(if live && k == winner {
                    palette.legible(next).blend(grey, self.draw)
                } else {
                    grey
                })
            })
            .collect();
        canvas.letters = stage.letters(|i, _| {
            let token = self.tokens.get(i).copied().unwrap_or(0);
            if token < self.emitted {
                let latest = token + 1 == self.emitted;
                let flash = if latest { self.flash } else { 0.0 };
                Ink::default()
                    .bg(self
                        .hue(self.pass, token)
                        .blend(palette.bg, 0.34 + 0.45 * flash))
                    .bold(flash > 0.4)
            } else {
                let ink = Ink::default().fg(grey);
                let ink = match self.pass.checked_sub(1) {
                    Some(before) => ink.bg(self.hue(before, token).blend(palette.bg, 0.12)),
                    None => ink,
                };
                if live && token == self.emitted {
                    ink.underline(palette.legible(next).blend(grey, 0.3 + 0.7 * self.draw))
                } else {
                    ink
                }
            }
        });
    }

    fn bullet(&self, stage: &Stage, palette: Palette) -> Ink {
        let hue = self.hue(self.pass, self.emitted.saturating_sub(1));
        Ink::of('▮').fg(if stage.spell == Spell::Idle {
            palette.grey(0.6)
        } else {
            palette.legible(hue)
        })
    }
}
