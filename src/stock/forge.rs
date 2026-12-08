//! Forge: output stokes a forge, the caption glows from ember red to white heat, and waiting quenches it.
//! Every thousand quanta strike a gold ingot, and every twenty-fifth ingot is drawn out into a
//! dagger. Steel held at a white heat for too long burns: its carbon goes up in a fountain of
//! sparks, what is left is grey and crumbling, and a fresh billet goes into the fire.

use std::f64::consts::TAU;

use super::OPUS;
use crate::kit::{GOLD, ICE, STEEL, SUN, TANGERINE, WHITE, bump, chance, hash, lag, pick, ramp};
use crate::paint::{Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Forge",
    blurb: "output stokes a forge",
    credit: OPUS,
    needs: Glyphs::BASE,
    listens: false,
    summon: |_| Box::<Forge>::default(),
};

const BLACKBODY: [Rgb; 6] = [
    Rgb(40.0, 8.0, 8.0),
    Rgb(140.0, 22.0, 12.0),
    Rgb(225.0, 60.0, 20.0),
    TANGERINE,
    SUN,
    Rgb(255.0, 250.0, 225.0),
];
const SHADES: [char; 4] = ['░', '▒', '▓', '█'];
/// Quanta per gold ingot, and the seconds its glow lasts.
const INGOT_QUANTA: u64 = 1000;
const INGOT: f64 = 1.5;
/// Ingots per dagger, and the seconds its gleam lasts.
const DAGGER: u64 = 25;
const GLEAM: f64 = 2.5;
/// The workpiece's temperature past which steel burns, the seconds it stands it, the seconds it
/// then sparks, and the seconds its ruin lies on the anvil.
const WHITE_HEAT: f64 = 2.0;
const BURN: f64 = 60.0;
const SPARKLE: f64 = 2.5;
const RUIN: f64 = 2.0;
/// Seconds the steam takes to clear off the quenched caption.
const QUENCH: f64 = 1.5;

#[derive(Default)]
struct Forge {
    /// A half-second running average of the quantum rate.
    heat: f64,
    /// The workpiece's temperature, trailing the heat by about four seconds.
    work: f64,
    /// When the last ingot was struck, and the last dagger drawn.
    struck: Option<f64>,
    drawn: Option<f64>,
    /// Seconds the workpiece has stood at a white heat, and when it last burned.
    scorch: f64,
    burnt: Option<f64>,
}

