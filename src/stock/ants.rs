//! Ants: leafcutters at work on a trail. The nest is the mark, the caption and the open ground
//! past it are the trail, and at the far end stands a plant, which the work keeps in leaf. A scout
//! casts about until she finds it, cuts a piece and carries it home, and the scent she lays on the
//! way back is what calls her sisters out: the more leaf comes home, the stronger the trail and
//! the thicker the traffic on it. When the plant is bare the ants come home with nothing, lay no
//! scent, and the colony stands down as the trail fades. Beneath the words an ant is a cell of
//! her own color, and a leaf a green one; in the gaps and on open ground they show themselves.
//!
//! Now and then it rains: the trail washes out, the ants drop their leaves and run for the nest,
//! and afterwards a scout must find the plant again. And a throng on open ground draws a bird.

use super::USER;
use crate::Spell;
use crate::kit::{Rng, WHITE, cell, chance, pick, real, salt};
use crate::paint::{Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Ants",
    blurb: "leafcutters work a scent trail",
    credit: USER,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Ants::new(seed, /*covered*/ true)),
};

/// The same colony with its ants drawn over the letters, to set beside the other.
pub(super) const OVER: Recipe = Recipe {
    name: "Ants over",
    blurb: "leafcutters walk over the words",
    credit: USER,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Ants::new(seed, /*covered*/ false)),
};

/// Cells of open ground past the caption, and the cells of the plant beyond them.
const REACH: usize = 9;
const PLANT: usize = 3;
/// The most leaves the plant holds, three to a cell, and the quanta that grow one.
const LEAVES: usize = 9;
const FARE: f64 = 200.0;
/// The most ants out at once, and the dropped leaves the ground keeps.
const COLONY: usize = 12;
const LITTER: usize = 8;
/// Cells a second: a scout casting about, an ant on a strong trail, one under a leaf, one in
/// flight.
const STROLL: f64 = 4.5;
const MARCH: f64 = 8.5;
const HAUL: f64 = 6.5;
const FLEE: f64 = 10.0;
/// Seconds to cut a leaf, and to find a bare plant bare.
const CUT: f64 = 0.8;
const SNIFF: f64 = 0.4;
/// Seconds in which scent fades to 1/e, dry and in rain, and the scent a laden ant lays on a cell.
const EVAPORATE: f64 = 6.0;
const WASH: f64 = 0.7;
const DEPOSIT: f64 = 0.5;
/// Scouts a second that leave a busy nest unbidden, and the most a strong trail calls out.
const SCOUTS: f64 = 0.1;
const RECRUIT: f64 = 1.6;
/// How far one ant home from a bare plant damps the call, and the seconds the damping lasts.
const DAMP: f64 = 3.0;
const SULK: f64 = 8.0;
/// Seconds of work between rains, give or take half, and a rain's seconds.
const DRY: f64 = 200.0;
const RAIN: f64 = 8.0;
/// The ants that make a throng, the seconds of one, give or take half, that draw the bird, the
/// cells a second it glides, and the seconds the colony keeps to the nest after it strikes.
const THRONG: usize = 6;
const RAID: f64 = 70.0;
const GLIDE: f64 = 5.0;
const PECK: f64 = 0.7;
const ALARM: f64 = 4.0;

const CHITIN: Rgb = Rgb(154.0, 80.0, 58.0);
const LEAF: Rgb = Rgb(104.0, 164.0, 84.0);
const EARTH: Rgb = Rgb(184.0, 148.0, 106.0);
const SCENT: Rgb = Rgb(150.0, 110.0, 240.0);
const WATER: Rgb = Rgb(130.0, 190.0, 255.0);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Errand {
    /// Out for a leaf.
    Seek,
    /// Carrying one home.
    Haul,
    /// Going home with nothing.
    Retire,
}

#[derive(Clone, Copy)]
struct Ant {
    /// Cells from the nest's door.
    at: f64,
    /// 1 away from the nest, −1 toward it.
    facing: f64,
    errand: Errand,
    /// Seconds she stands yet.
    stand: f64,
    /// Whether she found the plant bare.
    spurned: bool,
}

