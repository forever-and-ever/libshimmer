//! Koi: one old fish in a pond laid under the caption, seen from above. The work is food: pellets
//! fall between the words, and the koi glides over and takes each one, leaving a ring on the
//! water. Lily pads float over it, so it slides beneath them and out the far side. In a wait it
//! comes to the bank and mouths at the surface; between bouts the lily closes and the koi sleeps
//! in the deep with its head under a pad. The seed breeds the fish: its variety, its length and
//! where its blots fall.

use std::array::from_fn;
use std::f64::consts::{PI, TAU};
use std::iter::repeat_n;

use super::FABLE;
use crate::Spell;
use crate::kit::{PINK, Rng, bump, cell, hash, lag, noise, real, salt, smooth};
use crate::paint::{Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Koi",
    blurb: "an old koi glides under the words",
    credit: FABLE,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Koi::new(seed)),
};

/// Cells of open water past the caption, and the fewest the pond spans.
const REACH: usize = 8;
const POND: usize = 26;
/// Samples of the koi's path kept per cell swum, and as many as the longest koi trails.
const GRAIN: usize = 6;
const PATH: usize = 10 * GRAIN + 1;
/// The radius of the koi's turn, in cells.
const TURN: f64 = 0.9;
const PADS: usize = 5;
/// Pellets the water holds at once, and the seconds one floats before it has sunk.
const AFLOAT: usize = 4;
const SOAK: f64 = 10.0;
/// Cells a second a ring spreads, and the seconds it lasts.
const SPREAD: f64 = 4.5;
const RING: f64 = 2.4;

const WATER: Rgb = Rgb(24.0, 104.0, 140.0);
const FOAM: Rgb = Rgb(215.0, 248.0, 255.0);
const PAD: Rgb = Rgb(40.0, 110.0, 58.0);
const PELLET: Rgb = Rgb(226.0, 178.0, 108.0);
const LILY: Rgb = Rgb(255.0, 176.0, 204.0);
const SHIRO: Rgb = Rgb(246.0, 241.0, 232.0);
const HI: Rgb = Rgb(228.0, 62.0, 34.0);
const SUMI: Rgb = Rgb(26.0, 26.0, 32.0);
const KI: Rgb = Rgb(246.0, 200.0, 60.0);
const AI: Rgb = Rgb(96.0, 128.0, 170.0);

/// A variety of koi.
struct Coat {
    ground: Rgb,
    /// The colors blotted over the ground, later over earlier, each beside how much of the koi it
    /// tends to take.
    blots: &'static [(Rgb, f64)],
    /// Whether the blots keep to the crown of the head.
    crowned: bool,
}

/// Kohaku, sanke, showa, tancho, ogon, ki utsuri and asagi.
const COATS: [Coat; 7] = [
    Coat {
        ground: SHIRO,
        blots: &[(HI, 0.5)],
        crowned: false,
    },
    Coat {
        ground: SHIRO,
        blots: &[(HI, 0.48), (SUMI, 0.3)],
        crowned: false,
    },
    Coat {
        ground: SUMI,
        blots: &[(HI, 0.5), (SHIRO, 0.36)],
        crowned: false,
    },
    Coat {
        ground: SHIRO,
        blots: &[(HI, 2.0)],
        crowned: true,
    },
    Coat {
        ground: KI,
        blots: &[],
        crowned: false,
    },
    Coat {
        ground: SUMI,
        blots: &[(KI, 0.52)],
        crowned: false,
    },
    Coat {
        ground: AI,
        blots: &[(HI, 0.4)],
        crowned: false,
    },
];

struct Pellet {
    /// The blank it floats in, in cells from the left bank.
    at: usize,
    /// Seconds it has soaked.
    age: f64,
}

struct Ring {
    /// Where it began, in cells from the left bank.
    at: f64,
    age: f64,
    strength: f64,
}

