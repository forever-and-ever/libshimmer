//! Descent: a marble rolls downhill on a loss that will not hold still. The caption is the
//! landscape, cool in its valleys and warm on its ridges, and the marble is the bright letter. It
//! rolls without slipping, so it is slow to start and slow to stop: it swings through a valley
//! and up the far side before it settles. The work is the learning rate, which is how hard the
//! slope pulls: a trickle lets the marble sink into the nearest basin, brisk work carries it over
//! the rim into the next, and all the while the ground shifts, so there is always somewhere lower
//! to be. The mark is the loss curve.
//!
//! Two ends are rare. A torrent held for minutes is a learning rate too high to be stable: each
//! step overshoots farther than the last, the loss blows up and reads NaN, and training starts
//! over on fresh ground. Minutes of stable work in one bout end the other way: the model groks,
//! and the loss it had long plateaued on falls off a cliff.

use super::FABLE;
use crate::Spell;
use crate::kit::{
    BARS, CORAL, MINT, Rng, STEEL, TANGERINE, WHITE, bump, ease, lag, noise, ramp, real, smooth,
};
use crate::paint::{Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Descent",
    blurb: "a marble rolls down a shifting loss",
    credit: FABLE,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Descent::new(seed)),
};

/// Letters a second squared that a unit of slope pulls a sliding ball at a brisk rate. A marble
/// that rolls without slipping spends two sevenths of the pull on its spin.
const PULL: f64 = 90.0;
const ROLLING: f64 = 5.0 / 7.0;
/// Seconds in which rolling friction takes the marble's speed to 1/e.
const COAST: f64 = 3.0;
/// Seconds a bar of the loss curve covers, and its bars.
const EPOCH: f64 = 0.6;
const CURVE: usize = 5;
/// Quanta a second past which the rate is unstable, and the seconds of it, give or take half,
/// before the loss diverges; then the seconds it takes to blow up, and the seconds it reads NaN.
const UNSTABLE: f64 = 170.0;
const FUSE: f64 = 240.0;
const BLOWUP: f64 = 2.4;
const NAN: f64 = 2.6;
/// Seconds of stable work in one bout, give or take half, before the model groks; the share of
/// the loss that falls away, and the seconds in which the shifting ground wins it back.
const GRIND: f64 = 480.0;
const CLIFF: f64 = 0.85;
const RELAPSE: f64 = 75.0;

struct Descent {
    seed: i64,
    /// The marble's letter and its velocity in letters a second.
    at: f64,
    velocity: f64,
    rate: f64,
    /// The landscape's own time.
    shift: f64,
    /// Each letter's glow from the ball's passing.
    wake: Vec<f64>,
    /// The loss curve, the newest bar last, and the seconds and the loss gathered toward the next.
    curve: [f64; CURVE],
    epoch: (f64, f64),
    /// The rare ends' own draws.
    luck: Rng,
    /// Seconds of unstable rate behind the marble, the seconds at which the loss diverges, the
    /// seconds since it did, and how far it has blown up, out of 1.
    strain: f64,
    fuse: f64,
    diverged: Option<f64>,
    fever: f64,
    /// Seconds of stable work this bout, the seconds at which the model groks, when it last did,
    /// and how far the loss has fallen, out of 1.
    grind: f64,
    patience: f64,
    grokked: f64,
    grok: f64,
}

/// `mean`, give or take half.
fn about(mean: f64, luck: &mut Rng) -> f64 {
    mean * (0.5 + luck.unit())
}

impl Descent {
    fn new(seed: u64) -> Self {
        let mut luck = Rng::new(!seed);
        Self {
            seed: seed.cast_signed(),
            at: 0.0,
            velocity: 0.0,
            rate: 0.0,
            shift: 0.0,
            wake: Vec::new(),
            curve: [0.5; CURVE],
            epoch: (0.0, 0.0),
            strain: 0.0,
            fuse: about(FUSE, &mut luck),
            diverged: None,
            fever: 0.0,
            grind: 0.0,
            patience: about(GRIND, &mut luck),
            grokked: f64::NEG_INFINITY,
            grok: 0.0,
            luck,
        }
    }

    /// Counts a tick of work toward the rare ends: an unstable rate strains toward divergence,
    /// and a stable one grinds toward grokking.
    fn temper(&mut self, stage: &Stage) {
        if stage.busy() && stage.flow(/*window*/ 0.8) > UNSTABLE {
            self.strain += TICK_SECS;
            if self.strain > self.fuse {
                self.diverged = Some(0.0);
            }
            return;
        }
        self.strain = lag(self.strain, 0.0, /*tau*/ 8.0);
        if stage.busy() {
            self.grind += TICK_SECS;
            if self.grind > self.patience {
                self.grokked = stage.t;
                (self.grind, self.patience) = (0.0, about(GRIND, &mut self.luck));
            }
        }
    }

    /// Starts training over: fresh ground, a marble dropped anywhere on it, and nothing learned.
    fn restart(&mut self, letters: usize) {
        self.seed = self.luck.bits().cast_signed();
        self.at = real(self.luck.below(letters));
        self.velocity = 0.0;
        self.curve = [0.5; CURVE];
        (self.strain, self.fuse) = (0.0, about(FUSE, &mut self.luck));
        (self.diverged, self.fever) = (None, 0.0);
        (self.grind, self.grokked) = (0.0, f64::NEG_INFINITY);
    }