/// What stands on a cell of the ground.
#[derive(Clone, Copy, PartialEq, Eq)]
enum On {
    Bare,
    Ant,
    Leaf,
}

struct Ants {
    rng: Rng,
    /// Whether the words cover the ants beneath them.
    covered: bool,
    ants: Vec<Ant>,
    /// The scent on each cell of the ground, and the cells where a dropped leaf lies.
    scent: Vec<f64>,
    litter: Vec<usize>,
    /// The plant's leaves, and the share of the next the work has grown.
    leaves: usize,
    growth: f64,
    /// Leaves brought home, and when the last came in and the last was cut.
    store: usize,
    homed: f64,
    cut: f64,
    /// How discouraged the nest is by ants come home from a bare plant.
    gloom: f64,
    /// Seconds of work since the last rain, the seconds at which the next comes, and the seconds
    /// left of the one falling.
    drought: f64,
    shower: f64,
    rain: f64,
    /// Seconds of throng since the last bird, the seconds at which the next comes, where it
    /// glides, where and when it last struck, and the seconds of alarm left.
    throng: f64,
    raid: f64,
    bird: Option<f64>,
    pecked: Option<(usize, f64)>,
    alarm: f64,
}

/// How strongly a cell's `scent` shows and holds an ant to the trail, out of 1.
fn strength(scent: f64) -> f64 {
    1.0 - (-1.5 * scent).exp()
}

/// `mean`, give or take half.
fn about(mean: f64, rng: &mut Rng) -> f64 {
    mean * (0.5 + rng.unit())
}

impl Ants {
    fn new(seed: u64, covered: bool) -> Self {
        let mut rng = Rng::new(seed);
        Self {
            covered,
            ants: Vec::new(),
            scent: Vec::new(),
            litter: Vec::new(),
            leaves: 0,
            growth: 0.0,
            store: 0,
            homed: f64::NEG_INFINITY,
            cut: f64::NEG_INFINITY,
            gloom: 0.0,
            drought: 0.0,
            shower: about(DRY, &mut rng),
            rain: 0.0,
            throng: 0.0,
            raid: about(RAID, &mut rng),
            bird: None,
            pecked: None,
            alarm: 0.0,
            rng,
        }
    }

    /// The bird's tick: a throng draws it, it glides in over the open ground from the far end, and
    /// takes the first ant it comes over; under the words they are safe.
    fn hunt(&mut self, stage: &Stage, words: usize) {
        self.alarm = (self.alarm - TICK_SECS).max(0.0);
        let Some(at) = self.bird else {
            if stage.busy() && self.ants.len() >= THRONG {
                self.throng += TICK_SECS;
            }
            if self.throng > self.raid && self.rain <= 0.0 {
                self.bird = Some(real(words + REACH));
                (self.throng, self.raid) = (0.0, about(RAID, &mut self.rng));
            }
            return;
        };
        let at = at - GLIDE * TICK_SECS;
        let prey = self
            .ants
            .iter()
            .position(|ant| ant.at >= real(words) && (ant.at - at).abs() < 0.6);
        self.bird = match prey {
            Some(prey) => {
                let ant = self.ants.swap_remove(prey);
                self.pecked = Some((cell(ant.at), stage.t));
                self.alarm = ALARM;
                None
            }
            None => (at > real(words)).then_some(at),
        };
    }