struct Koi {
    seed: i64,
    rng: Rng,
    coat: &'static Coat,
    /// Its length in cells.
    length: f64,
    /// Where its nose is, in cells from the left bank; the way the nose points, 0 along the line
    /// and π back along it; and the cells a second it swims.
    nose: f64,
    heading: f64,
    speed: f64,
    /// Where the nose was at every 1/GRAIN of a cell swum, newest first: the body follows it.
    path: [f64; PATH],
    /// Cells swum since the newest of those, and in all.
    slack: f64,
    swum: f64,
    /// How deep it lies: 0 at the surface, 1 asleep.
    depth: f64,
    /// Where it drifts to with nothing to eat, and the seconds it will stay there.
    haunt: f64,
    linger: f64,
    pellets: Vec<Pellet>,
    rings: Vec<Ring>,
    /// The share of the next pellet the work has earned.
    ration: f64,
    /// Captions seen when the pellets last lay in blanks.
    read: i64,
}

/// Pad `j`'s middle, in cells from the left bank, and its half-width. It sways on its stem.
fn pad(seed: i64, j: usize, t: f64) -> (f64, f64) {
    let draw = |k: usize| hash(seed.wrapping_add(salt(97 + 4 * j + k)));
    let sway = 0.35 * (TAU * (t / (6.0 + 3.0 * draw(1)) + draw(2))).sin();
    (
        4.0 + 13.0 * real(j) + 5.0 * draw(0) + sway,
        1.0 + 0.6 * draw(3),
    )
}

/// The pond's width in cells: the caption and the open water past it.
fn pond(stage: &Stage) -> usize {
    (stage.caption.len() + REACH).max(POND)
}

/// How much of a cell's height the koi fills `along` its length, from 0 at the nose to 1 at the
/// tip of the tail, whose fin shows `wag` of itself.
fn girth(along: f64, wag: f64) -> f64 {
    let body = smooth(0.0, 0.07, along) * (1.0 - 0.62 * smooth(0.4, 0.8, along));
    let fin = 0.3 * wag * bump(along - 0.9, 0.1);
    (body + fin) * (1.0 - smooth(0.92, 1.0, along))
}

impl Koi {
    fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let coat = &COATS[rng.below(COATS.len())];
        let length = 7.5 + 2.0 * rng.unit();
        let seed = seed.cast_signed();
        // asleep with its head under the first pad, its body toward open water
        let nose = pad(seed, 0, 0.0).0;
        Self {
            seed,
            rng,
            coat,
            length,
            nose,
            heading: PI,
            speed: 0.0,
            path: from_fn(|j| nose + real(j) / real(GRAIN)),
            slack: 0.0,
            swum: 0.0,
            depth: 1.0,
            haunt: nose,
            linger: 0.0,
            pellets: Vec::new(),
            rings: Vec::new(),
            ration: 0.0,
            read: 0,
        }
    }

    /// Where the koi is `arc` cells back along its path from the nose.
    fn at(&self, arc: f64) -> f64 {
        if arc < self.slack {
            self.nose + (self.path[0] - self.nose) * arc / self.slack
        } else {
            let back = (arc - self.slack) * real(GRAIN);
            let j = cell(back).min(PATH - 2);
            self.path[j] + (self.path[j + 1] - self.path[j]) * (back - real(j))
        }
    }

    /// The koi's color `along` its length.
    fn scale(&self, along: f64) -> Rgb {
        let crown = if self.coat.crowned {
            bump(along - 0.14, 0.09)
        } else {
            1.0
        };
        self.coat
            .blots
            .iter()
            .enumerate()
            .fold(self.coat.ground, |tint, (j, &(blot, share))| {
                let draw = noise(4.5 * along, self.seed.wrapping_add(salt(j + 1)));
                blot.blend(tint, crown * smooth(share + 0.05, share - 0.05, draw))
            })
    }

    /// Drops a pellet into a blank of open water away from the koi, if the water has room.
    fn feed(&mut self, stage: &Stage) {
        if self.pellets.len() == AFLOAT {
            return;
        }
        let open: Vec<usize> = stage
            .caption
            .iter()
            .map(|letter| letter == " ")
            .chain(repeat_n(true, pond(stage) - stage.caption.len() - 2))
            .enumerate()
            .filter(|&(at, blank)| {
                let middle = real(at) + 0.5;
                blank
                    && (middle - self.nose).abs() > 2.0
                    && self.pellets.iter().all(|pellet| pellet.at != at)
                    && (0..PADS).all(|j| {
                        let (leaf, half) = pad(self.seed, j, stage.t);
                        (middle - leaf).abs() > half + 0.85
                    })
            })
            .map(|(at, _)| at)
            .collect();
        if !open.is_empty() {
            let at = open[self.rng.below(open.len())];
            self.pellets.push(Pellet { at, age: 0.0 });
            self.rings.push(Ring {
                at: real(at) + 0.5,
                age: 0.0,
                strength: 0.6,
            });
        }
    }
}

