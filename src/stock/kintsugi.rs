//! Kintsugi: stoneware fractures under surges of work, fills with crimson urushi lacquer and cures
//! into permanent veins of molten gold. Waiting holds the wet lacquer glossy; between bouts museum
//! light glides slowly over the gilded scars, and the next bout fires a fresh vessel.

use super::GEMINI;
use crate::Spell;
use crate::kit::{Rng, bump, lag, real};
use crate::paint::{Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Kintsugi",
    blurb: "cracked stoneware mended in gold",
    credit: GEMINI,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Kintsugi::new(seed)),
};

const CELADON: Rgb = Rgb(134.0, 178.0, 166.0);
const FISSURE_DARK: Rgb = Rgb(44.0, 42.0, 48.0);
const FISSURE_LIGHT: Rgb = Rgb(70.0, 62.0, 58.0);
const URUSHI: Rgb = Rgb(208.0, 48.0, 52.0);
const GOLD_24K: Rgb = Rgb(246.0, 198.0, 62.0);
const MOLTEN: Rgb = Rgb(255.0, 244.0, 185.0);

/// Quanta budget before thermal stress opens another hairline fracture.
const CRACK_BUDGET: f64 = 28.0;
/// Maximum gilded seams a single vessel accumulates over one bout.
const MAX_SEAMS: usize = 6;
/// While waiting, wet urushi pauses just shy of dusting with gold.
const WET_HOLD: f64 = 0.85;

/// The four stages of a kintsugi join, progressing strictly forward.
#[derive(Clone, Copy)]
enum Join {
    /// Fresh fracture opening through the celadon glaze; progress in [0, 1).
    Fissure(f64),
    /// Glossy crimson urushi lacquer pooling in the crack; progress in [0, 1).
    Urushi(f64),
    /// Molten 24k gold dust blazing as it sets; progress in [0, 1).
    Molten(f64),
    /// Permanent gilded scar catching light across the bout.
    Gilded,
}

impl Join {
    fn advance(self, delta: f64, wait: bool) -> Self {
        match self {
            Self::Fissure(p) => {
                let next = p + delta;
                if next >= 1.0 {
                    Self::Urushi((next - 1.0).min(1.0))
                } else {
                    Self::Fissure(next)
                }
            }
            Self::Urushi(p) => {
                if wait {
                    Self::Urushi((p + 0.04 * TICK_SECS).min(WET_HOLD))
                } else {
                    let next = p + delta;
                    if next >= 1.0 {
                        Self::Molten((next - 1.0).min(1.0))
                    } else {
                        Self::Urushi(next)
                    }
                }
            }
            Self::Molten(p) => {
                let next = p + delta;
                if next >= 1.0 {
                    Self::Gilded
                } else {
                    Self::Molten(next)
                }
            }
            Self::Gilded => Self::Gilded,
        }
    }
}

struct Seam {
    /// Grapheme index of the fracture along the caption.
    at: usize,
    join: Join,
}

struct Kintsugi {
    rng: Rng,
    seams: Vec<Seam>,
    fresh_vessel: bool,
    crack_budget: f64,
    glint: f64,
    heat: f64,
}

impl Kintsugi {
    fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            seams: Vec::new(),
            fresh_vessel: false,
            crack_budget: 20.0,
            glint: 0.0,
            heat: 0.0,
        }
    }

    fn pick_locus(&mut self, len: usize) -> usize {
        let mut locus = self.rng.below(len);
        for _ in 0..6 {
            if self.seams.iter().all(|seam| seam.at.abs_diff(locus) >= 2) {
                break;
            }
            locus = self.rng.below(len);
        }
        locus
    }
}

impl Shader for Kintsugi {
    fn idle(&mut self, _stage: &Stage) {
        self.fresh_vessel = true;
    }