    /// The loss at letter `x`, from 0 to 1: long swells and shorter ones, each a pair that
    /// drifts both ways at once, so that the ground changes shape and goes nowhere.
    fn loss(&self, x: f64) -> f64 {
        let (s, t) = (self.seed, self.shift);
        let swell = |weight: f64, wave: f64, drift: f64, salt: i64| {
            weight
                * (noise(wave * x + drift * t, s.wrapping_add(salt))
                    + noise(wave * x - drift * t, s.wrapping_add(salt + 1)))
        };
        let ground = smooth(
            0.2,
            0.8,
            swell(0.3, 0.1, 0.06, 0) + swell(0.2, 0.21, 0.09, 2),
        );
        (ground * (1.0 - CLIFF * self.grok) + self.fever).min(1.0)
    }
}

fn terrain(loss: f64) -> Rgb {
    ramp(&[MINT, STEEL, TANGERINE, CORAL], loss)
}

impl Shader for Descent {
    fn tick(&mut self, stage: &Stage) {
        let n = stage.caption.len();
        self.wake.resize(n, 0.0);
        let work = stage.flow(/*window*/ 0.8) / 100.0;
        let rate = match stage.spell {
            Spell::Busy => 0.25 + 0.75 * work.min(1.0) + 0.3 * work.max(1.0).ln(),
            Spell::Wait => 0.15,
            Spell::Idle => 0.05,
        };
        self.rate = lag(self.rate, rate, 0.6);
        self.shift += TICK_SECS * (0.3 + self.rate);
        let since = stage.t - self.grokked;
        self.grok = ease((since / 1.2).min(1.0)) * (-since / RELAPSE).exp();
        let end = real(n.saturating_sub(1));
        // a wall takes half the marble's speed, unless the loss is past all restraint
        let mut bounce = 0.5;
        match self.diverged {
            None => {
                let slope = self.loss(self.at + 0.5) - self.loss(self.at - 0.5);
                self.velocity -=
                    TICK_SECS * (ROLLING * PULL * self.rate * slope + self.velocity / COAST);
                self.temper(stage);
            }
            Some(since) if since < BLOWUP => {
                self.fever = since / BLOWUP;
                self.velocity = (10.0 + 110.0 * self.fever * self.fever).copysign(self.velocity);
                bounce = 1.0;
                self.diverged = Some(since + TICK_SECS);
            }
            Some(since) if since < BLOWUP + NAN => {
                self.velocity = 0.0;
                self.diverged = Some(since + TICK_SECS);
            }
            Some(_) => self.restart(n),
        }
        self.at += TICK_SECS * self.velocity;
        if self.at < 0.0 || self.at > end {
            self.at = self.at.clamp(0.0, end);
            self.velocity *= -bounce;
        }
        let lost = self.diverged.is_some_and(|since| since >= BLOWUP);
        let fade = (-TICK_SECS / 0.35_f64).exp();
        for (i, wake) in self.wake.iter_mut().enumerate() {
            *wake *= fade;
            if !lost {
                *wake = wake.max(bump(real(i) - self.at, 1.3));
            }
        }
        self.epoch = (
            self.epoch.0 + TICK_SECS,
            self.epoch.1 + TICK_SECS * self.loss(self.at),
        );
        if self.epoch.0 >= EPOCH {
            self.curve.rotate_left(1);
            self.curve[CURVE - 1] = self.epoch.1 / self.epoch.0;
            self.epoch = (0.0, 0.0);
        }
    }

    fn idle(&mut self, _stage: &Stage) {
        self.grind = 0.0;
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "A loss is in [0, 1]; rounding its scaled value deliberately selects a block glyph."
    )]
    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let grey = palette.grey(0.5);
        let hot = palette.legible(WHITE);
        if self.diverged.is_some_and(|since| since >= BLOWUP) {
            canvas.letters = stage.letters(|_, _| Ink::default().fg(palette.grey(0.3)));
            canvas.mark = " NaN "
                .chars()
                .map(|glyph| Ink::of(glyph).fg(palette.legible(CORAL)).bold(true))
                .collect();
            return;
        }
        canvas.letters = stage.letters(|i, _| {
            // the ground falls away in a wash across the caption
            let wash = bump(real(i) - 40.0 * (stage.t - self.grokked), 4.0);
            let ground = palette.legible(MINT).blend(
                palette
                    .legible(terrain(self.loss(real(i))))
                    .blend(grey, 0.6),
                wash,
            );
            let wake = self.wake.get(i).copied().unwrap_or(0.0);
            let ink = Ink::default().fg(hot.blend(ground, wake)).bold(wake > 0.7);
            if wake > 0.7 {
                ink.bg(palette.fg.blend(palette.bg, 0.16 * wake))
            } else {
                ink
            }
        });
        canvas.mark = self
            .curve
            .iter()
            .map(|&loss| {
                Ink::of(BARS[(7.0 * loss).round() as usize])
                    .fg(palette.legible(terrain(loss)).blend(grey, 0.75))
            })
            .collect();
    }

    fn bullet(&self, _stage: &Stage, palette: Palette) -> Ink {
        if self.diverged.is_some_and(|since| since >= BLOWUP) {
            return Ink::of('○').fg(palette.grey(0.5));
        }
        Ink::of('●').fg(palette.legible(terrain(self.loss(self.at))))
    }
}