    /// One ant's tick on `ground` cells. `rest` sends her home once her errand is done; `rout`
    /// sends her at a run, whatever she carries.
    fn walk(&mut self, k: usize, ground: usize, rest: bool, rout: bool, t: f64) {
        let mut ant = self.ants[k];
        if ant.stand > 0.0 {
            self.ants[k].stand -= TICK_SECS;
            return;
        }
        let here = cell(ant.at.clamp(0.0, real(ground - 1)));
        let trail = strength(self.scent[here]);
        if rout && ant.errand == Errand::Haul && self.litter.len() < LITTER {
            self.litter.push(here);
        }
        if rout || rest && ant.errand == Errand::Seek {
            ant.errand = Errand::Retire;
        }
        let speed = match ant.errand {
            Errand::Seek => {
                if let Some(found) = self.litter.iter().position(|&at| at == here) {
                    // a dropped leaf underfoot is as good as a cut one
                    self.litter.swap_remove(found);
                    ant.errand = Errand::Haul;
                } else {
                    // the fainter the scent, the more she casts about, outward more than back
                    let turn = if ant.facing > 0.0 { 0.4 } else { 2.0 };
                    if self.rng.chance(turn * (1.0 - trail).powi(2) * TICK_SECS) {
                        ant.facing = -ant.facing;
                    }
                }
                STROLL + (MARCH - STROLL) * trail
            }
            Errand::Haul => HAUL,
            Errand::Retire if rout => FLEE,
            Errand::Retire => MARCH,
        };
        if ant.errand != Errand::Seek {
            ant.facing = -1.0;
        }
        ant.at += ant.facing * speed * TICK_SECS;
        if ant.errand == Errand::Haul && ant.at >= 0.0 {
            let now = cell(ant.at).min(ground - 1);
            if now != here {
                self.scent[now] += DEPOSIT;
            }
        }
        let plant = real(ground) - 0.5;
        if ant.errand == Errand::Seek && ant.at >= plant {
            ant.at = plant;
            if self.leaves > 0 {
                self.leaves -= 1;
                self.cut = t;
                (ant.errand, ant.stand) = (Errand::Haul, CUT);
            } else {
                (ant.errand, ant.stand, ant.spurned) = (Errand::Retire, SNIFF, true);
            }
        }
        self.ants[k] = ant;
    }
}

