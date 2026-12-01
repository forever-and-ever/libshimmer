//! Duck: a rubber duck on a pond in the tail, hearing you out. The work is the current: the water
//! runs past and the duck paddles into it, bobbing, and quacks when the caption changes, as one
//! who has followed the argument. In a wait it turns to face the text and tilts its head. Between
//! bouts it sleeps.

use super::FABLE;
use crate::Spell;
use crate::kit::{AZURE, CYAN, Rng, SUN, TANGERINE, cell, frac, hash, noise, real, salt};
use crate::paint::{Ink, Palette};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Duck",
    blurb: "a rubber duck hears you out",
    credit: FABLE,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Duck::new(seed)),
};

/// Cells of pond, and of duck.
const POND: usize = 10;
const DUCK: usize = 4;

struct Duck {
    seed: i64,
    rng: Rng,
    /// How far the water has run past.
    current: f64,
    /// Seconds of quack left, and the caption last quacked at.
    quack: f64,
    heard: i64,
}

impl Duck {
    fn new(seed: u64) -> Self {
        Self {
            seed: seed.cast_signed(),
            rng: Rng::new(seed),
            current: 0.0,
            quack: 0.0,
            heard: 0,
        }
    }

    /// The duck, tail to bill or bill to tail, and which of its cells is the bill.
    fn pose(&self, stage: &Stage) -> ([char; DUCK], usize) {
        let up = |beats: f64| frac(beats) < 0.5;
        match stage.spell {
            Spell::Idle => (['\\', '_', 'u', '>'], 3),
            Spell::Wait => (
                ['<', if up(stage.t / 2.8) { 'o' } else { '°' }, '_', '/'],
                0,
            ),
            Spell::Busy => {
                let head = if up(0.9 * self.current) { 'o' } else { '°' };
                (
                    ['\\', '_', head, if self.quack > 0.0 { '<' } else { '>' }],
                    3,
                )
            }
        }
    }
}

impl Shader for Duck {
    fn tick(&mut self, stage: &Stage) {
        let pace = match stage.spell {
            Spell::Busy => 0.6 + 2.0 * (stage.flow(/*window*/ 0.8) / 100.0).min(2.0),
            Spell::Wait => 0.25,
            Spell::Idle => 0.1,
        };
        self.current += TICK_SECS * pace;
        self.quack = (self.quack - TICK_SECS).max(0.0);
        // it quacks at a new caption, and now and then at nothing
        if stage.captions != self.heard || stage.busy() && self.rng.chance(TICK_SECS / 7.0) {
            self.heard = stage.captions;
            self.quack = 0.45;
        }
    }

    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let water = |wave: f64| palette.legible(AZURE).blend(palette.bg, 0.45 + 0.4 * wave);
        let berth = cell(
            real(POND - DUCK + 1) * (0.5 + 0.49 * (0.23 * stage.t + 6.0 * hash(self.seed)).sin()),
        )
        .min(POND - DUCK);
        let (duck, bill) = self.pose(stage);
        let asleep = stage.spell == Spell::Idle;
        canvas.tail = std::iter::once(Ink::default())
            .chain((0..POND).map(|k| {
                match k.checked_sub(berth) {
                    Some(part) if part < DUCK => Ink::of(duck[part])
                        .fg(palette.legible(if part == bill { TANGERINE } else { SUN }))
                        .bold(true),
                    Some(DUCK) if asleep && frac(stage.t / 3.0) < 0.5 => {
                        Ink::of('z').fg(palette.grey(0.5))
                    }
                    _ => {
                        let wave = noise(0.55 * real(k) + self.current, self.seed);
                        let glyph = if wave > 0.62 {
                            '≈'
                        } else if wave > 0.38 {
                            '~'
                        } else {
                            '_'
                        };
                        Ink::of(glyph).fg(water(wave))
                    }
                }
            }))
            .collect();
        // the pond's light plays on the caption
        canvas.letters = stage.letters(|i, _| {
            let wave = noise(0.4 * real(i) + 0.6 * self.current, self.seed ^ salt(1));
            Ink::default().fg(palette.legible(CYAN).blend(palette.fg, 0.3 * wave))
        });
        canvas.mark = vec![Ink::of('≈').fg(water(0.6))];
    }

    fn bullet(&self, _stage: &Stage, palette: Palette) -> Ink {
        Ink::of('o').fg(palette.legible(SUN)).bold(true)
    }
}
