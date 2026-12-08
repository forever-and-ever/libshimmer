//! Mycelium: hyphae under the letters, drawn as their underlines. Tips creep outward from a spore,
//! leaving strand behind them, pale when new and darkening with age; a strand beside bare ground
//! buds a new tip into it, and a tip that meets young strand fuses with it. The work feeds the
//! network: pulses of nutrient run along it from wherever they are taken up, and it grows and ages
//! faster. Old strand dies back, and the gap is foraged again.
//!
//! A network fed well through a bout fruits once the feeding stops: a mushroom comes up in a gap
//! between the words, and stands until the work resumes and carries its spores off. Fed several
//! times as well, it fruits at both its edges instead, which is all a line can show of a fairy
//! ring.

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
/// Quanta in a bout that feed the network enough to fruit after it, and enough to fruit a ring.
const FLUSH: f64 = 18_000.0;
const RING: f64 = 90_000.0;
/// Seconds of rest's slow time after the bout at which a mushroom pins, lifts its stipe and opens
/// its cap, and the seconds its spores hang in the air once work resumes.
const PIN: f64 = 1.0;
const LIFT: f64 = 2.5;
const OPEN: f64 = 4.0;
const SPORES: f64 = 1.6;
const STIPE: Rgb = Rgb(236.0, 226.0, 204.0);
const CAP: Rgb = Rgb(226.0, 78.0, 58.0);

/// The mushrooms a bout has raised.
struct Flush {
    ring: bool,
    /// The gap a lone mushroom stands in; without one it stands past the caption.
    gap: Option<usize>,
    /// Seconds since the bout ended, and seconds since the next began.
    age: f64,
    spent: f64,
}

impl Flush {
    /// One of the mushrooms, once it shows.
    fn fruit(&self, palette: Palette) -> Option<Ink> {
        let pale = palette.legible(STIPE);
        if self.spent > 0.0 {
            let spores = if 2.0 * self.spent < SPORES {
                '∵'
            } else {
                '·'
            };
            return (self.age >= OPEN).then(|| Ink::of(spores).fg(pale));
        }
        match self.age {
            age if age < PIN => None,
            age if age < LIFT => Some(Ink::of('.').fg(pale)),
            age if age < OPEN => Some(Ink::of('ı').fg(pale)),
            _ => Some(Ink::of('♠').fg(palette.legible(CAP)).bold(true)),
        }
    }
}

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
    /// The mushrooms' own draws, the quanta fed this bout, and the mushrooms the last one raised.
    luck: Rng,
    feast: f64,
    flush: Option<Flush>,
}

impl Mycelium {
    fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            strands: Vec::new(),
            tips: Vec::new(),
            pulses: Vec::new(),
            fed: 0.0,
            luck: Rng::new(!seed),
            feast: 0.0,
            flush: None,
        }
    }

    /// One of a ring's mushrooms, once it shows.
    fn ring(&self, palette: Palette) -> Option<Ink> {
        self.flush
            .as_ref()
            .filter(|flush| flush.ring)
            .and_then(|flush| flush.fruit(palette))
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
        self.feast += f64::from(stage.fresh());
        if let Some(flush) = &mut self.flush {
            if stage.busy() || flush.spent > 0.0 {
                flush.spent += TICK_SECS;
            } else {
                flush.age += TICK_SECS;
            }
            if flush.spent > SPORES {
                self.flush = None;
                // the spores land, and some on bare ground
                for _ in 0..3 {
                    let at = self.luck.below(n);
                    if self.strands[at].is_none() {
                        self.strands[at] = Some(self.sprout());
                    }
                }
            }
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

    fn idle(&mut self, stage: &Stage) {
        let feast = std::mem::take(&mut self.feast);
        if feast < FLUSH {
            return;
        }
        // a mushroom comes up where a strand runs under a gap
        let gaps: Vec<usize> = stage
            .caption
            .iter()
            .enumerate()
            .filter(|&(i, letter)| {
                letter.trim().is_empty() && self.strands.get(i).is_some_and(Option::is_some)
            })
            .map(|(i, _)| i)
            .collect();
        self.flush = Some(Flush {
            ring: feast >= RING,
            gap: (!gaps.is_empty()).then(|| gaps[self.luck.below(gaps.len())]),
            age: 0.0,
            spent: 0.0,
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
        let lone = self
            .flush
            .as_ref()
            .filter(|flush| !flush.ring)
            .and_then(|flush| Some((flush.gap, flush.fruit(palette)?)));
        canvas.letters = stage.letters(|i, letter| {
            let strand = self.strands.get(i).copied().flatten();
            if let Some((Some(gap), fruit)) = lone
                && gap == i
                && letter.trim().is_empty()
            {
                return strand.map_or(fruit, |Strand { age, span }| {
                    fruit.underline(ramp(&AGES, age / span).blend(palette.bg, 0.85))
                });
            }
            let Some(Strand { age, span }) = strand else {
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
        let beyond = match lone {
            Some((None, fruit)) => Some(fruit),
            _ => self.ring(palette),
        };
        canvas.tail = beyond
            .map(|fruit| vec![Ink::default(), fruit])
            .unwrap_or_default();
    }

    fn bullet(&self, _stage: &Stage, palette: Palette) -> Ink {
        if let Some(fruit) = self.ring(palette) {
            return fruit;
        }
        let grown = self.strands.iter().flatten().count();
        let lush = 10 * grown >= 7 * self.strands.len().max(1);
        Ink::of(if lush { '♣' } else { '∴' }).fg(palette.legible(AGES[if lush { 1 } else { 2 }]))
    }
}
