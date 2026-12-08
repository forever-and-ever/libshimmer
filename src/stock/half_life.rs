//! Half-Life: a heavy nucleus decays down its series to a stable end. The mark names the nuclide;
//! the caption and the open cells past it are a cloud chamber, and the nucleus rests in a gap of
//! it. An α flies a few cells and stops, the farther the shorter its emitter lives, and knocks
//! the nucleus back; a β crosses the chamber and is gone; both leave a track of mist on the
//! letters they pass, and each decay flashes. Half-lives keep their order and lose their scale:
//! tenfold the half-life is a sixth more time on stage, so that uranium waits seconds where
//! polonium waits a blink, and the work done sets the pace of it all. When the end of a series has
//! sat a while, the chamber is cleared and the next of the four parents is loaded.
//!
//! Now and then a stray neutron crosses the chamber, touching nothing, so that the letters show
//! through it. Most nuclei keep it and become the isotope one heavier, which belongs to the next
//! series over. A fissile one more often splits: its fragments fly apart, each to decay down a
//! chain of its own, and the neutrons it frees split its neighbours, when uranium-235 has come as
//! a pile.

use std::f64::consts::TAU;

use super::USER;
use crate::Spell;
use crate::kit::{
    AZURE, CORAL, CYAN, LIME, MAGENTA, MINT, PINK, Rng, STEEL, SUN, TANGERINE, VIOLET, WHITE, cell,
    glow, lag, ramp, real,
};
use crate::paint::{Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Half-Life",
    blurb: "a heavy nucleus decays to lead",
    credit: USER,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(HalfLife::new(seed)),
};

/// Cells of the mark, and open cells of chamber past the caption.
const LABEL: usize = 5;
const TAIL: usize = 8;
/// Seconds on stage, at brisk work, that a nuclide with a half-life of one second lasts on
/// average, and the factor by which tenfold the half-life lengthens them.
const LIFE: f64 = 0.8;
const GRADE: f64 = 1.16;
/// Decay seconds that pass in a second with no work done, unless the host is idle, and the quanta
/// of work that pass one more.
const HUM: f64 = 0.15;
const PACE: f64 = 100.0;
/// Cells an α flies from an emitter with a half-life of one second, the cells that tenfold the
/// half-life takes off them, after Geiger and Nuttall, and the fewest.
const RANGE: f64 = 9.7;
const CURB: f64 = 0.35;
const SHORT: f64 = 2.0;
/// Seconds in which the chamber slows an α and a nucleus to 1/e, and the cells a second below
/// which an α is spent and a nucleus settles.
const STOP: f64 = 0.35;
const DRAG: f64 = 0.25;
const CRAWL: f64 = 1.0;
/// Seconds in which a settling nucleus closes on its site.
const EASE: f64 = 0.15;
/// Cells a second: a β, and a neutron.
const BETA: f64 = 34.0;
const NEUTRON: f64 = 13.0;
/// The momentum that an α leaves its emitter, and a fission each fragment, in cells a second for
/// a nucleus of one mass unit.
const RECOIL: f64 = 2200.0;
const BLAST: f64 = 3600.0;
/// Seconds in which a track's mist thins to 1/e, and a decay's flash fades.
const MIST: f64 = 0.5;
const FLASH: f64 = 0.14;
/// Decay seconds between stray neutrons, give or take half, and those the end of a series sits
/// before the chamber is cleared.
const STRAY: f64 = 90.0;
const LINGER: f64 = 4.0;
/// The odds that a fissile parent comes as a pile, the nuclei of one, and the decay seconds, give
/// or take half, before a neutron finds it.
const PILED: f64 = 0.12;
const PILE: usize = 3;
const FUSE: f64 = 3.0;

const MINUTE: f64 = 60.0;
const HOUR: f64 = 60.0 * MINUTE;
const DAY: f64 = 24.0 * HOUR;
const YEAR: f64 = 365.25 * DAY;
const STABLE: f64 = f64::INFINITY;

