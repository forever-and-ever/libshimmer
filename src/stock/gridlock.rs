//! Gridlock: a ring road under the whole status line, by the rules of Nagel and Schreckenberg.
//! Every car speeds up when it can, brakes for the car ahead, and now and then dawdles for no
//! reason. That is enough: light traffic flows, and past a critical density jams condense out of
//! nothing and crawl backwards against the cars that feed them. The work is the traffic. The road
//! is seen as a long exposure sees it: moving cars draw faint pale trails, and where they stand
//! their brake lights pile up red. When the road has been jammed for long enough an ambulance comes
//! through, strobing red and blue.

use super::FABLE;
use crate::Spell;
use crate::kit::{AZURE, CORAL, MINT, Rng, SUN, cell, frac, lag, ramp, real};
use crate::paint::{BACKDROP, Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Gridlock",
    blurb: "phantom jams crawl back up the road",
    credit: FABLE,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Gridlock::new(seed)),
};

/// The fastest a car goes, in cells a step, and the odds it dawdles.
const FASTEST: usize = 3;
const DAWDLE: f64 = 0.28;
/// Ticks to a step.
const BEAT: f64 = 12.0;
/// Seconds a light lingers on the exposure.
const EXPOSURE: f64 = 0.4;
const HEADLIGHT: Rgb = Rgb(255.0, 232.0, 190.0);
const BRAKE: Rgb = Rgb(240.0, 56.0, 48.0);
/// The share of their top speed below which the road is jammed, the seconds of it, give or take
/// half, before an ambulance is called, and the cells a second it makes.
const JAMMED: f64 = 0.55;
const CALL: f64 = 100.0;
const SIREN: f64 = 9.0;

/// The seconds of jam before the next ambulance.
fn call(luck: &mut Rng) -> f64 {
    CALL * (0.5 + luck.unit())
}

#[derive(Clone, Copy)]
struct Car {
    /// The cell it left at the last step, and the cells it moves in this one.
    was: usize,
    speed: usize,
}

struct Gridlock {
    rng: Rng,
    /// The cars in the order they drive.
    cars: Vec<Car>,
    /// How far through the step the road is, from 0 to 1.
    phase: f64,
    /// The exposure: the light gathered on each cell, and how much of it is brake light.
    film: [(f64, f64); BACKDROP],
    /// The share of their top speed the cars make, smoothed.
    flow: f64,
    /// The ambulances' own draws, the seconds the road has been jammed, the seconds at which one is
    /// called, and the column of the one on the road.
    luck: Rng,
    stood: f64,
    call: f64,
    ambulance: Option<f64>,
}

impl Gridlock {
    fn new(seed: u64) -> Self {
        let mut luck = Rng::new(!seed);
        Self {
            stood: 0.0,
            call: call(&mut luck),
            ambulance: None,
            luck,
            rng: Rng::new(seed),
            cars: Vec::new(),
            phase: 0.0,
            film: [(0.0, 0.0); BACKDROP],
            flow: 1.0,
        }
    }

    /// One step: the cars arrive, one joins or leaves to meet `demand`, and each picks its speed.
    fn step(&mut self, demand: usize) {
        for car in &mut self.cars {
            car.was = (car.was + car.speed) % BACKDROP;
        }
        self.cars.sort_unstable_by_key(|car| car.was);
        let count = self.cars.len();
        let gap = |cars: &[Car], k: usize| match cars.len() {
            1 => BACKDROP - 1,
            n => (cars[(k + 1) % n].was + BACKDROP - cars[k].was - 1) % BACKDROP,
        };
        if count > demand {
            self.cars.remove(self.rng.below(count));
        } else if count < demand {
            let widest = (0..count).max_by_key(|&k| gap(&self.cars, k));
            let was = match widest {
                Some(k) if gap(&self.cars, k) >= 4 => {
                    Some((self.cars[k].was + 1 + gap(&self.cars, k) / 2) % BACKDROP)
                }
                Some(_) => None,
                None => Some(self.rng.below(BACKDROP)),
            };
            if let Some(was) = was {
                let at = self.cars.partition_point(|car| car.was < was);
                self.cars.insert(at, Car { was, speed: 0 });
            }
        }
        for k in 0..self.cars.len() {
            let room = gap(&self.cars, k);
            let speed = (self.cars[k].speed + 1).min(FASTEST).min(room);
            self.cars[k].speed = speed - usize::from(speed > 0 && self.rng.chance(DAWDLE));
        }
    }
}

impl Shader for Gridlock {
    fn tick(&mut self, stage: &Stage) {
        self.phase += 1.0 / BEAT;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            let work = stage.flow(/*window*/ 0.8) / 100.0;
            self.step(match stage.spell {
                Spell::Busy => cell(8.0 + 12.0 * work.min(1.0) + 8.0 * work.max(1.0).ln()).min(36),
                Spell::Wait => 6,
                Spell::Idle => 4,
            });
        }
        let fade = (-TICK_SECS / EXPOSURE).exp();
        for (light, brake) in &mut self.film {
            *light *= fade;
            *brake *= fade;
        }
        let mut made = 0.0;
        for car in &self.cars {
            let pace = real(car.speed) / real(FASTEST);
            made += pace;
            let at = real(car.was) + real(car.speed) * self.phase;
            for (column, share) in [(cell(at), 1.0 - frac(at)), (cell(at) + 1, frac(at))] {
                let (light, brake) = &mut self.film[column % BACKDROP];
                *light += (1.0 - fade) * share;
                *brake += (1.0 - fade) * share * (1.0 - pace).powi(2);
            }
        }
        self.flow = lag(self.flow, made / real(self.cars.len().max(1)), 0.8);
        if stage.busy() && self.flow < JAMMED {
            self.stood += TICK_SECS;
        } else {
            self.stood = lag(self.stood, 0.0, /*tau*/ 10.0);
        }
        self.ambulance = match self.ambulance {
            None if self.stood > self.call => {
                (self.stood, self.call) = (0.0, call(&mut self.luck));
                Some(0.0)
            }
            on_road => on_road
                .map(|at| at + SIREN * TICK_SECS)
                .filter(|&at| at < real(BACKDROP)),
        };
    }

    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let (headlight, brake_light) = (palette.legible(HEADLIGHT), palette.legible(BRAKE));
        canvas.backdrop = self
            .film
            .iter()
            .map(|&(light, brake)| {
                let tint = brake_light.blend(headlight, brake / light.max(f64::MIN_POSITIVE));
                tint.blend(palette.bg, 0.62 * (1.0 - (-4.0 * light).exp()))
            })
            .collect();
        if let Some(at) = self.ambulance {
            let strobe = usize::from(frac(stage.t / 0.26) < 0.5);
            for (k, lamp) in [BRAKE, AZURE].into_iter().enumerate() {
                if let Some(column) = canvas.backdrop.get_mut(cell(at) + (k + strobe) % 2) {
                    *column = lamp.blend(palette.bg, 0.9);
                }
            }
        }
        canvas.mark = vec![self.bullet(stage, palette)];
    }

    fn bullet(&self, _stage: &Stage, palette: Palette) -> Ink {
        Ink::of('◆').fg(palette.legible(ramp(&[CORAL, SUN, MINT], self.flow)))
    }
}
