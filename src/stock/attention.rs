//! Attention: the caption read as a causal model reads it. A query walks the letters at the pace of
//! the work, and every letter behind it glows by the weight the query gives it; nothing ahead is
//! lit, for the future is masked. Each pass belongs to another head with a taste of its own: the
//! letter just before, letters like the query, the heads of words, a fixed stride back, or a little
//! of everything.

use super::FABLE;
use crate::Spell;
use crate::kit::{CYAN, GOLD, MAGENTA, MINT, Rng, VIOLET, cell, frac, lag, real};
use crate::paint::{Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Attention",
    blurb: "each letter attends to those before",
    credit: FABLE,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Attention::new(seed)),
};

/// Quanta that move the query one letter, and the letters' worth of pause between passes.
const STEP: f64 = 20.0;
const HOLD: f64 = 4.0;

/// One head's taste: what it adds for a letter like the query and for the head of a word, the
/// distance back it prefers and how far from that a letter may stray, and how evenly it spreads.
#[derive(Clone, Copy)]
struct Head {
    hue: Rgb,
    kin: f64,
    lead: f64,
    stride: f64,
    reach: f64,
    heat: f64,
}

impl Head {
    /// The head that reads pass `pass`.
    fn of(pass: usize, rng: &mut Rng) -> Self {
        let plain = Self {
            hue: CYAN,
            kin: 0.0,
            lead: 0.0,
            stride: 1.0,
            reach: 0.9,
            heat: 1.0,
        };
        match pass % 5 {
            0 => plain,
            1 => Self {
                hue: MAGENTA,
                kin: 4.0,
                stride: 0.0,
                reach: 5.0,
                heat: 0.6,
                ..plain
            },
            2 => Self {
                hue: GOLD,
                lead: 3.5,
                stride: 0.0,
                reach: 14.0,
                heat: 0.7,
                ..plain
            },
            3 => Self {
                hue: MINT,
                stride: 3.0 + real(rng.below(4)),
                reach: 0.7,
                ..plain
            },
            _ => Self {
                hue: VIOLET,
                kin: 0.6,
                lead: 0.6,
                stride: 0.0,
                reach: 9.0,
                heat: 2.2,
            },
        }
    }
}

struct Attention {
    rng: Rng,
    pass: usize,
    head: Head,
    /// The query's place among the letters, running past the last for the pause between passes.
    at: f64,
    /// Each letter's weight under the query, eased, the heaviest at 1.
    glow: Vec<f64>,
}

impl Attention {
    fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let pass = rng.below(5);
        Self {
            head: Head::of(pass, &mut rng),
            rng,
            pass,
            at: 0.0,
            glow: Vec::new(),
        }
    }
}

impl Shader for Attention {
    fn tick(&mut self, stage: &Stage) {
        let n = stage.caption.len();
        self.glow.resize(n, 0.0);
        if n == 0 {
            return;
        }
        if stage.spell != Spell::Idle {
            self.at += 0.5 * TICK_SECS + f64::from(stage.fresh()) / STEP;
        }
        if self.at >= real(n) + HOLD {
            self.at = 0.0;
            self.pass += 1;
            self.head = Head::of(self.pass, &mut self.rng);
        }
        let query = cell(self.at).min(n - 1);
        let letters: Vec<&str> = stage.caption.iter().collect();
        let blank = |j: usize| letters[j].trim().is_empty();
        let Head {
            kin,
            lead,
            stride,
            reach,
            heat,
            ..
        } = self.head;
        // a wait reads the same place over, now sharply, now loosely
        let heat = if stage.spell == Spell::Wait {
            heat * (1.8 + 0.8 * (1.3 * stage.t).sin())
        } else {
            heat
        };
        let scores: Vec<f64> = (0..=query)
            .map(|j| {
                let like =
                    j != query && !blank(j) && letters[j].eq_ignore_ascii_case(letters[query]);
                let leads = !blank(j) && (j == 0 || blank(j - 1));
                kin * f64::from(like) + lead * f64::from(leads)
                    - (real(query - j) - stride).abs() / reach
                    - 6.0 * f64::from(blank(j))
            })
            .collect();
        let best = scores.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        for (j, glow) in self.glow.iter_mut().enumerate() {
            let weight = scores
                .get(j)
                .map_or(0.0, |score| ((score - best) / heat).exp());
            *glow = lag(*glow, weight, if weight > *glow { 0.05 } else { 0.2 });
        }
    }

    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let n = stage.caption.len();
        let query = cell(self.at).min(n.saturating_sub(1));
        let reading = self.at < real(n) && stage.spell != Spell::Idle;
        let hue = palette.legible(self.head.hue);
        canvas.letters = stage.letters(|j, _| {
            let glow = self.glow.get(j).copied().unwrap_or(0.0);
            let read = palette.grey(if j <= query { 0.62 } else { 0.4 });
            if j == query && reading {
                Ink::default().bold(true).underline(hue)
            } else {
                Ink::default()
                    .fg(hue.blend(read, glow.powf(0.7)))
                    .bold(glow > 0.6)
            }
        });
        canvas.mark = vec![self.bullet(stage, palette)];
    }

    fn bullet(&self, stage: &Stage, palette: Palette) -> Ink {
        let pulse = if stage.spell == Spell::Idle {
            0.0
        } else {
            1.0 - 0.6 * frac(self.at)
        };
        Ink::of('◉')
            .fg(palette
                .legible(self.head.hue)
                .blend(palette.grey(0.5), pulse))
            .bold(pulse > 0.8)
    }
}
