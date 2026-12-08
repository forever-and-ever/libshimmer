//! Supernova: a star condenses from the output and burns as hot as the work that feeds it, red on
//! a trickle, gold at a steady pace, blue-white on a torrent. Its light reaches farther along the
//! caption as it swells, and it throbs as its fuel runs out. How it dies was settled by how hot it
//! burned. A mild star sheds a slow shell and shrinks to a white dwarf; a hot one blows, its shock
//! front crossing the caption, and leaves a pulsar sweeping its beam; the fiercest leaves a black
//! hole, which drags the nearest letters dark. The next star condenses from what the work brings
//! then. While the host waits the star cools and twinkles.
//!
//! A remnant has a story of its own. A torrent that falls on a white dwarf before the next star
//! has outshone it carries it past the Chandrasekhar limit: it detonates, as bright as any such
//! detonation ever is, and leaves nothing. A pulsar spins down as it ages. And a black hole left
//! alone long enough evaporates: it shrinks, whitens, and goes with a pop.

use std::f64::consts::TAU;

use super::OPUS;
use crate::kit::{
    AZURE, CORAL, CYAN, ICE, MINT, Rng, SUN, TANGERINE, VIOLET, WHITE, bump, frac, lag, noise,
    ramp, real, smooth,
};
use crate::paint::{Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Supernova",
    blurb: "a star grows with output, then blows",
    credit: OPUS,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Supernova::new(seed)),
};

/// A star's color by its heat, and the heat of the last, in hundreds of quanta a second.
const STELLAR: [Rgb; 7] = [CORAL, TANGERINE, SUN, ICE, CYAN, AZURE, VIOLET];
const HOTTEST: f64 = 2.4;
const STARS: [char; 7] = ['·', '✦', '✶', '✷', '✸', '✹', '✺'];
/// Quanta a middling star burns for each half a unit of heat past none: a hot star burns more
/// fuel, and still faster.
const FUEL: f64 = 350.0;
/// The mean heat below which a star dies a white dwarf, and above which it leaves a black hole.
const MILD: f64 = 0.45;
const FIERCE: f64 = 1.25;
/// The share of its fuel a star burns before it outshines the remnant it condensed around, and
/// the share past which it throbs.
const PROTOSTAR: f64 = 0.1;
const UNSTABLE: f64 = 0.7;
/// Seconds a dying star flashes, letters a second its shock front crosses, and seconds a letter
/// takes to fade behind the front.
const FLASH: f64 = 0.25;
const FRONT: f64 = 30.0;
const FADE: f64 = 0.7;
/// Seconds a mild star takes to shrink, letters a second its shell drifts, and seconds the shell
/// lingers.
const SHRINK: f64 = 1.0;
const SHELL: f64 = 8.0;
const LINGER: f64 = 2.2;
/// Seconds a pulsar takes to turn, and letters a second its beam sweeps.
const SPIN: f64 = 0.6;
const BEAM: f64 = 40.0;
/// Seconds in which an aging pulsar's turn doubles.
const SPINDOWN: f64 = 90.0;
/// Hundreds of quanta a second past which matter falling on a white dwarf detonates it.
const CHANDRASEKHAR: f64 = 1.44;
/// Seconds nothing condenses where a white dwarf detonated.
const VOID: f64 = 2.5;
/// Seconds a black hole lasts alone, the last of them in which it visibly shrinks, and the seconds
/// its end flashes.
const HAWKING: f64 = 150.0;
const SHRIVEL: f64 = 6.0;
const POP: f64 = 0.3;

/// What a star leaves.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fate {
    Dwarf,
    Pulsar,
    Hole,
    /// Nothing: a white dwarf detonated, a standard candle.
    Candle,
}

impl Fate {
    /// Seconds a death holds a caption of `width` letters before the next star condenses.
    fn blast(self, width: f64) -> f64 {
        match self {
            Fate::Dwarf => SHRINK,
            Fate::Pulsar | Fate::Hole => width / FRONT,
            Fate::Candle => width / FRONT + VOID,
        }
    }
}

/// A star's death: when, what it left, and how hot it burned at the last.
#[derive(Clone, Copy)]
struct Death {
    at: f64,
    fate: Fate,
    heat: f64,
}

struct Supernova {
    seed: i64,
    rng: Rng,
    /// The star's heat: the quantum rate in hundreds a second, smoothed.
    heat: f64,
    /// How brightly it shines, from a waiting star's glimmer to 1.
    shine: f64,
    /// The share of its fuel the star has burned, and the heat it burned it at, summed.
    burnt: f64,
    tempered: f64,
    /// The quanta this star burns for each half a unit of heat.
    fuel: f64,
    /// The throb's phase in turns.
    throb: f64,
    /// The latest death.
    death: Option<Death>,
}

/// The color of a star at `heat`.
fn hue(heat: f64) -> Rgb {
    ramp(&STELLAR, heat / HOTTEST)
}

