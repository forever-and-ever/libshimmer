//! Mycelium: hyphae under the letters, drawn as their underlines. Tips creep outward from a spore,
//! leaving strand behind them, pale when new and darkening with age; a strand beside bare ground
//! buds a new tip into it, and a tip that meets young strand fuses with it. The work feeds the
//! network: pulses of nutrient run along it from wherever they are taken up, and it grows and ages
//! faster. Old strand dies back, and the gap is foraged again.

use super::FABLE;
use crate::Spell;
use crate::kit::{GOLD, Rng, WHITE, bump, cell, ramp, real};
use crate::paint::{Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Mycelium",
    blurb: "hyphae thread beneath the letters",
    credit: FABLE,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Mycelium::new(seed)),
};

/// Seconds a strand lives at a brisk pace, give or take, and the tips that forage at once.
const LIFE: f64 = 16.0;
const TIPS: usize = 4;
/// Letters a second a tip creeps and a pulse runs, and the quanta that raise a pulse.
const CREEP: f64 = 4.0;
const RUSH: f64 = 16.0;
const FEED: f64 = 60.0;
/// A strand's color through its life.
const AGES: [Rgb; 4] = [
    Rgb(236.0, 255.0, 214.0),
    Rgb(186.0, 228.0, 120.0),
    Rgb(204.0, 160.0, 88.0),
    Rgb(110.0, 84.0, 60.0),
];

#[derive(Clone, Copy)]
struct Strand {
    age: f64,
    span: f64,
}

/// A growing tip or a pulse of nutrient: where it is, and which way it heads.
struct Runner {
    at: f64,
    heading: f64,
}

struct Mycelium {
    rng: Rng,
    strands: Vec<Option<Strand>>,
    tips: Vec<Runner>,
    pulses: Vec<Runner>,
    /// Quanta toward the next pulse.
    fed: f64,
}

impl Mycelium {
    fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            strands: Vec::new(),
            tips: Vec::new(),
            pulses: Vec::new(),
            fed: 0.0,
        }
    }

    fn sprout(&mut self) -> Strand {
        Strand {
            age: 0.0,
            span: LIFE * (0.6 + 0.8 * self.rng.unit()),
        }
    }

    /// Moves the tips: each lays strand in the cell it enters, or fuses with young strand there.
    fn forage(&mut self, reach: f64) {
        let n = self.strands.len();
        let mut k = 0;
        while k < self.tips.len() {
            let Runner { at, heading } = self.tips[k];
            let next = at + heading * reach;
            if next < 0.0 || next >= real(n) {
                self.tips.swap_remove(k);
                continue;
            }
            self.tips[k].at = next;
            if cell(next) != cell(at) {
                let young =
                    self.strands[cell(next)].is_some_and(|strand| strand.age < 0.4 * strand.span);
                if young {
                    self.pulses.push(Runner {
                        at: next,
                        heading: -heading,
                    });
                    self.tips.swap_remove(k);
                    continue;
                }
                self.strands[cell(next)] = Some(self.sprout());
            }
            k += 1;
        }
    }

    /// Buds a tip from a strand into bare ground beside it, or germinates a spore on bare ground.
    fn bud(&mut self) {
        let n = self.strands.len();
        let at = self.rng.below(n);
        let bare = |strands: &[Option<Strand>], cell: Option<usize>| {
            cell.is_some_and(|cell| strands.get(cell).is_some_and(Option::is_none))
        };
        let spore = self.strands[at].is_none()
            && (self.strands.iter().all(Option::is_none) || self.rng.chance(0.25));
        if spore {
            self.strands[at] = Some(self.sprout());
        }
        if self.strands[at].is_some() {
            for (heading, beside) in [(-1.0, at.checked_sub(1)), (1.0, Some(at + 1))] {
                if bare(&self.strands, beside) {
                    self.tips.push(Runner {
                        at: real(at) + 0.5,
                        heading,
                    });
                }
            }
        }
    }
}

impl Shader for Mycelium {
    fn tick(&mut self, stage: &Stage) {
        let n = stage.caption.len();
        self.strands.resize(n, None);
        self.tips.retain(|tip| tip.at < real(n));
        if n == 0 {
            return;
        }
        let vigor = match stage.spell {
            Spell::Busy => 0.3 + (stage.flow(/*window*/ 0.8) / 100.0).min(2.0),
            Spell::Wait => 0.25,
            Spell::Idle => 0.1,
        };
        for strand in &mut self.strands {
            if let Some(Strand { age, span }) = strand {
                *age += TICK_SECS * vigor;
                if age > span {
                    *strand = None;
                }
            }
        }
        self.forage(CREEP * TICK_SECS * vigor);
        if self.tips.len() < TIPS && self.rng.chance(1.2 * TICK_SECS * vigor) {
            self.bud();
        }
        self.fed += f64::from(stage.fresh());
        if self.fed >= FEED {
            self.fed = 0.0;
            let at = self.rng.below(n);
            if self.strands[at].is_some() {
                self.pulses.push(Runner {
                    at: real(at) + 0.5,
                    heading: if self.rng.chance(0.5) { 1.0 } else { -1.0 },
                });
            }
        }
        // a pulse runs as far as the strand does
        let strands = &self.strands;
        self.pulses.retain_mut(|pulse| {
            pulse.at += pulse.heading * RUSH * TICK_SECS;
            pulse.at >= 0.0 && strands.get(cell(pulse.at)).is_some_and(Option::is_some)
        });
    }

    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let near = |runners: &[Runner], i: usize, width: f64| {
            runners
                .iter()
                .map(|runner| bump(real(i) + 0.5 - runner.at, width))
                .fold(0.0, f64::max)
        };
        let hot = palette.legible(WHITE);
        canvas.letters = stage.letters(|i, _| {
            let Some(Strand { age, span }) = self.strands.get(i).copied().flatten() else {
                return Ink::default().fg(palette.grey(0.42));
            };
            let strand = ramp(&AGES, age / span);
            let (tip, pulse) = (near(&self.tips, i, 1.0), near(&self.pulses, i, 1.4));
            let fed = palette.legible(AGES[2]).blend(palette.grey(0.6), 0.3);
            Ink::default()
                .fg(palette
                    .legible(GOLD)
                    .blend(hot.blend(fed, 0.6 * tip), pulse))
                .bold(pulse > 0.5)
                .underline(WHITE.blend(strand.blend(palette.bg, 0.85), tip.max(0.7 * pulse)))
        });
        canvas.mark = vec![self.bullet(stage, palette)];
    }

    fn bullet(&self, _stage: &Stage, palette: Palette) -> Ink {
        let grown = self.strands.iter().flatten().count();
        let lush = 10 * grown >= 7 * self.strands.len().max(1);
        Ink::of(if lush { '♣' } else { '∴' }).fg(palette.legible(AGES[if lush { 1 } else { 2 }]))
    }
}
