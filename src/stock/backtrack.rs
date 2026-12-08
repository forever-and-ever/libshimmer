//! Backtrack: a solver at work on a hard random formula, a variable under every letter. It guesses the
//! leftmost free variable, in bold, and follows what the guess forces; when a clause comes up
//! empty its three letters flare, and the solver retreats, undoing the trail letter by letter to
//! the last guess it has not yet tried both ways. A formula satisfied washes green, or gold when the
//! solver never once had to retreat, and the next is posed. Now and then one is posed blind, with
//! no answer hidden in it: most of those have none at all, and the solver must try every way
//! before the formula goes dark.

use super::FABLE;
use crate::Spell;
use crate::kit::{CORAL, CYAN, GOLD, MINT, Rng, TANGERINE, WHITE, bump, cell, real};
use crate::paint::{Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Backtrack",
    blurb: "a solver guesses, fails, retreats",
    credit: FABLE,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Backtrack::new(seed)),
};

/// Quanta a step costs, the most steps a tick takes, and the steps a second a wait still takes.
const STEP: f64 = 6.0;
const BURST: f64 = 6.0;
const PATIENCE: f64 = 2.0;
/// Seconds a satisfied formula holds, and an exhausted one.
const HOLD: f64 = 1.0;
const MOURN: f64 = 3.0;
/// The odds that a formula is posed blind.
const BLIND: f64 = 1.0 / 24.0;

/// One assignment on the trail: forced by the formula or by a guess already tried the other way,
/// or else a guess.
struct Step {
    var: usize,
    forced: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Search,
    Retreat,
    Solved,
    Barren,
}

struct Backtrack {
    rng: Rng,
    /// The blind formulas' own draws, and whether the search of this formula has met an empty
    /// clause.
    luck: Rng,
    stumbled: bool,
    /// The caption the formula was posed for, and the variable under each of its letters; a blank
    /// has none.
    posed: i64,
    vars: Vec<Option<usize>>,
    /// Clauses of literals: a variable and the value that satisfies the clause.
    clauses: Vec<Vec<(usize, bool)>>,
    /// Each variable's value, and whether a guess gave it.
    value: Vec<Option<bool>>,
    guessed: Vec<bool>,
    trail: Vec<Step>,
    mode: Mode,
    /// Quanta toward the next step, and seconds in a finished mode.
    owed: f64,
    held: f64,
    /// Each variable's glow from its last assignment and from the last empty clause it was in.
    glow: Vec<f64>,
    clash: Vec<f64>,
}

impl Backtrack {
    fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            luck: Rng::new(!seed),
            stumbled: false,
            posed: 0,
            vars: Vec::new(),
            clauses: Vec::new(),
            value: Vec::new(),
            guessed: Vec::new(),
            trail: Vec::new(),
            mode: Mode::Search,
            owed: 0.0,
            held: 0.0,
            glow: Vec::new(),
            clash: Vec::new(),
        }
    }

    /// Poses a fresh formula: dense enough to be hard, and built around a hidden assignment, so
    /// that it can be satisfied, unless it is posed blind.
    fn pose(&mut self, stage: &Stage) {
        let mut count = 0;
        self.vars = stage
            .caption
            .iter()
            .map(|letter| {
                (!letter.trim().is_empty()).then(|| {
                    count += 1;
                    count - 1
                })
            })
            .collect();
        let ratio = 5.0 + 0.6 * self.rng.unit();
        let hidden: Vec<bool> = (0..count).map(|_| self.rng.chance(0.5)).collect();
        let blind = self.luck.chance(BLIND);
        self.clauses = (0..cell((ratio * real(count)).round()))
            .map(|_| {
                loop {
                    let vars = self.rng.sample(count, 3);
                    let clause: Vec<(usize, bool)> = vars
                        .into_iter()
                        .map(|var| (var, self.rng.chance(0.5)))
                        .collect();
                    if blind || clause.iter().any(|&(var, value)| hidden[var] == value) {
                        break clause;
                    }
                }
            })
            .collect();
        self.value = vec![None; count];
        self.guessed = vec![false; count];
        self.glow = vec![0.0; count];
        self.clash = vec![0.0; count];
        self.trail.clear();
        self.stumbled = false;
        (self.mode, self.held) = (Mode::Search, 0.0);
    }

    fn assign(&mut self, var: usize, value: bool, forced: bool) {
        self.value[var] = Some(value);
        self.guessed[var] = !forced;
        self.glow[var] = 1.0;
        self.trail.push(Step { var, forced });
    }

    /// One step of the search: an empty clause turns it back, a clause with one literal left
    /// forces it, and otherwise the leftmost free variable takes a guess.
    fn search(&mut self) {
        let mut unit = None;
        for clause in &self.clauses {
            if clause
                .iter()
                .any(|&(var, value)| self.value[var] == Some(value))
            {
                continue;
            }
            let mut open = clause.iter().filter(|&&(var, _)| self.value[var].is_none());
            match (open.next(), open.next()) {
                (None, _) => {
                    for &(var, _) in clause {
                        self.clash[var] = 1.0;
                    }
                    self.stumbled = true;
                    self.mode = Mode::Retreat;
                    return;
                }
                (Some(&literal), None) => unit = unit.or(Some(literal)),
                _ => {}
            }
        }
        let guess = || Some((self.value.iter().position(Option::is_none)?, None));
        match unit.map(|(var, value)| (var, Some(value))).or_else(guess) {
            Some((var, Some(value))) => self.assign(var, value, /*forced*/ true),
            Some((var, None)) => {
                let value = self.rng.chance(0.5);
                self.assign(var, value, /*forced*/ false);
            }
            None => self.mode = Mode::Solved,
        }
    }

    /// One step of the retreat: the latest assignment comes off the trail, and a guess among them
    /// goes back on the other way, which ends the retreat.
    fn retreat(&mut self) {
        match self.trail.pop() {
            Some(Step { var, forced }) => {
                if let (Some(value), false) = (self.value[var].take(), forced) {
                    self.assign(var, !value, /*forced*/ true);
                    self.mode = Mode::Search;
                }
            }
            None => self.mode = Mode::Barren,
        }
    }

    /// The color of a satisfied formula: gold when every guess held.
    fn laurel(&self) -> Rgb {
        if self.stumbled || self.trail.is_empty() {
            MINT
        } else {
            GOLD
        }
    }
}

