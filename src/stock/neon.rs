//! Neon: the caption is a neon sign, each word a tube, and every new caption a sign of other
//! gases. One letter is always on its way out, and each fails in its own way: it flickers out,
//! buzzes, or sags and recovers.

use super::OPUS;
use crate::kit::{
    AZURE, CORAL, CYAN, Lottery, MAGENTA, MINT, PINK, SUN, TANGERINE, VIOLET, WHITE, bump, chance,
    frac, hash, noise, pick, real,
};
use crate::paint::{Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Neon",
    blurb: "a neon sign with a failing tube",
    credit: OPUS,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| {
        Box::new(Neon {
            seed: seed.cast_signed(),
        })
    },
};

/// The signs: the tubes a caption's words take in turn.
const SIGNS: [&[Rgb]; 6] = [
    &[PINK, CYAN],
    &[TANGERINE, AZURE],
    &[MAGENTA, MINT],
    &[SUN, PINK],
    &[CYAN, VIOLET],
    &[CORAL, SUN, CYAN],
];
/// Seconds each faulty letter lasts, and the share of them it spends dark at the end.
const FAULT: f64 = 6.0;
const DARK: f64 = 0.93;
/// A power surge flares the sign, which then ignites again.
const SURGE: Lottery = Lottery {
    every: 15.0,
    odds: 0.33,
    span: 3.0,
    seed: 41,
};

/// How a faulty letter fails.
#[derive(Clone, Copy)]
enum Failing {
    /// It flickers ever more often, then goes dark.
    Out,
    /// It buzzes at half its glow.
    Buzz,
    /// Its glow sags and recovers.
    Sag,
    /// It holds, this once.
    Not,
}

/// The order a sign's letters ignite in.
#[derive(Clone, Copy)]
enum Ignition {
    Forth,
    Back,
    Scattered,
}

struct Neon {
    seed: i64,
}

impl Shader for Neon {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_possible_wrap,
        reason = "Neon noise deliberately samples whole clock buckets and nonnegative hash-selected letters; allocated-slice indices fit i64."
    )]
    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let t = stage.t;
        let busy = stage.busy();
        let width = stage.caption.len();
        let flicker = (t / TICK_SECS).round() as i64;
        let sign = pick(self.seed.wrapping_add(17 * stage.captions), &SIGNS);
        let cycle = (t / FAULT).floor() as i64;
        let fault = frac(t / FAULT);
        let faulty = (hash(13 * cycle + 1) * real(width)) as usize;
        let failing = pick(
            self.seed.wrapping_add(29 * cycle),
            &[
                Failing::Out,
                Failing::Out,
                Failing::Buzz,
                Failing::Sag,
                Failing::Not,
            ],
        );
        // a surge puts the sign out, and it ignites again as a new caption does, in an order of
        // its own
        let surge = SURGE.at(t);
        let (warmth, order) = match surge {
            Some(surge) if 3.0 * surge - 0.5 < stage.caption_t => {
                (3.0 * surge - 0.5, 31 * (t / SURGE.every).floor() as i64)
            }
            _ => (stage.caption_t, 37 * stage.captions),
        };
        let ignition = pick(
            self.seed.wrapping_add(order),
            &[
                Ignition::Forth,
                Ignition::Forth,
                Ignition::Back,
                Ignition::Scattered,
            ],
        );
        canvas.mark = vec![
            Ink::of('◉')
                .fg(if busy { sign[0] } else { VIOLET })
                .bold(true),
        ];
        let mut word = 0;
        canvas.letters = stage.letters(|i, letter| {
            if letter == " " {
                word += 1;
                return Ink::default();
            }
            if warmth < 0.0 {
                return Ink::default()
                    .fg(WHITE)
                    .bg(WHITE.blend(palette.bg, /*alpha*/ 0.2))
                    .bold(true);
            }
            let tube = if busy {
                sign[word % sign.len()]
            } else {
                VIOLET
            };
            let index = i as i64;
            let place = match ignition {
                Ignition::Forth => real(i),
                Ignition::Back => real(width - 1 - i),
                Ignition::Scattered => real(width) * hash(11 * index + order),
            };
            let ignites = 0.06 * place + 0.1 * hash(7 * stage.captions + index);
            let lit = warmth > ignites + 0.25
                || warmth > ignites && chance(13 * index + flicker, /*odds*/ 0.5);
            let glow = if !lit {
                0.0
            } else if i != faulty {
                1.0
            } else {
                match failing {
                    Failing::Out => f64::from(
                        fault < DARK && !chance(7 * index + 3 * flicker, 0.8 * fault * fault),
                    ),
                    Failing::Buzz if (0.25..DARK).contains(&fault) && flicker % 2 == 0 => 0.45,
                    Failing::Sag => 1.0 - 0.8 * bump(fault - 0.6, /*width*/ 0.35),
                    Failing::Buzz | Failing::Not => 1.0,
                }
            };
            // the gas hums, each tube to itself
            let hum = 0.85 + 0.3 * noise(1.7 * t + 3.0 * real(word), self.seed);
            let dark = tube.blend(palette.bg, /*alpha*/ 0.22);
            let (bright, halo) = if busy {
                (WHITE.blend(tube, /*alpha*/ 0.2), 0.2)
            } else {
                (tube.blend(palette.bg, /*alpha*/ 0.7), 0.08)
            };
            let ink = Ink::default()
                .fg(bright.blend(dark, glow))
                .bold(busy && glow > 0.6);
            if glow > 0.0 {
                ink.bg(tube.blend(palette.bg, halo * hum * glow))
            } else {
                ink
            }
        });
    }

    fn bullet(&self, stage: &Stage, palette: Palette) -> Ink {
        let sign = pick(self.seed.wrapping_add(17 * stage.captions), &SIGNS);
        Ink::of('◦').fg(sign[0].blend(palette.bg, /*alpha*/ 0.6))
    }
}
