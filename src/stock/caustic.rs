//! Caustic: sunlight on the floor of a pool. Rays fall through a rippled surface, each bent a
//! little by the slope it meets, and where neighbors cross the light piles up into bright lines
//! that are born in pairs and die in pairs. The work is the wind: calm water only dapples, and a
//! breeze folds the dapples into caustics that race along the caption and the line behind it.

use std::array::from_fn;
use std::f64::consts::TAU;

use super::FABLE;
use crate::kit::{CYAN, ICE, WHITE, cell, hash, lag, ramp, real, salt, smooth};
use crate::paint::{BACKDROP, Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Caustic",
    blurb: "light folds on a pool floor",
    credit: FABLE,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Caustic::new(seed)),
};

/// The surface's waves: the columns each spans, and how strongly it focuses in a full wind, where
/// a sum past 1 folds the light.
const WAVES: [(f64, f64); 5] = [
    (23.0, 0.35),
    (13.0, 0.4),
    (7.5, 0.45),
    (4.6, 0.4),
    (3.1, 0.3),
];
/// Rays a column sends down, and the columns of surface beyond each end that still light the floor.
const RAYS: usize = 12;
const MARGIN: usize = 8;
const DEEP: Rgb = Rgb(18.0, 70.0, 120.0);
const SHALLOW: Rgb = Rgb(60.0, 180.0, 215.0);
const FOAM: Rgb = Rgb(215.0, 248.0, 255.0);

struct Caustic {
    seed: i64,
    time: f64,
    wind: f64,
}

impl Caustic {
    fn new(seed: u64) -> Self {
        Self {
            seed: seed.cast_signed(),
            time: 0.0,
            wind: 0.3,
        }
    }

    /// The light on each column of the floor, 1 on average.
    fn floor(&self) -> [f64; BACKDROP] {
        // each wave's number, the farthest it throws a ray, and its phase; deep water runs long
        // waves faster
        let waves: [(f64, f64, f64); 5] = from_fn(|j| {
            let (length, focus) = WAVES[j];
            let number = TAU / length;
            let heading = if j % 2 == 0 { 1.0 } else { -1.0 };
            let phase = heading * 2.2 * number.sqrt() * self.time
                + TAU * hash(self.seed.wrapping_add(salt(j)));
            (number, self.wind * focus / number, phase)
        });
        let mut light = [0.0; BACKDROP];
        for ray in 0..(BACKDROP + 2 * MARGIN) * RAYS {
            let x = real(ray) / real(RAYS) - real(MARGIN);
            let lands = x + waves
                .iter()
                .map(|&(number, throw, phase)| throw * (number * x - phase).cos())
                .sum::<f64>();
            // a ray lights the two columns whose middles it falls between
            let left = (lands - 0.5).floor();
            let share = lands - 0.5 - left;
            for (column, weight) in [(left, 1.0 - share), (left + 1.0, share)] {
                if (0.0..real(BACKDROP)).contains(&column) {
                    light[cell(column)] += weight / real(RAYS);
                }
            }
        }
        light
    }
}

impl Shader for Caustic {
    fn tick(&mut self, stage: &Stage) {
        let work = stage.flow(/*window*/ 0.8) / 100.0;
        let wind = if stage.busy() {
            0.3 + 0.7 * work.min(1.0) + 0.25 * work.max(1.0).ln()
        } else {
            0.3
        };
        self.wind = lag(self.wind, wind, 1.2);
        self.time += TICK_SECS * (0.6 + 0.5 * self.wind);
    }

    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let floor = self
            .floor()
            .map(|light| smooth(0.3, 0.95, 1.0 - (-0.7 * light).exp()));
        canvas.backdrop = floor
            .iter()
            .map(|&level| {
                ramp(&[DEEP, SHALLOW, FOAM], level).blend(palette.bg, 0.16 + 0.34 * level)
            })
            .collect();
        let stops = [Rgb(70.0, 120.0, 160.0), CYAN, ICE, WHITE].map(|stop| palette.legible(stop));
        canvas.letters = stage.letters(|i, _| {
            let level = floor[(i + 2).min(BACKDROP - 1)];
            Ink::default().fg(ramp(&stops, level)).bold(level > 0.78)
        });
        canvas.mark = vec![Ink::of('≋').fg(ramp(&stops, floor[0]))];
    }

    fn bullet(&self, _stage: &Stage, palette: Palette) -> Ink {
        Ink::of('≋').fg(palette.legible(CYAN))
    }
}