impl Shader for Ants {
    fn tick(&mut self, stage: &Stage) {
        let words = stage.caption.len();
        let ground = words + REACH;
        self.scent.resize(ground, 0.0);
        self.litter.retain(|&at| at < ground);
        if self.rain > 0.0 {
            self.rain -= TICK_SECS;
        } else if stage.busy() {
            self.drought += TICK_SECS;
            if self.drought > self.shower {
                (self.rain, self.drought) = (RAIN, 0.0);
                self.shower = about(DRY, &mut self.rng);
            }
        }
        let raining = self.rain > 0.0;
        let fade = (-TICK_SECS / if raining { WASH } else { EVAPORATE }).exp();
        for scent in &mut self.scent {
            *scent *= fade;
        }
        if stage.busy() {
            self.growth = (self.growth + f64::from(stage.fresh()) / FARE).min(1.0);
            if self.growth >= 1.0 && self.leaves < LEAVES {
                self.growth -= 1.0;
                self.leaves += 1;
            }
        }
        self.hunt(stage, words);
        let calm = !raining && self.alarm <= 0.0;
        // the scent at the door calls an ant out, and sisters home with nothing give her pause
        self.gloom *= (-TICK_SECS / SULK).exp();
        let call = 1.0 - (-self.scent.iter().take(3).sum::<f64>() / 3.0).exp();
        let call = RECRUIT * call / (1.0 + DAMP * self.gloom);
        let rate = match stage.spell {
            Spell::Busy => SCOUTS + call,
            Spell::Wait => SCOUTS / 3.0 + call,
            Spell::Idle => 0.0,
        };
        let clear = self.ants.iter().all(|ant| ant.at > 1.5 || ant.facing < 0.0);
        if calm && clear && self.ants.len() < COLONY && self.rng.chance(rate * TICK_SECS) {
            self.ants.push(Ant {
                at: -0.5,
                facing: 1.0,
                errand: Errand::Seek,
                stand: 0.0,
                spurned: false,
            });
        }
        let rest = stage.spell == Spell::Idle;
        for k in 0..self.ants.len() {
            self.walk(k, ground, rest, !calm, stage.t);
        }
        let brought = self
            .ants
            .iter()
            .filter(|ant| ant.at < -0.5 && ant.errand == Errand::Haul)
            .count();
        if brought > 0 {
            self.store += brought;
            self.homed = stage.t;
        }
        let spurned = self.ants.iter().filter(|ant| ant.at < -0.5 && ant.spurned);
        self.gloom += real(spurned.count());
        self.ants.retain(|ant| ant.at >= -0.5);
    }

    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let t = stage.t;
        let words = stage.caption.len();
        let ground = words + REACH;
        let mut on = vec![On::Bare; ground];
        for &at in &self.litter {
            if let Some(slot) = on.get_mut(at) {
                *slot = On::Leaf;
            }
        }
        for ant in self.ants.iter().filter(|ant| ant.at >= 0.0) {
            let at = cell(ant.at).min(ground - 1);
            // she carries her leaf before her
            if ant.errand == Errand::Haul && at > 0 && on[at - 1] == On::Bare {
                on[at - 1] = On::Leaf;
            }
            on[at] = On::Ant;
        }
        let (chitin, leaf, earth) = (
            palette.legible(CHITIN),
            palette.legible(LEAF),
            palette.legible(EARTH),
        );
        let water = palette.legible(WATER);
        let grey = palette.grey(if stage.busy() { 0.62 } else { 0.5 });
        let raining = self.rain > 0.0;
        let beat = salt(cell(t / 0.09));
        let bird = self.bird.map(cell);
        let peck = self
            .pecked
            .filter(|&(_, when)| t - when < PECK)
            .map(|(at, _)| at);
        // the ink of ground cell `at`: `shown` where an ant shows herself, `blank` where no
        // letter stands
        let ink = |at: usize, shown: bool, blank: bool| {
            let trail = strength(self.scent.get(at).copied().unwrap_or(0.0));
            let scented = |ink: Ink| {
                if trail > 0.03 {
                    ink.bg(SCENT.blend(palette.bg, 0.34 * trail))
                } else {
                    ink
                }
            };
            if peck == Some(at) {
                let beak = palette.legible(WHITE);
                return Ink::of('▼').fg(palette.ink_on(beak)).bg(beak).bold(true);
            }
            if bird == Some(at) {
                return scented(Ink::of('v').fg(palette.legible(WHITE)).bold(true));
            }
            match (on[at], shown) {
                (On::Ant, true) => scented(Ink::of('ӝ').fg(chitin).bold(true)),
                (On::Leaf, true) => scented(Ink::of('◖').fg(leaf).bold(true)),
                (On::Ant, false) => Ink::default().fg(palette.ink_on(chitin)).bg(chitin),
                (On::Leaf, false) => Ink::default().fg(palette.ink_on(leaf)).bg(leaf),
                (On::Bare, _) => {
                    let wet = raining && chance(beat ^ salt(at).wrapping_mul(7919), 0.3);
                    scented(if wet && blank {
                        Ink::of(pick(beat.wrapping_add(salt(at)), &['\'', ',', '.', '`'])).fg(water)
                    } else {
                        Ink::default().fg(if wet { water } else { grey })
                    })
                }
            }
        };
        canvas.letters = stage.letters(|i, letter| {
            let blank = letter.trim().is_empty();
            ink(i, blank || !self.covered, blank)
        });
        let sprays = self.leaves.div_ceil(3);
        let cutting = t - self.cut < CUT;
        let plant = (0..PLANT).map(|k| {
            if k < sprays {
                let shaken = cutting && k == 0 && chance(beat, 0.5);
                Ink::of('♣').fg(if shaken { palette.legible(WHITE) } else { leaf })
            } else if k == 0 {
                Ink::of('ψ').fg(earth)
            } else {
                Ink::of(' ')
            }
        });
        canvas.tail = (words..ground)
            .map(|at| ink(at, true, true))
            .chain(plant)
            .collect();
        let fresh = t - self.homed < 0.3;
        canvas.mark = vec![
            Ink::of('▲')
                .fg(if fresh { palette.legible(WHITE) } else { earth })
                .bold(fresh),
        ];
    }

    fn bullet(&self, _stage: &Stage, palette: Palette) -> Ink {
        Ink::of('ӝ')
            .fg(palette.legible(CHITIN))
            .bold(!self.ants.is_empty())
    }
}
