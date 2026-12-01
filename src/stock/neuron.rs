//! Neuron: one nerve cell, laid along the line. The mark is its dendrites and its body, the caption
//! its axon, the tail the synapse at its end and the dendrite of the next cell. Work arrives at
//! the dendrites and charges the body; at threshold the body fires, and the spike runs down the
//! axon: a hot front where sodium rushes in, and behind it a violet wake where the membrane has
//! not yet recovered and cannot fire again. At the end it empties vesicles into the cleft, fewer
//! when it has just fired, and the next cell stirs.
//!
//! The axon is Hodgkin and Huxley's membrane, their 1952 squid axon with its own constants, a patch
//! under every letter and current leaking between neighbors, slowed some twenty times. The body is
//! only an integrator. So the rate of firing follows the work until the axon refuses: asked to
//! fire into its own wake, it drops the spike, as a real one does.

use super::FABLE;
use crate::Spell;
use crate::kit::{AZURE, LIME, Rng, SUN, TANGERINE, VIOLET, WHITE, lag, ramp, smooth};
use crate::paint::{Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Neuron",
    blurb: "a neuron fires at the rate of work",
    credit: FABLE,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Neuron::new(seed)),
};

/// Milliseconds of the membrane's time to a tick, and to a step of its integration.
const STRETCH: f64 = 1.5;
const STEP: f64 = 0.05;
/// The conductance between neighboring patches, which sets how fast a spike travels, and the most
/// patches an axon has.
const AXIAL: f64 = 0.12;
const REACH: usize = 160;
/// The current the body drives into the first patch when it fires, and for how many milliseconds.
const KICK: f64 = 45.0;
const KICKED: f64 = 1.0;
/// Each channel's greatest conductance and the potential it pulls toward: sodium, potassium, leak.
const SODIUM: (f64, f64) = (120.0, 50.0);
const POTASSIUM: (f64, f64) = (36.0, -77.0);
const LEAK: (f64, f64) = (0.3, -54.387);
/// The share of its vesicles a spike releases, and the seconds the pool takes to refill.
const RELEASE: f64 = 0.45;
const REFILL: f64 = 1.5;

/// One patch of membrane: its potential in millivolts, its gates m, h and n, and the highest
/// potential it reached in the tick.
#[derive(Clone, Copy)]
struct Patch {
    volts: f64,
    gates: [f64; 3],
    peak: f64,
}

impl Patch {
    const REST: Self = Self {
        volts: -65.0,
        gates: [0.0529, 0.5961, 0.3177],
        peak: -65.0,
    };

    /// How far the patch is depolarized, from 0 at rest to 1 at the top of a spike.
    fn fired(self) -> f64 {
        smooth(-55.0, 20.0, self.peak)
    }

    /// How much of its sodium is still inactivated, from 0 at rest to 1 just behind a spike.
    fn spent(self) -> f64 {
        (1.0 - self.gates[1] / Self::REST.gates[1]).clamp(0.0, 1.0)
    }
}

/// The rates at which the gates m, h and n open and close at `volts`, a millisecond.
fn rates(volts: f64) -> [(f64, f64); 3] {
    // x / (1 − e^(−x/10)), which tends to 10 at 0
    let ramp = |x: f64| {
        if x.abs() < 1e-7 {
            10.0
        } else {
            x / (1.0 - (-x / 10.0).exp())
        }
    };
    [
        (
            0.1 * ramp(volts + 40.0),
            4.0 * (-(volts + 65.0) / 18.0).exp(),
        ),
        (
            0.07 * (-(volts + 65.0) / 20.0).exp(),
            1.0 / (1.0 + (-(volts + 35.0) / 10.0).exp()),
        ),
        (
            0.01 * ramp(volts + 55.0),
            0.125 * (-(volts + 65.0) / 80.0).exp(),
        ),
    ]
}

struct Neuron {
    rng: Rng,
    axon: Vec<Patch>,
    /// The axon's potentials before a step, which its patches read their neighbors from.
    before: Vec<f64>,
    /// The body's charge toward its threshold, and the threshold, which wanders.
    charge: f64,
    threshold: f64,
    /// Milliseconds of the body's kick still to give, and the glow of its last firing.
    kick: f64,
    flash: f64,
    /// How loudly the dendrites hear the work.
    heard: f64,
    /// The vesicles at the terminal, from 0 to 1; whether a spike is arriving there; the
    /// transmitter in the cleft; and what the next cell feels of it.
    pool: f64,
    arriving: bool,
    cleft: f64,
    felt: f64,
}

