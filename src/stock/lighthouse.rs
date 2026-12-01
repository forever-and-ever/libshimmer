//! Lighthouse: a lamp turns beside the caption at its own unhurried period, whatever the work. Seen
//! from above, its beam meets the line of text at the lamp's foot, crosses it slowly there, and
//! races away as the angle flattens, wider and fainter with distance. Each light has a character
//! from its seed: a period, and one, two or three lens panels that flash in a group. The work is
//! only the weather: it thickens the air the beam crosses and roughens the sea.

use std::f64::consts::{PI, TAU};

use super::FABLE;
use crate::kit::{Rng, STEEL, lag, noise, real, smooth};
use crate::paint::{BACKDROP, Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Lighthouse",
    blurb: "a beam keeps sweeping the dark",
    credit: FABLE,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Lighthouse::new(seed)),
};

/// The lamp's distance from the line, in columns, and the half-width of its beam in clear air, in
/// radians.
const OFFING: f64 = 7.0;
const BEAM: f64 = 0.085;
/// The angle between lens panels.
const PANEL: f64 = 0.6;
const LAMP: Rgb = Rgb(255.0, 238.0, 196.0);
const NIGHT: Rgb = Rgb(36.0, 52.0, 96.0);

struct Lighthouse {
    seed: i64,
    /// Seconds to a turn, and the lens's panels.
    period: f64,
    panels: usize,
    turn: f64,
    fog: f64,
    /// The sea's own time.
    swell: f64,
}

impl Lighthouse {
    fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        Self {
            seed: seed.cast_signed(),
            period: 5.0 + real(rng.below(4)),
            panels: 1 + rng.below(3),
            turn: TAU * rng.unit(),
            fog: 0.12,
            swell: 0.0,
        }
    }

    /// How brightly the lamp lights `column`, counted from its foot.
    fn light(&self, column: f64) -> f64 {
        let bearing = (column / OFFING).atan();
        let width = BEAM * (1.0 + 2.5 * self.fog);
        let far = (1.0 + (column / OFFING).powi(2)).powf(-0.35);
        (0..self.panels)
            .map(|panel| {
                let off = (self.turn + PANEL * real(panel) - bearing + PI).rem_euclid(TAU) - PI;
                let lobe = |width: f64| (-(off / width).powi(2)).exp();
                // the beam, and the air it lights around itself
                far * (lobe(width) + 0.5 * self.fog * lobe(5.0 * width))
            })
            .fold(0.0, f64::max)
            .min(1.0)
    }
}

impl Shader for Lighthouse {
    fn tick(&mut self, stage: &Stage) {
        let fog = if stage.busy() {
            0.15 + 0.5 * (stage.flow(/*window*/ 0.8) / 100.0).min(1.5)
        } else {
            0.12
        };
        self.fog = lag(self.fog, fog, 2.0);
        self.turn = (self.turn + TAU * TICK_SECS / self.period) % TAU;
        self.swell += TICK_SECS * (0.4 + 2.0 * self.fog);
    }

    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let night = NIGHT.blend(palette.bg, 0.22);
        canvas.backdrop = (0..BACKDROP)
            .map(|column| LAMP.blend(night, 0.55 * self.light(real(column))))
            .collect();
        let lamp = palette.legible(LAMP);
        canvas.letters = stage.letters(|i, _| {
            let column = real(i + 2);
            let light = self.light(column);
            // the sea glints where a crest catches what light there is
            let glint = smooth(0.74, 0.9, noise(0.9 * column - 1.5 * self.swell, self.seed));
            let sea = palette
                .legible(STEEL)
                .blend(palette.grey(0.5), 0.45 + 0.4 * glint);
            Ink::default().fg(lamp.blend(sea, light)).bold(light > 0.55)
        });
        canvas.mark = vec![Ink::of('♜').fg(lamp.blend(palette.grey(0.45), self.light(0.0)))];
    }

    fn bullet(&self, _stage: &Stage, palette: Palette) -> Ink {
        let light = self.light(0.0);
        Ink::of('•')
            .fg(palette.legible(LAMP).blend(palette.grey(0.45), light))
            .bold(light > 0.55)
    }
}
