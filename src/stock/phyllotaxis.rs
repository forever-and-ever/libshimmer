//! Phyllotaxis: the caption is the rim of a shoot's tip, unrolled. Work buds florets on it, each
//! where its elders crowd it least, and carries them off down the stem as younger ones come, so
//! nothing here states the golden angle: it emerges. Each letter shows the youngest floret over
//! it, lime as it buds and ripening through gold to husk. A trickle of work sets florets far apart,
//! each opposite the last; steady work winds them into spirals, and the harder the work, the finer
//! their weave. The mark is the tip up close, florets streaming down from it.

use super::DEEPSEEK;
use crate::kit::{GOLD, LIME, OCTANTS, Rng, SUN, TANGERINE, bump, frac, lag, ramp, real, smooth};
use crate::paint::{Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Phyllotaxis",
    blurb: "a golden-angle seed head grows",
    credit: DEEPSEEK,
    needs: Glyphs::OCTANTS,
    listens: false,
    summon: |seed| Box::new(Phyllotaxis::new(seed)),
};

/// A floret's colors, from bud to husk.
const RIPENING: [Rgb; 6] = [
    Rgb(226.0, 255.0, 150.0),
    LIME,
    SUN,
    GOLD,
    TANGERINE,
    Rgb(150.0, 92.0, 48.0),
];
/// Quanta that bud a floret, and the most florets a tick buds.
const FLORET: u32 = 16;
const BUDS: u32 = 4;
/// Florets the head keeps.
const HEAD: usize = 64;
/// Places around the rim a bud chooses among.
const RIM: usize = 144;
/// Rims a floret travels down the stem each second of steady work.
const GROWTH: f64 = 1.0 / 6.0;
/// The stem a floret travels per bud, in rims: at most a seedling's, whose florets bud opposite
/// each other, and at least the densest head's.
const SEEDLING: f64 = 0.5;
const DENSEST: f64 = 0.004;
/// Seconds the travel per bud takes to follow the work: slowly, so that the spirals rewind one
/// Fibonacci pair at a time instead of tangling.
const SETTLE: f64 = 3.0;
/// The stem's length in rims, past which a floret is shed.
const STEM: f64 = 0.7;
/// A floret's half-width around the rim and the depth at which it is husk, both in florets'
/// spacings: the square root of the travel per bud.
const SPAN: f64 = 0.75;
const RIPE: f64 = 1.3;
/// The mark's plate of octant pixels, and the stem it shows, in rims.
const PLATE: (usize, usize) = (6, 4);
const TIP: f64 = 0.16;

#[derive(Clone, Copy)]
struct Floret {
    /// Where around the rim it budded, in turns.
    turn: f64,
    /// How far down the stem it has travelled, in rims.
    depth: f64,
    /// Its half-width around the rim, in turns.
    span: f64,
}

struct Phyllotaxis {
    rng: Rng,
    /// The head, eldest first.
    florets: Vec<Floret>,
    /// The stem a floret travels per bud.
    travel: f64,
    /// Quanta toward the next bud.
    owed: u32,
}

/// The distance around the rim between two places, in turns.
fn arc(from: f64, to: f64) -> f64 {
    let across = frac(to - from);
    across.min(1.0 - across)
}

impl Phyllotaxis {
    fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            florets: Vec::with_capacity(HEAD),
            travel: SEEDLING,
            owed: 0,
        }
    }

    /// Carries every floret `depth` down the stem, shedding those past its end.
    fn grow(&mut self, depth: f64) {
        for floret in &mut self.florets {
            floret.depth += depth;
        }
        self.florets.retain(|floret| floret.depth < STEM);
    }

    /// Buds a floret at the tip, at the place around the rim its elders crowd least: each repels
    /// as the inverse fourth power of its distance, as primordia inhibit their neighbors.
    fn bud(&mut self) {
        let start = self.rng.unit();
        let mut least = (f64::INFINITY, start);
        for place in 0..RIM {
            let turn = frac(start + real(place) / real(RIM));
            let crowding: f64 = self
                .florets
                .iter()
                .map(|elder| (arc(turn, elder.turn).powi(2) + elder.depth.powi(2) + 1e-6).powi(-2))
                .sum();
            if crowding < least.0 {
                least = (crowding, turn);
            }
        }
        if self.florets.len() == HEAD {
            self.florets.remove(0);
        }
        self.florets.push(Floret {
            turn: least.1,
            depth: 0.0,
            span: SPAN * self.travel.sqrt(),
        });
    }

    /// The depth at which a floret is husk.
    fn ripe(&self) -> f64 {
        RIPE * self.travel.sqrt()
    }
}