/// The turns a pulsar has made `since` seconds after its birth, each slower than the last.
fn turns(since: f64) -> f64 {
    SPINDOWN / SPIN * (1.0 + since / SPINDOWN).ln()
}

impl Supernova {
    fn new(seed: u64) -> Self {
        Self {
            seed: seed.cast_signed(),
            rng: Rng::new(seed),
            heat: 0.0,
            shine: 0.3,
            burnt: 0.0,
            tempered: 0.0,
            fuel: FUEL,
            throb: 0.0,
            death: None,
        }
    }

    /// How unstable the star is, from 0 to 1 as its fuel runs out.
    fn unrest(&self) -> f64 {
        smooth(UNSTABLE, 1.0, self.burnt)
    }

    /// The star's glyph: larger as it burns, flinching as it throbs and as it twinkles in wait.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "The burnt share is in [0, 1]; flooring its scaled value deliberately selects a glyph, clamped to the last."
    )]
    fn star(&self, stage: &Stage) -> char {
        let size = ((self.burnt * real(STARS.len())) as usize).min(STARS.len() - 1);
        let flinch = if stage.busy() {
            self.unrest() > 0.0 && (TAU * self.throb).sin() < -0.4
        } else {
            noise(stage.t * 1.5, self.seed.wrapping_add(1)) < 0.35
        };
        STARS[size.saturating_sub(usize::from(flinch))]
    }
}