impl Neuron {
    fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            axon: Vec::new(),
            before: Vec::new(),
            charge: 0.0,
            threshold: 1.0,
            kick: 0.0,
            flash: 0.0,
            heard: 0.0,
            pool: 1.0,
            arriving: false,
            cleft: 0.0,
            felt: 0.0,
        }
    }

    /// Moves the membrane one step. Each gate and each potential relaxes exactly toward where its
    /// present surroundings would hold it, which no size of step can upset.
    fn step(&mut self) {
        self.before.clear();
        self.before
            .extend(self.axon.iter().map(|patch| patch.volts));
        let last = self.axon.len().saturating_sub(1);
        for (i, patch) in self.axon.iter_mut().enumerate() {
            for (gate, (opens, closes)) in patch.gates.iter_mut().zip(rates(patch.volts)) {
                let settled = opens / (opens + closes);
                *gate = settled + (*gate - settled) * (-STEP * (opens + closes)).exp();
            }
            let [m, h, n] = patch.gates;
            let (sodium, potassium) = (SODIUM.0 * m.powi(3) * h, POTASSIUM.0 * n.powi(4));
            let mut pull = sodium + potassium + LEAK.0;
            let mut drive = sodium * SODIUM.1 + potassium * POTASSIUM.1 + LEAK.0 * LEAK.1;
            for beside in [i.checked_sub(1), (i < last).then_some(i + 1)]
                .into_iter()
                .flatten()
            {
                pull += AXIAL;
                drive += AXIAL * self.before[beside];
            }
            if i == 0 && self.kick > 0.0 {
                drive += KICK;
            }
            let settled = drive / pull;
            patch.volts =
                (settled + (patch.volts - settled) * (-STEP * pull).exp()).clamp(-100.0, 60.0);
            patch.peak = patch.peak.max(patch.volts);
        }
        self.kick -= STEP;
    }
}

impl Shader for Neuron {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "A tick is a whole number of steps: two positive constants' rounded quotient."
    )]
    fn tick(&mut self, stage: &Stage) {
        self.axon
            .resize(stage.caption.len().min(REACH), Patch::REST);
        let fresh = (f64::from(stage.fresh()) / 4.0).min(1.0);
        self.heard = fresh.max(lag(self.heard, 0.0, 0.08));
        let work = stage.flow(/*window*/ 0.3) / 100.0;
        let rate = match stage.spell {
            Spell::Busy => 1.4 * work.powf(0.8),
            // left alone, a cell still fires now and then
            Spell::Wait => 0.2,
            Spell::Idle => 0.0,
        };
        self.charge += TICK_SECS * rate * (0.5 + self.rng.unit());
        self.flash = lag(self.flash, 0.0, 0.12);
        if self.charge >= self.threshold {
            self.charge = 0.0;
            self.threshold = 0.8 + 0.4 * self.rng.unit();
            (self.kick, self.flash) = (KICKED, 1.0);
        }
        for patch in &mut self.axon {
            patch.peak = patch.volts;
        }
        for _ in 0..(STRETCH / STEP).round() as usize {
            self.step();
        }
        let arriving = self.axon.last().is_some_and(|patch| patch.peak > 0.0);
        if arriving && !self.arriving {
            let released = RELEASE * self.pool;
            self.pool -= released;
            self.cleft = (self.cleft + 2.2 * released).min(1.0);
        }
        self.arriving = arriving;
        self.pool = lag(self.pool, 1.0, REFILL);
        self.cleft = lag(self.cleft, 0.0, 0.22);
        self.felt = lag(self.felt, self.cleft, 0.1);
    }

    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let grey = palette.grey(0.55);
        let hot = [TANGERINE, SUN, WHITE].map(|stop| palette.legible(stop));
        let wake = [
            grey,
            palette.legible(AZURE).blend(grey, 0.85),
            palette.legible(VIOLET),
        ];
        let membrane = |patch: Patch| -> (Rgb, f64) {
            let fired = patch.fired();
            let ink = ramp(&hot, fired).blend(ramp(&wake, patch.spent().sqrt()), fired.powf(0.6));
            (ink, fired)
        };
        canvas.letters = stage.letters(|i, _| {
            let Some(&patch) = self.axon.get(i) else {
                return Ink::default().fg(grey);
            };
            let (ink, fired) = membrane(patch);
            let ink = Ink::default().fg(ink).bold(fired > 0.5);
            if fired > 0.05 {
                ink.bg(SUN.blend(palette.bg, 0.3 * fired))
            } else {
                ink
            }
        });
        let transmitter = palette.legible(LIME);
        let charge = (self.charge / self.threshold).min(1.0);
        let body = ramp(&[grey, hot[0], hot[1]], charge);
        canvas.mark = vec![
            Ink::of('≻').fg(transmitter.blend(palette.grey(0.4), self.heard)),
            Ink::of('◉')
                .fg(hot[2].blend(body, self.flash))
                .bold(self.flash > 0.4),
        ];
        let bouton = self.axon.last().map_or(grey, |&patch| membrane(patch).0);
        let puff = match self.cleft {
            cleft if cleft > 0.6 => '∴',
            cleft if cleft > 0.3 => '∶',
            cleft if cleft > 0.08 => '·',
            _ => ' ',
        };
        canvas.tail = vec![
            Ink::default(),
            Ink::of('•').fg(bouton),
            Ink::of(puff).fg(transmitter).bold(true),
            Ink::of('≻').fg(transmitter.blend(palette.grey(0.4), self.felt)),
        ];
    }

    fn bullet(&self, _stage: &Stage, palette: Palette) -> Ink {
        let grey = palette.grey(0.45);
        let charge = (self.charge / self.threshold).min(1.0);
        let body = ramp(
            &[grey, palette.legible(TANGERINE), palette.legible(SUN)],
            charge,
        );
        Ink::of('◉')
            .fg(palette.legible(WHITE).blend(body, self.flash))
            .bold(self.flash > 0.4)
    }
}