impl Shader for Forge {
    fn tick(&mut self, stage: &Stage) {
        let fire = if stage.busy() {
            stage.flow(/*window*/ 0.25) / 100.0
        } else {
            0.0
        };
        self.heat = lag(self.heat, fire, /*tau*/ 0.5);
        self.work = lag(self.work, self.heat, /*tau*/ 4.0);
        let before = stage.quanta - u64::from(stage.fresh());
        let ingots = stage.quanta / INGOT_QUANTA;
        if ingots > before / INGOT_QUANTA {
            self.struck = Some(stage.t);
            if ingots.is_multiple_of(DAGGER) {
                self.drawn = Some(stage.t);
            }
        }
        if self.work > WHITE_HEAT {
            self.scorch += TICK_SECS;
        } else {
            self.scorch = lag(self.scorch, 0.0, /*tau*/ 6.0);
        }
        if self.scorch > BURN {
            (self.scorch, self.burnt) = (0.0, Some(stage.t));
        }
        // the ruin is thrown out, and the next billet goes in cold
        if self
            .burnt
            .is_some_and(|at| (SPARKLE..SPARKLE + RUIN).contains(&(stage.t - at)))
        {
            (self.heat, self.work) = (0.0, 0.0);
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss,
        reason = "Clock buckets and nonnegative heat deliberately select integer noise/shade samples; caption coordinates are approximate visual scalars and allocated-slice indices fit i64."
    )]
    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let t = stage.t;
        let flicker = (t / 0.064).floor() as i64;
        canvas.tail = (0..3)
            .map(|j| {
                if stage.busy() && chance(3 * flicker + j, 3.0 * (self.heat - 0.85)) {
                    Ink::of(pick(5 * flicker + j, &['·', '*', '\'']))
                        .fg(pick(7 * flicker + j, &[SUN, WHITE, TANGERINE]))
                } else {
                    Ink::of(' ')
                }
            })
            .collect();
        if !stage.busy() {
            // Steam boils off the letters the moment waiting begins.
            let steam = if t > stage.spell_t {
                QUENCH - stage.spell_t
            } else {
                0.0
            };
            let banked = STEEL.blend(palette.grey(/*alpha*/ 0.6), /*alpha*/ 0.35);
            canvas.mark =
                vec![Ink::of('░').fg(ramp(&BLACKBODY, 0.2 + 0.1 * (TAU * t / 3.0).sin()))];
            canvas.letters = stage.letters(|i, _| {
                let i = i as i64;
                if QUENCH * hash(97 * i + stage.captions) < steam {
                    Ink::of(if (i + flicker) % 2 == 0 { '░' } else { '▒' }).fg(ICE)
                } else {
                    Ink::default().fg(banked)
                }
            });
            return;
        }
        if let Some(age) = self
            .burnt
            .map(|at| t - at)
            .filter(|age| *age < SPARKLE + RUIN)
        {
            let sparkling = age < SPARKLE;
            let scale = palette.grey(/*alpha*/ 0.4);
            canvas.tail = (0..6)
                .map(|j| {
                    if sparkling && chance(11 * flicker + j, /*odds*/ 0.7) {
                        Ink::of(pick(5 * flicker + j, &['·', '*', '\'', '✶']))
                            .fg(pick(7 * flicker + j, &[SUN, WHITE, WHITE]))
                            .bold(true)
                    } else {
                        Ink::of(' ')
                    }
                })
                .collect();
            canvas.mark = vec![if sparkling {
                Ink::of('█').fg(ramp(&BLACKBODY, /*x*/ 1.0)).bold(true)
            } else {
                Ink::of('░').fg(scale)
            }];
            canvas.letters = stage.letters(|i, _| {
                let i = i as i64;
                if sparkling {
                    // its carbon burns out of it in sparks
                    let spark = chance(53 * i + flicker, /*odds*/ 0.3);
                    Ink::default()
                        .fg(if spark {
                            palette.legible(WHITE)
                        } else {
                            ramp(&BLACKBODY, /*x*/ 0.92)
                        })
                        .bold(spark)
                } else {
                    Ink::default().fg(scale.blend(palette.bg, 0.45 + 0.55 * hash(31 * i + 7)))
                }
            });
            return;
        }
        if let Some(age) = self.drawn.map(|at| t - at).filter(|age| *age < GLEAM) {
            let steel = palette.legible(ICE).blend(STEEL, 1.0 - age / GLEAM);
            canvas.mark = vec![Ink::of('†').fg(palette.legible(WHITE)).bold(true)];
            canvas.letters = stage.letters(|i, _| {
                // the light runs down the new blade
                let gleam = bump(i as f64 - 24.0 * age, /*width*/ 3.0);
                Ink::default()
                    .fg(palette.legible(WHITE).blend(steel, gleam))
                    .bold(true)
            });
            return;
        }
        if let Some(age) = self.struck.map(|at| t - at).filter(|age| *age < INGOT) {
            let tone = GOLD.blend(ramp(&BLACKBODY, /*x*/ 0.6), 1.0 - age / INGOT);
            canvas.mark = vec![Ink::of('■').fg(GOLD).bold(true)];
            canvas.letters = stage.letters(|_, _| Ink::default().fg(tone).bold(true));
            return;
        }
        let reach = stage.caption.len() as f64 + 6.0;
        let flare = (t / 0.2).floor() as i64;
        let shade = SHADES[((4.0 * self.heat).floor().max(0.0) as usize).min(SHADES.len() - 1)];
        canvas.mark = vec![
            Ink::of(shade)
                .fg(ramp(&BLACKBODY, 0.2 + 0.8 * self.heat))
                .bold(true),
        ];
        canvas.letters = stage.letters(|i, _| {
            let i = i as i64;
            let flared = if chance(131 * i + flare, /*odds*/ 0.04) {
                0.3
            } else {
                0.0
            };
            let glow =
                self.heat * (1.0 - i as f64 / reach) * (0.85 + 0.3 * hash(977 * i + flicker))
                    + flared;
            Ink::default()
                .fg(ramp(&BLACKBODY, 0.25 + 0.75 * glow))
                .bold(glow > 0.6)
        });
    }

    fn bullet(&self, _stage: &Stage, _palette: Palette) -> Ink {
        Ink::of('▪').fg(ramp(&BLACKBODY, 0.15 + self.work))
    }
}