/// Every nuclide the chamber knows: its protons, its protons and neutrons together, its half-life
/// in seconds, and the share of its decays that are α, the rest being β⁻. An α takes two protons
/// and four nucleons, a β⁻ makes a neutron a proton, and whatever either leaves is here too.
const NUCLIDES: &[(u8, u16, f64, f64)] = &[
    // the actinium series, of mass 4n + 3
    (92, 235, 7.04e8 * YEAR, 1.0),
    (90, 231, 25.52 * HOUR, 0.0),
    (91, 231, 3.276e4 * YEAR, 1.0),
    (89, 227, 21.77 * YEAR, 0.0138),
    (90, 227, 18.7 * DAY, 1.0),
    (87, 223, 22.0 * MINUTE, 0.0),
    (88, 223, 11.43 * DAY, 1.0),
    (86, 219, 3.96, 1.0),
    (84, 215, 1.781e-3, 1.0),
    (82, 211, 36.1 * MINUTE, 0.0),
    (83, 211, 2.14 * MINUTE, 0.9972),
    (81, 207, 4.77 * MINUTE, 0.0),
    (84, 211, 0.516, 1.0),
    (82, 207, STABLE, 0.0),
    // the uranium series, 4n + 2; protactinium-234 in its isomer
    (92, 238, 4.468e9 * YEAR, 1.0),
    (90, 234, 24.1 * DAY, 0.0),
    (91, 234, 1.159 * MINUTE, 0.0),
    (92, 234, 2.455e5 * YEAR, 1.0),
    (90, 230, 7.54e4 * YEAR, 1.0),
    (88, 226, 1600.0 * YEAR, 1.0),
    (86, 222, 3.8235 * DAY, 1.0),
    (84, 218, 3.098 * MINUTE, 1.0),
    (82, 214, 27.06 * MINUTE, 0.0),
    (83, 214, 19.9 * MINUTE, 0.0),
    (84, 214, 1.643e-4, 1.0),
    (82, 210, 22.2 * YEAR, 0.0),
    (83, 210, 5.012 * DAY, 0.0),
    (84, 210, 138.376 * DAY, 1.0),
    (82, 206, STABLE, 0.0),
    // the thorium series, 4n
    (90, 232, 1.405e10 * YEAR, 1.0),
    (88, 228, 5.75 * YEAR, 0.0),
    (89, 228, 6.15 * HOUR, 0.0),
    (90, 228, 1.9116 * YEAR, 1.0),
    (88, 224, 3.632 * DAY, 1.0),
    (86, 220, 55.6, 1.0),
    (84, 216, 0.145, 1.0),
    (82, 212, 10.64 * HOUR, 0.0),
    (83, 212, 60.55 * MINUTE, 0.3594),
    (84, 212, 2.99e-7, 1.0),
    (81, 208, 3.053 * MINUTE, 0.0),
    (82, 208, STABLE, 0.0),
    // the neptunium series, 4n + 1; bismuth-209 outlasts the universe a billion times over
    (93, 237, 2.144e6 * YEAR, 1.0),
    (91, 233, 26.975 * DAY, 0.0),
    (92, 233, 1.592e5 * YEAR, 1.0),
    (90, 229, 7916.0 * YEAR, 1.0),
    (88, 225, 14.9 * DAY, 0.0),
    (89, 225, 9.92 * DAY, 1.0),
    (87, 221, 4.9 * MINUTE, 1.0),
    (85, 217, 0.0323, 1.0),
    (83, 213, 45.59 * MINUTE, 0.022),
    (84, 213, 3.72e-6, 1.0),
    (81, 209, 2.162 * MINUTE, 0.0),
    (82, 209, 3.234 * HOUR, 0.0),
    (83, 209, STABLE, 0.0),
    // what a kept neutron makes of a parent, on its way to the next series
    (92, 239, 23.45 * MINUTE, 0.0),
    (93, 239, 2.356 * DAY, 0.0),
    (94, 239, 2.411e4 * YEAR, 1.0),
    (94, 240, 6561.0 * YEAR, 1.0),
    (92, 236, 2.342e7 * YEAR, 1.0),
    (90, 233, 21.83 * MINUTE, 0.0),
    // the fragments of fission, each chain down to its stable end
    (36, 90, 32.32, 0.0),
    (37, 90, 158.0, 0.0),
    (38, 90, 28.79 * YEAR, 0.0),
    (39, 90, 64.0 * HOUR, 0.0),
    (40, 90, STABLE, 0.0),
    (36, 92, 1.84, 0.0),
    (37, 92, 4.49, 0.0),
    (38, 92, 2.611 * HOUR, 0.0),
    (39, 92, 3.54 * HOUR, 0.0),
    (40, 92, STABLE, 0.0),
    (38, 94, 75.3, 0.0),
    (39, 94, 18.7 * MINUTE, 0.0),
    (40, 94, STABLE, 0.0),
    (37, 96, 0.203, 0.0),
    (38, 96, 1.07, 0.0),
    (39, 96, 5.34, 0.0),
    (40, 96, STABLE, 0.0),
    (54, 137, 3.818 * MINUTE, 0.0),
    (55, 137, 30.08 * YEAR, 0.0),
    (56, 137, STABLE, 0.0),
    (54, 140, 13.6, 0.0),
    (55, 140, 63.7, 0.0),
    (56, 140, 12.75 * DAY, 0.0),
    (57, 140, 1.678 * DAY, 0.0),
    (58, 140, STABLE, 0.0),
    (56, 141, 18.27 * MINUTE, 0.0),
    (57, 141, 3.92 * HOUR, 0.0),
    (58, 141, 32.5 * DAY, 0.0),
    (59, 141, STABLE, 0.0),
    (56, 144, 11.5, 0.0),
    (57, 144, 40.8, 0.0),
    (58, 144, 284.9 * DAY, 0.0),
    (59, 144, 17.28 * MINUTE, 0.0),
    (60, 144, STABLE, 0.0),
];