    fn tick(&mut self, stage: &Stage) {
        let len = stage.caption.len();
        let busy = stage.busy();
        let wait = stage.spell == Spell::Wait;

        if busy && self.fresh_vessel {
            self.seams.clear();
            self.fresh_vessel = false;
            self.crack_budget = CRACK_BUDGET - 4.0;
        }
        if len == 0 {
            self.seams.clear();
        } else {
            for seam in &mut self.seams {
                if seam.at >= len {
                    seam.at %= len;
                }
            }
        }

        let span = real(len.max(1)) + 10.0;
        let glint_speed = if busy { 7.5 } else { 3.2 };
        self.glint = (self.glint + glint_speed * TICK_SECS) % span;

        if busy && len > 0 {
            self.crack_budget += f64::from(stage.fresh()) + 0.4;
            let cap = (len / 4).clamp(2, MAX_SEAMS).min(len);
            if self.crack_budget >= CRACK_BUDGET && self.seams.len() < cap {
                self.crack_budget = 0.0;
                let at = self.pick_locus(len);
                self.seams.push(Seam {
                    at,
                    join: Join::Fissure(0.0),
                });
            }
        }

        let rate = if busy {
            0.55 + (stage.flow(0.5) / 140.0).min(0.9)
        } else if wait {
            0.12
        } else {
            0.0
        };
        let mut any_molten = false;
        for seam in &mut self.seams {
            seam.join = seam.join.advance(rate * TICK_SECS, wait);
            if matches!(seam.join, Join::Molten(_)) {
                any_molten = true;
            }
        }
        self.heat = lag(self.heat, if any_molten { 1.0 } else { 0.0 }, 0.25);
    }

    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let dark = palette.bg.luma() < 0.5;
        let celadon = palette.legible(CELADON);
        let stoneware = palette.grey(0.76);
        let fissure = if dark { FISSURE_DARK } else { FISSURE_LIGHT };
        let urushi = palette.legible(URUSHI);
        let gold = palette.legible(GOLD_24K);
        let molten = palette.legible(MOLTEN);

        let (seam_glyph, seam_fg, seam_bold) = match self.seams.last().map(|seam| seam.join) {
            None => ('·', celadon, false),
            Some(Join::Fissure(_)) => ('╲', fissure, false),
            Some(Join::Urushi(_)) => ('╱', urushi, false),
            Some(Join::Molten(_)) => ('◈', molten.blend(gold, 0.5), true),
            Some(Join::Gilded) => ('◇', gold, false),
        };
        canvas.mark = vec![
            Ink::of('⟮').fg(celadon),
            Ink::of(seam_glyph).fg(seam_fg).bold(seam_bold),
            Ink::of('⟯').fg(celadon),
        ];

        let glaze = celadon.blend(stoneware, 0.52);
        canvas.letters = stage.letters(|i, _| {
            let nearest = self
                .seams
                .iter()
                .filter_map(|seam| {
                    let dist = seam.at.abs_diff(i);
                    (dist <= 1).then_some((dist, seam.join))
                })
                .min_by_key(|&(dist, _)| dist);

            let Some((dist, join)) = nearest else {
                let soft = 0.08 * (stage.t * 1.1 + real(i) * 0.4).sin();
                return Ink::default().fg(celadon.blend(glaze, (0.2 + soft).clamp(0.0, 1.0)));
            };

            let direct = dist == 0;
            let weight = if direct { 1.0 } else { 0.45 };
            let glint = bump(real(i) - self.glint, 2.4);

            match join {
                Join::Fissure(_) => {
                    let ink = Ink::default().fg(fissure.blend(glaze, weight * 0.85));
                    if direct { ink.underline(fissure) } else { ink }
                }
                Join::Urushi(cure) => {
                    let ink = Ink::default().fg(urushi.blend(glaze, weight * (0.55 + 0.4 * cure)));
                    if direct { ink.underline(urushi) } else { ink }
                }
                Join::Molten(set) => {
                    let hot = molten.blend(gold, 1.0 - set * 0.65);
                    if direct {
                        let bg = gold.blend(
                            palette.bg,
                            if dark { 0.28 * (1.0 - set * 0.4) } else { 0.18 },
                        );
                        Ink::default()
                            .fg(palette.ink_on(bg))
                            .bg(bg)
                            .bold(true)
                            .underline(hot)
                    } else {
                        Ink::default().fg(hot.blend(glaze, weight)).underline(hot)
                    }
                }
                Join::Gilded => {
                    let sheen = molten.blend(gold, glint * 0.72);
                    let ink = Ink::default()
                        .fg(sheen.blend(glaze, weight * 0.92))
                        .bold(direct && glint > 0.55);
                    if direct {
                        ink.underline(gold.blend(palette.bg, 0.75))
                    } else {
                        ink
                    }
                }
            }
        });
    }

    fn bullet(&self, _stage: &Stage, palette: Palette) -> Ink {
        let celadon = palette.legible(CELADON);
        let urushi = palette.legible(URUSHI);
        let gold = palette.legible(GOLD_24K);
        match self.seams.last().map(|seam| seam.join) {
            None | Some(Join::Fissure(_)) => Ink::of('◇').fg(celadon),
            Some(Join::Urushi(_)) => Ink::of('◈').fg(urushi),
            Some(Join::Molten(_)) => Ink::of('◈').fg(gold).bold(true),
            Some(Join::Gilded) => Ink::of('◈').fg(gold).bold(self.heat > 0.4),
        }
    }
}