impl Shader for Supernova {
    fn tick(&mut self, stage: &Stage) {
        let busy = stage.busy();
        let flow = if busy {
            stage.flow(/*window*/ 0.5) / 100.0
        } else {
            0.0
        };
        self.heat = lag(self.heat, flow, /*tau*/ 1.2);
        self.shine = lag(self.shine, if busy { 1.0 } else { 0.3 }, /*tau*/ 0.5);
        self.throb = frac(self.throb + TICK_SECS * (1.2 + 5.0 * self.unrest()));
        let width = real(stage.caption.len());
        let dying = self
            .death
            .is_some_and(|death| stage.t - death.at < death.fate.blast(width));
        if !busy || dying {
            return;
        }
        let dwarf =
            self.burnt < PROTOSTAR && self.death.is_some_and(|death| death.fate == Fate::Dwarf);
        if dwarf && stage.flow(/*window*/ 2.0 * TICK_SECS) > 100.0 * CHANDRASEKHAR {
            self.death = Some(Death {
                at: stage.t,
                fate: Fate::Candle,
                heat: HOTTEST / 2.0,
            });
            (self.burnt, self.tempered) = (0.0, 0.0);
            return;
        }
        let burn = f64::from(stage.fresh()) / (self.fuel * (0.5 + self.heat));
        self.burnt += burn;
        self.tempered += self.heat * burn;
        if self.burnt >= 1.0 {
            // a star near a threshold may fall either side of it
            let temper = self.tempered / self.burnt * (0.8 + 0.4 * self.rng.unit());
            self.death = Some(Death {
                at: stage.t,
                fate: if temper < MILD {
                    Fate::Dwarf
                } else if temper < FIERCE {
                    Fate::Pulsar
                } else {
                    Fate::Hole
                },
                heat: self.heat,
            });
            self.burnt = 0.0;
            self.tempered = 0.0;
            self.fuel = FUEL * (0.8 + 0.4 * self.rng.unit());
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "A shrinking star's age is nonnegative; flooring its scaled value deliberately selects a glyph, and one past the first is the dwarf."
    )]
    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let t = stage.t;
        let width = real(stage.caption.len());
        let unlit = palette.grey(/*alpha*/ 0.45);
        // a star's light on letter i: brighter and farther-reaching the more it has burned
        let light = |burnt: f64, i: f64| {
            let reach = 3.0 + (0.9 * width + 3.0) * burnt;
            (0.45 + 0.55 * burnt) * (-(i + 0.5) / reach).exp()
        };
        let swell = 1.0 + 0.3 * self.unrest() * (TAU * self.throb).sin();
        let lit = self.shine * swell * smooth(0.0, PROTOSTAR, self.burnt);
        let living = |i: f64| {
            // its surface seethes, the grain streaming outward
            let grain = 0.8 + 0.4 * noise(0.6 * i - 2.5 * t, self.seed);
            (lit * grain * light(self.burnt, i)).min(1.0)
        };
        // the remnant holds the mark until the next star outshines it
        let remnant = self.death.filter(|_| self.burnt < PROTOSTAR);
        let fading = 1.0 - self.burnt / PROTOSTAR;
        canvas.mark = vec![match remnant {
            None => Ink::of(self.star(stage))
                .fg(hue(self.heat).blend(palette.bg, 0.4 + 0.6 * self.shine))
                .bold(true),
            Some(Death { at, fate, heat }) => {
                let since = t - at;
                match fate {
                    Fate::Dwarf => match STARS.len().checked_sub(1 + (since / 0.15) as usize) {
                        Some(size) => Ink::of(STARS[size]).fg(hue(heat)).bold(true),
                        None => Ink::of('•').fg(WHITE.blend(unlit, 0.4 + 0.6 * fading)),
                    },
                    _ if since < FLASH => Ink::of('✺')
                        .fg(WHITE)
                        .bg(WHITE.blend(palette.bg, /*alpha*/ 0.3))
                        .bold(true),
                    Fate::Pulsar if since < fate.blast(width) => Ink::of('✺').fg(SUN).bold(true),
                    Fate::Pulsar => Ink::of(if frac(turns(since)) < 0.5 {
                        '•'
                    } else {
                        '·'
                    })
                    .fg(CYAN)
                    .bold(true),
                    Fate::Hole if since < fate.blast(width) => Ink::of('✺').fg(VIOLET).bold(true),
                    Fate::Hole => match (HAWKING - since) / SHRIVEL {
                        left if left > 1.0 => Ink::of('●')
                            .fg(palette.bg)
                            .bg(VIOLET.blend(palette.bg, /*alpha*/ 0.7)),
                        // the smaller the hole, the hotter it shines
                        left if left > 0.0 => Ink::of(['·', '•', '●'][(3.0 * left) as usize])
                            .fg(VIOLET.blend(WHITE, left)),
                        left if left > -POP / SHRIVEL => Ink::of('✧').fg(WHITE).bold(true),
                        _ => Ink::of(' '),
                    },
                    Fate::Candle if since < width / FRONT => Ink::of('✺').fg(WHITE).bold(true),
                    Fate::Candle => Ink::of(' '),
                }
            }
        }];
        let star = hue(self.heat).blend(WHITE, /*alpha*/ 0.7);
        canvas.letters = stage.letters(|i, _| {
            let i = real(i);
            let level = living(i);
            let lit = Ink::default().fg(star.blend(unlit, level));
            let Some(Death { at, fate, heat }) = self.death else {
                return lit.bold(level > 0.75);
            };
            let since = t - at;
            let last = hue(heat).blend(WHITE, /*alpha*/ 0.7);
            let last = last.blend(unlit, light(1.0, i));
            if fate == Fate::Dwarf {
                // the old light dies away as the shell drifts off, widening and thinning
                let gone = smooth(0.0, SHRINK, since);
                let shell = (1.0 - since / LINGER).max(0.0)
                    * bump(i - SHELL * since, 2.0 + 0.3 * SHELL * since);
                let fg = star.blend(unlit, level).blend(last, gone);
                return Ink::default()
                    .fg(MINT.blend(fg, 0.8 * shell))
                    .bold(level > 0.75 && gone > 0.5);
            }
            let behind = since - i / FRONT;
            if behind < 0.0 {
                return Ink::default().fg(last).bold(true);
            }
            let front = match fate {
                Fate::Hole => VIOLET,
                Fate::Candle => SUN,
                _ => ICE,
            }
            .blend(WHITE, 0.5);
            let glow = (1.0 - behind / FADE).max(0.0);
            let mut fg = front.blend(star.blend(unlit, level), glow);
            let held = if remnant.is_some() {
                fading * smooth(0.0, 0.6, since - fate.blast(width))
            } else {
                0.0
            };
            match fate {
                Fate::Pulsar => {
                    // the beam sweeps past once a turn
                    let beam = (-i / 10.0).exp()
                        * bump(i - BEAM * SPIN * frac(turns(since)), /*width*/ 2.5);
                    fg = CYAN.blend(fg, 0.5 * held * beam);
                }
                Fate::Hole => {
                    // the hole drags the nearest letters dark, the less the less is left of it
                    let drag = VIOLET.blend(palette.bg, /*alpha*/ 0.35);
                    let pull = held * smooth(0.0, SHRIVEL, HAWKING - since);
                    fg = drag.blend(fg, 0.6 * pull * (-i / 3.5).exp());
                }
                Fate::Dwarf | Fate::Candle => {}
            }
            let ink = Ink::default().fg(fg).bold(behind < 0.3 || level > 0.75);
            match fate {
                Fate::Hole if behind < 1.6 => {
                    ink.bg(VIOLET.blend(palette.bg, 0.25 * (1.0 - behind / 1.6)))
                }
                Fate::Candle if behind < 0.8 => {
                    ink.bg(WHITE.blend(palette.bg, 0.3 * (1.0 - behind / 0.8)))
                }
                _ => ink,
            }
        });
    }

    fn bullet(&self, stage: &Stage, palette: Palette) -> Ink {
        let twinkle = noise(stage.t * 1.2, self.seed.wrapping_add(2));
        Ink::of('✦').fg(hue(self.heat).blend(palette.bg, 0.5 + 0.5 * twinkle))
    }
}