impl Shader for Phyllotaxis {
    fn tick(&mut self, stage: &Stage) {
        if !stage.busy() {
            return;
        }
        // steady work carries florets down the stem at a steady pace, so the faster they bud, the
        // less each travels before the next
        let flow = stage.flow(/*window*/ 1.0);
        let travel = if flow > 0.0 {
            (GROWTH * f64::from(FLORET) / flow).clamp(DENSEST, SEEDLING)
        } else {
            SEEDLING
        };
        self.travel = lag(self.travel, travel, SETTLE);
        let mut fresh = stage.fresh().min(BUDS * FLORET);
        while fresh > 0 {
            let step = fresh.min(FLORET - self.owed);
            self.grow(self.travel * f64::from(step) / f64::from(FLORET));
            self.owed += step;
            fresh -= step;
            if self.owed == FLORET {
                self.owed = 0;
                self.bud();
            }
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "A floret's turn and depth are nonnegative; flooring their scaled values deliberately selects a pixel of the plate, clamped to its last."
    )]
    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let busy = stage.busy();
        let grey = palette.grey(/*alpha*/ 0.6);
        let ripe = self.ripe();
        let tone = |floret: &Floret| {
            let shed = smooth(0.6 * STEM, STEM, floret.depth);
            let tone = ramp(&RIPENING, floret.depth / ripe).blend(grey, 1.0 - shed);
            if busy {
                tone
            } else {
                tone.blend(grey, /*alpha*/ 0.5)
            }
        };
        let width = real(stage.caption.len());
        canvas.letters = stage.letters(|i, _| {
            let turn = (real(i) + 0.5) / width;
            let mut fg = palette.grey(/*alpha*/ 0.45);
            let mut budding = 0.0;
            // seen from above the tip, each floret hides its elders
            for floret in &self.florets {
                let cover = (1.5 * bump(arc(turn, floret.turn), floret.span.max(0.9 / width)))
                    .min(1.0)
                    * smooth(0.0, self.travel, floret.depth);
                fg = tone(floret).blend(fg, cover);
                budding = if floret.depth < self.travel {
                    cover
                } else {
                    budding * (1.0 - cover)
                };
            }
            Ink::default().fg(fg).bold(busy && budding > 0.5)
        });
        let (columns, rows) = PLATE;
        let mut plate = [None; PLATE.0 * PLATE.1];
        for floret in self.florets.iter().filter(|floret| floret.depth < TIP) {
            let x = ((floret.turn * real(columns)) as usize).min(columns - 1);
            let y = ((floret.depth / TIP * real(rows)) as usize).min(rows - 1);
            plate[columns * y + x] = Some(tone(floret));
        }
        canvas.mark = (0..columns / 2)
            .map(|cell| {
                let (mut bits, mut fg) = (0, grey);
                for y in (0..rows).rev() {
                    for x in 0..2 {
                        if let Some(tone) = plate[columns * y + 2 * cell + x] {
                            bits |= 1 << (2 * y + x);
                            fg = tone;
                        }
                    }
                }
                Ink::of(OCTANTS[bits]).fg(fg).bold(busy && bits != 0)
            })
            .collect();
    }

    fn bullet(&self, stage: &Stage, palette: Palette) -> Ink {
        let tone = match self.florets.last() {
            Some(floret) if stage.busy() => ramp(&RIPENING, floret.depth / self.ripe()),
            _ => palette.grey(/*alpha*/ 0.6),
        };
        Ink::of('❋').fg(tone).bold(stage.busy())
    }
}