/// The parents of the four series.
const PARENTS: [Nuclide; 4] = [
    nuclide(92, 235),
    nuclide(92, 238),
    nuclide(90, 232),
    nuclide(93, 237),
];

/// A way a nucleus splits on taking a neutron: its heavy fragment, its light one, and the neutrons
/// freed.
type Split = (Nuclide, Nuclide, usize);

/// Each fissile nuclide, the odds that a neutron splits it rather than staying, and the ways it
/// splits.
const FISSILE: [(Nuclide, f64, &[Split]); 3] = [
    (
        nuclide(92, 235),
        0.85,
        &[
            (nuclide(56, 141), nuclide(36, 92), 3),
            (nuclide(54, 140), nuclide(38, 94), 2),
            (nuclide(55, 137), nuclide(37, 96), 3),
        ],
    ),
    (
        nuclide(92, 233),
        0.92,
        &[
            (nuclide(56, 141), nuclide(36, 90), 3),
            (nuclide(54, 137), nuclide(38, 94), 3),
        ],
    ),
    (
        nuclide(94, 239),
        0.73,
        &[(nuclide(56, 144), nuclide(38, 94), 2)],
    ),
];

/// A species of nucleus: its protons, and its protons and neutrons together.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Nuclide {
    z: u8,
    a: u16,
}

const fn nuclide(z: u8, a: u16) -> Nuclide {
    Nuclide { z, a }
}

impl Nuclide {
    /// Its half-life in seconds and the share of its decays that are α; none when the chamber
    /// does not know it.
    fn entry(self) -> Option<(f64, f64)> {
        NUCLIDES
            .iter()
            .find(|&&(z, a, ..)| (z, a) == (self.z, self.a))
            .map(|&(.., half, alpha)| (half, alpha))
    }

    /// The same, of a nuclide that decays.
    fn fate(self) -> Option<(f64, f64)> {
        self.entry().filter(|(half, _)| half.is_finite())
    }

    /// Seconds it lasts on stage, on average, at brisk work; none when it is stable.
    fn life(self) -> Option<f64> {
        self.fate().map(|(half, _)| LIFE * GRADE.powf(half.log10()))
    }