impl Shader for Koi {
    fn tick(&mut self, stage: &Stage) {
        let shore = real(pond(stage));
        for ring in &mut self.rings {
            ring.age += TICK_SECS;
        }
        self.rings.retain(|ring| ring.age < RING);
        if stage.captions != self.read {
            // the blanks moved out from under the pellets
            self.read = stage.captions;
            self.pellets.clear();
        }
        for pellet in &mut self.pellets {
            pellet.age += TICK_SECS;
        }
        self.pellets.retain(|pellet| pellet.age < SOAK);
        if stage.busy() {
            self.ration += TICK_SECS * (0.1 + 0.22 * (stage.flow(/*window*/ 0.8) / 100.0).sqrt());
            if self.ration >= 1.0 {
                self.ration -= 1.0;
                self.feed(stage);
            }
        }

        let meal = self
            .pellets
            .iter()
            .map(|pellet| real(pellet.at) + 0.5)
            .min_by(|a, b| (a - self.nose).abs().total_cmp(&(b - self.nose).abs()));
        let (goal, cruise) = match (stage.spell, meal) {
            (Spell::Idle, _) => (pad(self.seed, 0, stage.t).0, 1.2),
            (Spell::Wait, _) => (1.5, 2.0),
            (Spell::Busy, Some(meal)) => (meal, 2.2 + 0.5 * real(self.pellets.len())),
            (Spell::Busy, None) => {
                if (self.haunt - self.nose).abs() < 0.75 {
                    self.linger -= TICK_SECS;
                    if self.linger < 0.0 {
                        self.haunt = 1.5 + self.rng.unit() * (shore - 3.0);
                        self.linger = 2.0 + 3.0 * self.rng.unit();
                    }
                }
                (self.haunt, 1.5)
            }
        };
        let gap = goal.clamp(1.0, shore - 1.0) - self.nose;
        let bearing = if gap < 0.0 { PI } else { 0.0 };
        let arrived = gap.abs() < 0.5;
        // it eases up to its goal, but must keep way on to turn
        let glide = cruise.min(0.4 + 1.3 * gap.abs());
        let want = if arrived {
            0.0
        } else if (bearing - self.heading).abs() > 0.1 {
            glide.max(1.0)
        } else {
            glide
        };
        self.speed = lag(self.speed, want, 0.6);
        let swum = self.speed * TICK_SECS;
        if !arrived {
            self.heading += (bearing - self.heading).clamp(-swum / TURN, swum / TURN);
        }
        self.nose += swum * self.heading.cos();
        self.swum += swum;
        self.slack += swum;
        let step = 1.0 / real(GRAIN);
        while self.slack >= step {
            self.slack -= step;
            self.path.rotate_right(1);
            self.path[0] = self.nose - self.slack * self.heading.cos();
        }
        self.depth = lag(
            self.depth,
            if stage.spell == Spell::Idle { 1.0 } else { 0.0 },
            1.5,
        );

        let taken = self
            .pellets
            .iter()
            .position(|pellet| (real(pellet.at) + 0.5 - self.nose).abs() < 0.55);
        let gulp = if let Some(taken) = taken {
            self.pellets.swap_remove(taken);
            self.speed *= 0.5;
            Some(1.0)
        } else if stage.spell == Spell::Wait && arrived && self.rng.chance(TICK_SECS / 2.6) {
            Some(0.5)
        } else {
            None
        };
        if let Some(strength) = gulp {
            self.rings.push(Ring {
                at: self.nose,
                age: 0.0,
                strength,
            });
        }
    }

    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let pond = pond(stage);
        // how much of each cell the koi covers, and its color there
        let mut flesh = vec![(0.0, self.coat.ground); pond];
        let wag = 0.75 + 0.25 * (2.4 * self.swum + 0.9 * stage.t).sin();
        let fine = cell(self.length * real(2 * GRAIN));
        for k in 0..fine {
            let along = (real(k) + 0.5) / real(fine);
            let x = self.at(along * self.length);
            if (0.0..real(pond)).contains(&x) {
                let (cover, tint) = &mut flesh[cell(x)];
                let weight = girth(along, wag) / real(2 * GRAIN);
                *cover += weight;
                *tint = self.scale(along).blend(*tint, weight / *cover);
            }
        }
        let pads: [(f64, f64); PADS] = from_fn(|j| pad(self.seed, j, stage.t));
        let cells: Vec<Rgb> = flesh
            .into_iter()
            .enumerate()
            .map(|(c, (cover, tint))| {
                let left = real(c);
                let swell = noise(0.3 * left + 0.2 * stage.t, self.seed);
                let water = WATER.blend(palette.bg, 0.2 + 0.15 * palette.bg.luma() + 0.1 * swell);
                let fish = tint.blend(water, (0.92 - 0.55 * self.depth) * cover.min(1.0));
                let light: f64 = self
                    .rings
                    .iter()
                    .map(|ring| {
                        let off = (left + 0.5 - ring.at).abs() - SPREAD * ring.age;
                        ring.strength * (-ring.age / 0.8).exp() * bump(off, 0.9)
                    })
                    .sum();
                let leaf = pads
                    .iter()
                    .map(|&(at, half)| (left + 1.0).min(at + half) - left.max(at - half))
                    .fold(0.0, f64::max)
                    .min(1.0);
                let bank = (real(c + 1) / 2.0).min(real(pond - c) / 3.0).min(1.0);
                PAD.blend(FOAM.blend(fish, (0.4 * light).min(0.6)), 0.6 * leaf)
                    .blend(palette.bg, bank)
            })
            .collect();
        let ink = |c: usize, blank: bool| {
            let ink = Ink::default().bg(cells[c]);
            match self.pellets.iter().find(|pellet| pellet.at == c) {
                Some(pellet) if blank => Ink {
                    glyph: Some('∘'),
                    ..ink.fg(PELLET.blend(cells[c], 1.0 - smooth(SOAK - 2.5, SOAK, pellet.age)))
                },
                _ => ink.fg(palette.ink_on(cells[c])),
            }
        };
        canvas.letters = stage.letters(|i, letter| ink(i, letter == " "));
        canvas.tail = (stage.caption.len()..pond).map(|c| ink(c, true)).collect();
        canvas.mark = vec![if stage.spell == Spell::Idle {
            Ink::of('•').fg(palette.legible(LILY).blend(palette.bg, 0.6))
        } else {
            let breath = 0.5 + 0.5 * (0.8 * stage.t).sin();
            Ink::of('✿').fg(palette.legible(LILY).blend(palette.legible(PINK), breath))
        }];
    }

    fn bullet(&self, _stage: &Stage, palette: Palette) -> Ink {
        let livery = self
            .coat
            .blots
            .first()
            .map_or(self.coat.ground, |&(blot, _)| blot);
        Ink::of('∝').fg(palette.legible(livery)).bold(true)
    }
}