impl Shader for Backtrack {
    fn tick(&mut self, stage: &Stage) {
        if stage.captions != self.posed {
            self.posed = stage.captions;
            self.pose(stage);
        }
        let fade = |seconds: f64| (-TICK_SECS / seconds).exp();
        for (glow, clash) in self.glow.iter_mut().zip(&mut self.clash) {
            *glow *= fade(0.25);
            *clash *= fade(0.5);
        }
        if stage.spell == Spell::Idle {
            return;
        }
        let patience = if stage.spell == Spell::Wait {
            PATIENCE * STEP * TICK_SECS
        } else {
            0.0
        };
        self.owed = (self.owed + f64::from(stage.fresh()) + patience).min(STEP * BURST);
        while self.owed >= STEP {
            self.owed -= STEP;
            match self.mode {
                Mode::Search => self.search(),
                Mode::Retreat => self.retreat(),
                Mode::Solved | Mode::Barren => {}
            }
        }
        if matches!(self.mode, Mode::Solved | Mode::Barren) {
            self.held += TICK_SECS;
            let hold = if self.mode == Mode::Barren {
                MOURN
            } else {
                HOLD
            };
            if self.held > hold {
                self.pose(stage);
            }
        }
    }

    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let grey = palette.grey(0.42);
        let hot = palette.legible(WHITE);
        canvas.letters = stage.letters(|i, _| {
            let Some(var) = self.vars.get(i).copied().flatten() else {
                return Ink::default();
            };
            let guessed = self.guessed[var];
            let ink = match (self.mode, self.value[var]) {
                (Mode::Barren, _) => Ink::default().fg(palette.legible(CORAL).blend(grey, 0.35)),
                (_, None) => Ink::default().fg(grey),
                (Mode::Solved, Some(_)) => {
                    let wash = bump(real(i) - 40.0 * self.held, 4.0);
                    Ink::default()
                        .fg(hot.blend(palette.legible(self.laurel()), wash))
                        .bold(true)
                }
                (_, Some(value)) => {
                    let hue = palette.legible(if value { CYAN } else { TANGERINE });
                    let settled = hue.blend(grey, if guessed { 1.0 } else { 0.6 });
                    let ink = Ink::default()
                        .fg(hot.blend(settled, 0.7 * self.glow[var]))
                        .bold(guessed);
                    if guessed { ink.underline(hue) } else { ink }
                }
            };
            let clash = self.clash[var];
            if clash > 0.03 {
                ink.bg(CORAL.blend(palette.bg, 0.5 * clash))
            } else {
                ink
            }
        });
        canvas.mark = vec![self.bullet(stage, palette)];
    }

    fn bullet(&self, stage: &Stage, palette: Palette) -> Ink {
        let (glyph, hue) = match self.mode {
            Mode::Search => ('⊢', CYAN),
            Mode::Retreat => ('⊥', CORAL),
            Mode::Solved => ('⊨', self.laurel()),
            Mode::Barren => ('⊬', CORAL),
        };
        let live = stage.spell != Spell::Idle;
        Ink::of(glyph)
            .fg(if live {
                palette.legible(hue)
            } else {
                palette.grey(0.6)
            })
            .bold(live && self.mode != Mode::Search)
    }
}