    /// What it becomes by keeping a neutron.
    fn heavier(self) -> Nuclide {
        nuclide(self.z, self.a + 1)
    }

    fn symbol(self) -> &'static str {
        match self.z {
            36 => "Kr",
            37 => "Rb",
            38 => "Sr",
            39 => "Y",
            40 => "Zr",
            54 => "Xe",
            55 => "Cs",
            56 => "Ba",
            57 => "La",
            58 => "Ce",
            59 => "Pr",
            60 => "Nd",
            81 => "Tl",
            82 => "Pb",
            83 => "Bi",
            84 => "Po",
            85 => "At",
            86 => "Rn",
            87 => "Fr",
            88 => "Ra",
            89 => "Ac",
            90 => "Th",
            91 => "Pa",
            92 => "U",
            93 => "Np",
            94 => "Pu",
            _ => "?",
        }
    }

    /// Its element's color: the heavy from thallium's steel up to plutonium's orange, and the
    /// fragments from krypton's coral to neodymium's violet.
    fn color(self) -> Rgb {
        let z = f64::from(self.z);
        if z > 80.0 {
            let heavy = [STEEL, AZURE, CYAN, MINT, LIME, SUN, TANGERINE];
            ramp(&heavy, (z - 81.0) / 13.0)
        } else {
            ramp(&[CORAL, PINK, MAGENTA, VIOLET], (z - 36.0) / 24.0)
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ray {
    Alpha,
    Beta,
    Neutron,
}

/// A particle in flight.
#[derive(Clone, Copy)]
struct Particle {
    ray: Ray,
    /// Cells from the chamber's left wall, and cells a second.
    at: f64,
    speed: f64,
}

#[derive(Clone, Copy)]
struct Nucleus {
    kind: Nuclide,
    at: f64,
    speed: f64,
    /// When it became what it is.
    since: f64,
}

struct HalfLife {
    rng: Rng,
    nuclei: Vec<Nucleus>,
    particles: Vec<Particle>,
    /// The mist on each cell of the chamber, where something charged has passed.
    track: Vec<f64>,
    /// The parent loaded next.
    next: usize,
    /// Decay seconds until the next stray neutron, and those the end of the series has sat.
    stray: f64,
    sat: f64,
}

/// `mean`, give or take half.
fn about(mean: f64, rng: &mut Rng) -> f64 {
    mean * (0.5 + rng.unit())
}

/// Whichever of `sites` is nearest to `at`.
fn nearest(sites: impl Iterator<Item = usize>, at: f64) -> Option<usize> {
    let off = |site: usize| (real(site) + 0.5 - at).abs();
    sites.min_by(|&a, &b| off(a).total_cmp(&off(b)))
}

impl HalfLife {
    fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        Self {
            nuclei: Vec::new(),
            particles: Vec::new(),
            track: Vec::new(),
            next: rng.below(PARENTS.len()),
            stray: about(STRAY, &mut rng),
            sat: 0.0,
            rng,
        }
    }

    /// One way along the chamber or the other.
    fn side(&mut self) -> f64 {
        if self.rng.chance(0.5) { 1.0 } else { -1.0 }
    }

    /// The nucleus the mark names: the last to change, and of those that changed together the
    /// heaviest.
    fn foremost(&self) -> Option<&Nucleus> {
        self.nuclei.iter().max_by(|one, other| {
            let heavier = one.kind.a.cmp(&other.kind.a);
            one.since.total_cmp(&other.since).then(heavier)
        })
    }

    /// Loads the next parent into a chamber of `room` cells, at the site nearest its middle; a
    /// fissile one, now and then, as a pile spread along it.
    fn load(&mut self, sites: &[usize], room: usize, t: f64) {
        let parent = PARENTS[self.next % PARENTS.len()];
        self.next += 1;
        let pile = FISSILE.iter().any(|&(fissile, ..)| fissile == parent) && self.rng.chance(PILED);
        let count = if pile { PILE } else { 1 };
        for k in 0..count {
            let middle = real(room) * real(2 * k + 1) / real(2 * count);
            if let Some(site) = nearest(sites.iter().copied(), middle) {
                self.nuclei.push(Nucleus {
                    kind: parent,
                    at: real(site) + 0.5,
                    speed: 0.0,
                    since: t,
                });
            }
        }
        if pile {
            self.stray = self.stray.min(about(FUSE, &mut self.rng));
        }
    }

    /// Nucleus `k` decays: the particle flies one way and, if it is an α, the nucleus recoils the
    /// other.
    fn decay(&mut self, k: usize, t: f64) {
        let Some((half, alpha)) = self.nuclei[k].kind.fate() else {
            return;
        };
        let toward = self.side();
        let Nuclide { z, a } = self.nuclei[k].kind;
        let (ray, speed, kind) = if self.rng.chance(alpha) {
            let range = (RANGE - CURB * half.log10()).max(SHORT);
            (Ray::Alpha, range / STOP, nuclide(z - 2, a - 4))
        } else {
            (Ray::Beta, BETA, nuclide(z + 1, a))
        };
        let nucleus = &mut self.nuclei[k];
        self.particles.push(Particle {
            ray,
            at: nucleus.at,
            speed: toward * speed,
        });
        if ray == Ray::Alpha {
            nucleus.speed -= toward * RECOIL / f64::from(kind.a);
        }
        (nucleus.kind, nucleus.since) = (kind, t);
    }

    /// A neutron meets nucleus `k`. A fissile one more often splits, its fragments flying apart
    /// with the neutrons freed; otherwise the nucleus keeps the neutron.
    fn strike(&mut self, k: usize, t: f64) {
        let Nucleus { kind, at, .. } = self.nuclei[k];
        let split = match FISSILE.iter().find(|&&(fissile, ..)| fissile == kind) {
            Some(&(_, odds, splits)) if self.rng.chance(odds) => {
                Some(splits[self.rng.below(splits.len())])
            }
            _ => None,
        };
        let Some((heavy, light, neutrons)) = split else {
            (self.nuclei[k].kind, self.nuclei[k].since) = (kind.heavier(), t);
            return;
        };
        let toward = self.side();
        self.nuclei.swap_remove(k);
        for (kind, toward) in [(heavy, toward), (light, -toward)] {
            self.nuclei.push(Nucleus {
                kind,
                at,
                speed: toward * BLAST / f64::from(kind.a),
                since: t,
            });
        }
        for _ in 0..neutrons {
            let speed = self.side() * NEUTRON * (0.7 + 0.6 * self.rng.unit());
            self.particles.push(Particle {
                ray: Ray::Neutron,
                at,
                speed,
            });
        }
    }

    /// Moves the nuclei in a chamber of `room` cells: the chamber slows them, its walls turn them
    /// back, and a slow one settles into the nearest site that none before it holds.
    fn drift(&mut self, sites: &[usize], room: usize) {
        let drag = (-TICK_SECS / DRAG).exp();
        for k in 0..self.nuclei.len() {
            let mut nucleus = self.nuclei[k];
            nucleus.speed *= drag;
            let step = nucleus.speed * TICK_SECS;
            if let Some(mist) = self.track.get_mut(cell(nucleus.at)) {
                *mist += step.abs();
            }
            nucleus.at += step;
            if !(0.0..real(room)).contains(&nucleus.at) {
                nucleus.at = nucleus.at.clamp(0.0, real(room) - 0.01);
                nucleus.speed = -nucleus.speed;
            }
            if nucleus.speed.abs() < CRAWL {
                let held =
                    |site: &usize| self.nuclei[..k].iter().any(|other| cell(other.at) == *site);
                let free = sites.iter().copied().filter(|site| !held(site));
                if let Some(site) = nearest(free, nucleus.at) {
                    nucleus.at = lag(nucleus.at, real(site) + 0.5, EASE);
                }
            }
            self.nuclei[k] = nucleus;
        }
    }

    /// Moves the particles in a chamber of `room` cells. The charged ones leave mist where they
    /// pass; an α slows until it is spent, and the others fly on out of the chamber.
    fn fly(&mut self, room: usize) {
        let slow = (-TICK_SECS / STOP).exp();
        for particle in &mut self.particles {
            let ions = match particle.ray {
                Ray::Alpha => {
                    particle.speed *= slow;
                    1.0
                }
                Ray::Beta => 0.3,
                Ray::Neutron => 0.0,
            };
            let step = particle.speed * TICK_SECS;
            if let Some(mist) = self.track.get_mut(cell(particle.at)) {
                *mist += ions * step.abs();
            }
            particle.at += step;
        }
        self.particles.retain(|particle| {
            (0.0..real(room)).contains(&particle.at)
                && (particle.ray != Ray::Alpha || particle.speed.abs() > CRAWL)
        });
    }

    /// Lets each neutron meet the nuclei: the first that would keep it is struck, and the neutron
    /// is gone.
    fn collide(&mut self, t: f64) {
        let mut k = 0;
        while k < self.particles.len() {
            let Particle { ray, at, .. } = self.particles[k];
            let met = |nucleus: &Nucleus| {
                (nucleus.at - at).abs() < 0.5 && nucleus.kind.heavier().entry().is_some()
            };
            if ray == Ray::Neutron
                && let Some(target) = self.nuclei.iter().position(met)
            {
                self.particles.swap_remove(k);
                self.strike(target, t);
            } else {
                k += 1;
            }
        }
    }
}

/// A nucleus as it lights the chamber: its place and color, how brightly it still flashes from
/// its last change, and how far its glow has swung, which it does the faster the shorter its life.
struct Light {
    at: f64,
    color: Rgb,
    flash: f64,
    pulse: f64,
}

/// A nucleus's color: its element's, greyed when it is stable or the host rests.
fn hue(nucleus: &Nucleus, stage: &Stage, palette: Palette) -> Rgb {
    let color = palette.legible(nucleus.kind.color());
    if stage.spell == Spell::Idle || nucleus.kind.life().is_none() {
        color.blend(palette.grey(0.5), 0.45)
    } else {
        color
    }
}

impl Shader for HalfLife {
    fn tick(&mut self, stage: &Stage) {
        let t = stage.t;
        let words = stage.caption.len();
        let room = words + TAIL;
        // a nucleus rests where no letter stands
        let gaps = stage.caption.iter().enumerate();
        let sites: Vec<usize> = gaps
            .filter(|(_, letter)| letter.trim().is_empty())
            .map(|(i, _)| i)
            .chain(words..room)
            .collect();
        self.track.resize(room, 0.0);
        let thin = (-TICK_SECS / MIST).exp();
        for mist in &mut self.track {
            *mist *= thin;
        }
        let clock = match stage.spell {
            Spell::Idle => 0.0,
            Spell::Busy | Spell::Wait => HUM * TICK_SECS + f64::from(stage.fresh()) / PACE,
        };
        if self.nuclei.is_empty() {
            self.load(&sites, room, t);
        }
        for k in 0..self.nuclei.len() {
            if let Some(life) = self.nuclei[k].kind.life()
                && self.rng.chance(clock / life)
            {
                self.decay(k, t);
            }
        }
        self.stray -= clock;
        if self.stray < 0.0 {
            self.stray = about(STRAY, &mut self.rng);
            let toward = self.side();
            self.particles.push(Particle {
                ray: Ray::Neutron,
                at: if toward > 0.0 { 0.0 } else { real(room) - 0.01 },
                speed: toward * NEUTRON,
            });
        }
        self.drift(&sites, room);
        self.fly(room);
        self.collide(t);
        // the end of the series sits a while, and then the chamber is cleared
        let spent = self.particles.is_empty()
            && self
                .nuclei
                .iter()
                .all(|nucleus| nucleus.kind.life().is_none());
        self.sat = if spent { self.sat + clock } else { 0.0 };
        if self.sat > LINGER {
            self.nuclei.clear();
        }
    }

    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let t = stage.t;
        let words = stage.caption.len();
        let room = words + TAIL;
        let grey = palette.grey(if stage.busy() { 0.62 } else { 0.5 });
        let white = palette.legible(WHITE);
        let lights: Vec<Light> = self
            .nuclei
            .iter()
            .map(|nucleus| Light {
                at: nucleus.at,
                color: hue(nucleus, stage, palette),
                flash: (-(t - nucleus.since) / FLASH).exp(),
                pulse: match nucleus.kind.life() {
                    Some(life) if stage.spell != Spell::Idle => {
                        0.5 + 0.5 * (TAU * t / (0.6 * life).clamp(0.3, 2.4)).sin()
                    }
                    _ => 0.0,
                },
            })
            .collect();
        // what hides each cell, and whether a neutron passes it: a nucleus over an α over a β
        let mut over: Vec<Option<Ink>> = vec![None; room];
        let mut ghost = vec![false; room];
        for particle in &self.particles {
            let at = cell(particle.at);
            let (Some(slot), Some(passed)) = (over.get_mut(at), ghost.get_mut(at)) else {
                continue;
            };
            match particle.ray {
                Ray::Alpha => {
                    let spent = (particle.speed.abs() / 8.0).min(1.0);
                    let color = palette.legible(SUN).blend(grey, spent);
                    *slot = Some(Ink::of('α').fg(color).bold(true));
                }
                Ray::Beta => *slot = slot.or(Some(Ink::of('β').fg(palette.legible(CYAN)))),
                Ray::Neutron => *passed = true,
            }
        }
        for light in &lights {
            if let Some(slot) = over.get_mut(cell(light.at)) {
                let color = light.color.blend(palette.bg, 0.72 + 0.28 * light.pulse);
                *slot = Some(Ink::of('●').fg(white.blend(color, light.flash)).bold(true));
            }
        }
        // the ink of chamber cell `i`, where a letter stands unless the cell is `blank`
        let ink = |i: usize, blank: bool| {
            let mist = self.track.get(i).copied().unwrap_or(0.0).min(1.0);
            let ink = match over[i] {
                Some(ink) => ink,
                // a neutron touches nothing, and a letter shows through it
                None if ghost[i] && blank => Ink::of('n').fg(white).bold(true),
                None if ghost[i] => {
                    return Ink::default()
                        .fg(palette.ink_on(white))
                        .bg(white)
                        .bold(true);
                }
                None => {
                    // a letter takes the glow of the nuclei near it, the flash of a decay, and
                    // the mist of a track
                    let lit = lights.iter().fold(grey, |fg, light| {
                        let off = real(i) + 0.5 - light.at;
                        let glowing = light.color.blend(fg, 0.7 * glow(off, 1.5) * light.pulse);
                        white.blend(glowing, light.flash * glow(off, 4.0))
                    });
                    Ink::default().fg(white.blend(lit, 0.7 * mist))
                }
            };
            if mist > 0.05 {
                ink.bg(white.blend(palette.bg, 0.18 * mist))
            } else {
                ink
            }
        };
        canvas.letters = stage.letters(|i, letter| ink(i, letter.trim().is_empty()));
        canvas.tail = (words..room).map(|i| ink(i, true)).collect();
        canvas.mark = match self.foremost() {
            Some(nucleus) => {
                let flash = (-(t - nucleus.since) / FLASH).exp();
                let color = white.blend(hue(nucleus, stage, palette), flash);
                let name = format!("{}{}", nucleus.kind.symbol(), nucleus.kind.a);
                format!("{name:<LABEL$}")
                    .chars()
                    .map(|glyph| Ink::of(glyph).fg(color).bold(glyph.is_alphabetic()))
                    .collect()
            }
            None => vec![Ink::of(' '); LABEL],
        };
    }

    fn bullet(&self, stage: &Stage, palette: Palette) -> Ink {
        let color = self
            .foremost()
            .map_or(palette.grey(0.5), |nucleus| hue(nucleus, stage, palette));
        Ink::of('●').fg(color).bold(stage.busy())
    }
}
