//! Tectonic: two plates grind past each other along a fault in the caption. Work drives them,
//! their strata streaming opposite ways, but friction holds the fault, so the rock beside it bends
//! until it slips: the strata snap back into line and a wave runs out along the caption. A fault
//! heals with time, so a trickle of work stores up rare great quakes, and hard work frets the
//! fault into constant tremors.

use super::DEEPSEEK;
use crate::kit::{AZURE, CORAL, GOLD, Rng, WHITE, bump, lag, noise, real, smooth};
use crate::paint::{Ink, Palette};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Tectonic",
    blurb: "two plates grind and slip",
    credit: DEEPSEEK,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Tectonic::new(seed)),
};

const BLOCKS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
/// The strain a quantum loads: brisk work strains a healed fault to breaking in about 2.4 seconds.
const LOAD: f64 = 0.004_25;
/// The strain a fault holds just after it slips, and seconds it takes to heal toward its full
/// grip.
const RAW: f64 = 0.12;
const HEAL: f64 = 2.0;
/// Seconds the rock takes to slip.
const SLIP: f64 = 0.07;
/// Letters over which the rock bends beside a held fault, letters of strata a unit of strain
/// carries past, and strata a letter.
const BEND: f64 = 4.0;
const SLIDE: f64 = 6.0;
const GRAIN: f64 = 0.45;
/// Letters a second a quake's wave runs, seconds it runs, and letters a unit of slip carries it
/// before it fades.
const WAVE: f64 = 55.0;
const RING: f64 = 0.9;
const CARRY: f64 = 40.0;
/// Quakes whose waves may run at once.
const QUAKES: usize = 4;

/// A slip of the fault: when, how far, and at which letter.
#[derive(Clone, Copy)]
struct Quake {
    at: f64,
    slip: f64,
    fault: f64,
}

struct Tectonic {
    seed: i64,
    rng: Rng,
    /// How far work has driven the plates, and how far the fault has slipped after them: their
    /// difference strains the rock.
    drift: f64,
    slip: f64,
    /// The slip as the rock shows it, catching up with a quake.
    shown: f64,
    /// The strain the healed fault holds, and seconds since it slipped.
    grip: f64,
    healed: f64,
    /// Where the fault runs, among the gaps between the letters of the caption's middle half.
    fault: usize,
    /// The latest quakes, the oldest at `next`.
    quakes: [Quake; QUAKES],
    next: usize,
}

impl Tectonic {
    fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        Self {
            seed: seed.cast_signed(),
            drift: 0.0,
            slip: 0.0,
            shown: 0.0,
            grip: 1.0,
            healed: 0.0,
            fault: rng.below(usize::MAX),
            quakes: [Quake {
                at: f64::NEG_INFINITY,
                slip: 0.0,
                fault: 0.0,
            }; QUAKES],
            next: 0,
            rng,
        }
    }

    /// The strain the fault holds now.
    fn hold(&self) -> f64 {
        RAW + (self.grip - RAW) * -(-self.healed / HEAL).exp_m1()
    }

    /// The first letter of the right plate, and how many gaps the fault may run through, in a
    /// caption of `width` letters.
    fn boundary(&self, width: usize) -> (usize, usize) {
        let edge = (width + 2) / 4;
        let gaps = width + 1 - 2 * edge;
        (edge + self.fault % gaps, gaps)
    }
}

impl Shader for Tectonic {
    fn tick(&mut self, stage: &Stage) {
        self.healed += TICK_SECS;
        self.shown = lag(self.shown, self.slip, SLIP);
        if !stage.busy() {
            return;
        }
        self.drift += LOAD * f64::from(stage.fresh());
        let strain = self.drift - self.slip;
        if strain < self.hold() {
            return;
        }
        // the fault lets go of most of its strain, and seldom of all
        let slip = strain * (0.55 + 0.45 * self.rng.unit());
        let (boundary, gaps) = self.boundary(stage.caption.len());
        self.quakes[self.next] = Quake {
            at: stage.t,
            slip,
            fault: real(boundary),
        };
        self.next = (self.next + 1) % QUAKES;
        self.slip += slip;
        self.healed = 0.0;
        self.grip = 0.7 + 0.4 * self.rng.unit();
        // a great quake breaks the rock a letter along
        if self.rng.chance(slip) {
            let fault = self.fault % gaps;
            self.fault = if self.rng.chance(0.5) {
                (fault + 1).min(gaps - 1)
            } else {
                fault.saturating_sub(1)
            };
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "The strain gauges deliberately quantize a clamped visual level into a block glyph."
    )]
    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let t = stage.t;
        let busy = stage.busy();
        let grey = palette.grey(/*alpha*/ 0.6);
        let fault = real(self.boundary(stage.caption.len()).0);
        let held = self.drift - self.shown;
        canvas.letters = stage.letters(|i, _| {
            let x = real(i) + 0.5;
            let near = (-(x - fault).abs() / BEND).exp();
            // far from the fault the rock rides its plate; beside the fault it is held back
            let ridden = SLIDE * (self.drift - held * near);
            let (side, strata) = if x < fault {
                (CORAL, noise(GRAIN * (x - ridden), self.seed))
            } else {
                (
                    AZURE,
                    noise(GRAIN * (x + ridden), self.seed.wrapping_add(1)),
                )
            };
            let rock = side.blend(grey, 0.15 + 0.85 * smooth(0.4, 0.6, strata));
            if !busy {
                return Ink::default().fg(rock.blend(grey, /*alpha*/ 0.35));
            }
            let lit = self
                .quakes
                .iter()
                .filter(|quake| (0.0..RING).contains(&(t - quake.at)))
                .map(|quake| {
                    let reach = (x - quake.fault).abs();
                    quake.slip.min(1.0).sqrt()
                        * bump(reach - (t - quake.at) * WAVE, /*width*/ 3.1)
                        * (-reach / (CARRY * quake.slip)).exp()
                })
                .fold(0.0, f64::max);
            let tense = held.clamp(0.0, 1.0) * near;
            Ink::default()
                .fg(WHITE.blend(GOLD.blend(rock, 0.45 * tense), 0.6 * lit))
                .bg(if lit > 0.25 { WHITE } else { side }
                    .blend(palette.bg, 0.035 + 0.11 * tense + 0.3 * lit))
                .bold(lit > 0.48)
        });
        canvas.mark = (0..3)
            .map(|gauge| {
                let level = (3.0 * held - f64::from(gauge)).clamp(0.0, 1.0);
                Ink::of(BLOCKS[(level * 7.0).round() as usize])
                    .fg(GOLD.blend(CORAL, level))
                    .bold(busy && level > 0.25)
            })
            .collect();
    }

    fn bullet(&self, stage: &Stage, palette: Palette) -> Ink {
        Ink::of('⌁')
            .fg(if stage.busy() {
                CORAL
            } else {
                palette.grey(/*alpha*/ 0.6)
            })
            .bold(stage.busy())
    }
}
