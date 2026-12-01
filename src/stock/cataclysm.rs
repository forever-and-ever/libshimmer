//! Cataclysm: a survivor's last stand in the street, drawn as Cataclysm: Dark Days Ahead draws
//! its world. The caption is the street and every letter a tile; the survivor is the @ in its
//! middle, and the dead come at them from both ends. Whatever walks, flies or lies on a tile
//! stands in for its letter, while light, fire, acid, smoke and blood only color it, and a body
//! lying under a letter underlines it. The work is the pace of the game and the size of the horde.
//!
//! The survivor shoots what they can see, far by day and by night only as far as their lamp, with
//! whichever of their guns suits the moment: a pistol, a submachine gun, a shotgun, a rifle, a
//! laser or a flamethrower. They throw grenades and firebombs into a crowd, cut down what reaches
//! them, reload, and bandage when the street is quiet. The dead are of many breeds: shamblers,
//! fat and tough ones, children, crawlers, feral runners and dogs; boomers that burst into
//! blinding bile, spitters of acid, shockers, smokers, screechers that call a wave, soldiers in
//! kevlar, shady ones no lamp shows, brutes, hulks and skeletal juggernauts, and necromancers that
//! raise the fallen. A corpse left whole may get up again by itself.
//!
//! Now and then something else happens: a moose charges through the horde, a mi-go steps out of
//! a portal, a thunderstorm walks its lightning down the street, another survivor joins the
//! stand, a cache turns up, or a jabberwock comes. About once in a quarter hour of work the horde
//! is too much: the survivor falls, the dead wander off, and a new survivor takes the street,
//! where the last one, risen, comes back for them. The mark is the survivor's health and the
//! rounds left in their gun.

use std::f64::consts::TAU;

use super::USER;
use crate::Spell;
use crate::kit::{
    BARS, CORAL, MINT, Rng, SUN, WHITE, cell, ease, frac, glow, hash, ramp, real, salt, smooth,
};
use crate::paint::{Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Cataclysm",
    blurb: "a last stand against the dead",
    credit: USER,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Cataclysm::new(seed)),
};

/// Tiles of street past the caption.
const TAIL: usize = 8;
/// The street's tiles, and the one the survivor holds.
const SPAN: usize = 104;
const HOME: usize = 48;
/// Seconds to a turn at a brisk pace.
const TURN: f64 = 0.24;
/// Seconds from one noon to the next.
const DAY: f64 = 240.0;
/// The most of the dead the street holds.
const CROWD: usize = 14;
/// Seconds the street stands empty after a survivor falls, and those a new one takes to arrive.
const MOURN: f64 = 6.0;
const ARRIVE: f64 = 2.5;
/// Seconds a struck monster and a hurt survivor flash.
const STRUCK: f64 = 0.1;
const HURT: f64 = 0.3;
/// Half periods of a status icon's alternation and of a flame's flicker.
const BLINK: f64 = 0.3;
const FLICKER: f64 = 0.12;
/// Tiles a second a bullet's streak and a thrown thing fly, and the tiles of streak drawn.
const BULLET: f64 = 90.0;
const LOB: f64 = 16.0;
const STREAK: f64 = 5.0;

const ROT: Rgb = Rgb(118.0, 214.0, 92.0);
const OLIVE: Rgb = Rgb(160.0, 164.0, 70.0);
const MOSS: Rgb = Rgb(66.0, 156.0, 80.0);
const ROSE: Rgb = Rgb(236.0, 156.0, 206.0);
const FERAL: Rgb = Rgb(246.0, 128.0, 62.0);
const BILE: Rgb = Rgb(255.0, 122.0, 190.0);
const ACID: Rgb = Rgb(196.0, 232.0, 52.0);
const SPARK: Rgb = Rgb(96.0, 232.0, 255.0);
const ASH: Rgb = Rgb(172.0, 172.0, 176.0);
const SHRIEK: Rgb = Rgb(222.0, 84.0, 232.0);
const KEVLAR: Rgb = Rgb(112.0, 142.0, 222.0);
const SHADE: Rgb = Rgb(118.0, 118.0, 132.0);
const BRUTE: Rgb = Rgb(232.0, 60.0, 52.0);
const HULK: Rgb = Rgb(76.0, 112.0, 255.0);
const BONE: Rgb = Rgb(236.0, 234.0, 216.0);
const NECRO: Rgb = Rgb(156.0, 92.0, 208.0);
const HIDE: Rgb = Rgb(176.0, 124.0, 72.0);
const NETHER: Rgb = Rgb(255.0, 150.0, 214.0);
const BLOOD: Rgb = Rgb(168.0, 12.0, 24.0);
const GORE: Rgb = Rgb(232.0, 40.0, 44.0);
const FLAME: Rgb = Rgb(255.0, 72.0, 24.0);
const BLAZE: Rgb = Rgb(255.0, 226.0, 64.0);
const SOOT: Rgb = Rgb(70.0, 62.0, 60.0);
const BRASS: Rgb = Rgb(255.0, 222.0, 120.0);
const LASER: Rgb = Rgb(255.0, 54.0, 70.0);
const SKIN: [Rgb; 5] = [
    WHITE,
    Rgb(255.0, 226.0, 150.0),
    Rgb(170.0, 226.0, 255.0),
    Rgb(255.0, 190.0, 214.0),
    Rgb(186.0, 255.0, 204.0),
];
/// What flies off a body blown apart.
const GIBS: [char; 5] = [',', '\'', '~', '*', ';'];

/// What a breed can do beyond walking up and biting.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Power {
    None,
    /// Bursts into blinding bile when it dies.
    Burst,
    /// Spits acid from a few tiles off.
    Spit,
    /// Shocks whoever stands near it.
    Shock,
    /// Walks in its own smoke, which hides whatever is in it.
    Smoke,
    /// Screeches, and a wave answers.
    Screech,
    /// Raises the fallen from a distance, and keeps it.
    Raise,
    /// Leaps the last tiles.
    Leap,
    /// Shows only up close or by firelight.
    Shroud,
    /// Runs down whatever stands in its way.
    Trample,
    /// Drops ammunition.
    Supply,
}

#[derive(Clone, Copy)]
struct Breed {
    glyph: char,
    tint: Rgb,
    hp: f64,
    /// Turns it takes over a step.
    pace: usize,
    bite: f64,
    /// What the director pays to send one.
    toll: f64,
    /// The share of a bullet its armor stops.
    plate: f64,
    big: bool,
    power: Power,
}

impl Breed {
    const fn new(glyph: char, tint: Rgb, hp: f64, pace: usize, bite: f64, toll: f64) -> Self {
        Self {
            glyph,
            tint,
            hp,
            pace,
            bite,
            toll,
            plate: 0.0,
            big: false,
            power: Power::None,
        }
    }

    const fn with(self, power: Power) -> Self {
        Self { power, ..self }
    }

    const fn plated(self, plate: f64) -> Self {
        Self { plate, ..self }
    }

    const fn big(self) -> Self {
        Self { big: true, ..self }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Zombie,
    Fat,
    Tough,
    Child,
    Crawler,
    Feral,
    Dog,
    Boomer,
    Spitter,
    Shocker,
    Smoker,
    Screecher,
    Soldier,
    Shady,
    Brute,
    Necromancer,
    Hulk,
    Juggernaut,
    /// A survivor who fell, in their own color.
    Risen,
    Moose,
    Migo,
    Jabberwock,
}

impl Kind {
    const fn breed(self) -> Breed {
        match self {
            Kind::Zombie => Breed::new('Z', ROT, 80.0, 3, 7.0, 1.0),
            Kind::Fat => Breed::new('Z', OLIVE, 130.0, 4, 8.0, 1.3),
            Kind::Tough => Breed::new('Z', MOSS, 170.0, 3, 10.0, 1.8),
            Kind::Child => Breed::new('z', ROSE, 35.0, 3, 4.0, 0.5),
            Kind::Crawler => Breed::new('z', OLIVE, 50.0, 6, 5.0, 0.4),
            Kind::Feral => Breed::new('Z', FERAL, 60.0, 1, 8.0, 1.6),
            Kind::Dog => Breed::new('d', ROT, 40.0, 1, 6.0, 1.0).with(Power::Leap),
            Kind::Boomer => Breed::new('Z', BILE, 45.0, 3, 5.0, 1.4).with(Power::Burst),
            Kind::Spitter => Breed::new('Z', ACID, 70.0, 3, 6.0, 2.0).with(Power::Spit),
            Kind::Shocker => Breed::new('Z', SPARK, 90.0, 3, 6.0, 2.2).with(Power::Shock),
            Kind::Smoker => Breed::new('Z', ASH, 90.0, 4, 7.0, 1.6).with(Power::Smoke),
            Kind::Screecher => Breed::new('Z', SHRIEK, 60.0, 3, 5.0, 2.0).with(Power::Screech),
            Kind::Soldier => Breed::new('Z', KEVLAR, 120.0, 3, 9.0, 2.2)
                .plated(0.5)
                .with(Power::Supply),
            Kind::Shady => Breed::new('Z', SHADE, 80.0, 2, 9.0, 1.6).with(Power::Shroud),
            Kind::Brute => Breed::new('Z', BRUTE, 260.0, 2, 18.0, 4.0).big(),
            Kind::Necromancer => Breed::new('Z', NECRO, 100.0, 4, 6.0, 3.0).with(Power::Raise),
            Kind::Hulk => Breed::new('Z', HULK, 520.0, 2, 30.0, 8.0).big(),
            Kind::Juggernaut => Breed::new('Z', BONE, 380.0, 3, 22.0, 7.0)
                .plated(0.75)
                .big(),
            Kind::Risen => Breed::new('Z', WHITE, 160.0, 2, 12.0, 2.0),
            Kind::Moose => Breed::new('M', HIDE, 300.0, 1, 34.0, 0.0)
                .big()
                .with(Power::Trample),
            Kind::Migo => Breed::new('&', NETHER, 220.0, 1, 14.0, 0.0),
            Kind::Jabberwock => Breed::new('J', SHRIEK, 700.0, 2, 34.0, 0.0)
                .big()
                .with(Power::Trample),
        }
    }
}

/// The breeds the director sends: each beside its weight at the outbreak and what the weight
/// gains as the dead evolve.
const DRAFT: [(Kind, f64, f64); 18] = [
    (Kind::Zombie, 10.0, 0.0),
    (Kind::Fat, 2.5, 0.0),
    (Kind::Tough, 2.0, 2.0),
    (Kind::Child, 1.5, 0.0),
    (Kind::Crawler, 1.2, 0.0),
    (Kind::Feral, 1.0, 2.0),
    (Kind::Dog, 1.2, 0.0),
    (Kind::Boomer, 1.0, 1.0),
    (Kind::Spitter, 0.6, 1.5),
    (Kind::Shocker, 0.5, 1.5),
    (Kind::Smoker, 0.5, 1.0),
    (Kind::Screecher, 0.3, 1.0),
    (Kind::Soldier, 0.6, 1.5),
    (Kind::Shady, 0.4, 1.0),
    (Kind::Brute, 0.2, 1.5),
    (Kind::Necromancer, 0.1, 0.8),
    (Kind::Hulk, 0.05, 0.5),
    (Kind::Juggernaut, 0.03, 0.4),
];

/// How a monster met its end.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fate {
    /// Whole enough to get up again.
    Felled,
    Gibbed,
    Charred,
    /// Wandered off the street.
    Gone,
}

struct Monster {
    kind: Kind,
    tint: Rgb,
    x: usize,
    hp: f64,
    /// Turns until it may step or bite, and until its power is ready.
    wait: usize,
    cool: usize,
    /// Turns it has left to burn.
    burning: usize,
    /// Seconds of flash left from a blow.
    struck: f64,
    fate: Fate,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Arm {
    Pistol,
    Smg,
    Shotgun,
    Rifle,
    Laser,
    Flamer,
    Launcher,
}

/// The long arms a survivor may carry beside the pistol.
const LONG: [Arm; 5] = [Arm::Smg, Arm::Shotgun, Arm::Rifle, Arm::Laser, Arm::Flamer];

struct Make {
    tint: Rgb,
    /// Tiles it reaches.
    reach: usize,
    harm: f64,
    /// Rounds a pull of the trigger spends, the rounds it holds, and the turns to fire and to
    /// reload.
    burst: usize,
    clip: usize,
    cost: usize,
    reload: usize,
    /// The odds of a hit point blank, and what they lose with each tile.
    aim: f64,
    falloff: f64,
}

impl Arm {
    const fn make(self) -> Make {
        let (tint, reach, harm, burst, clip, cost, reload, aim, falloff) = match self {
            Arm::Pistol => (BRASS, 9, 30.0, 1, 15, 1, 4, 0.86, 0.07),
            Arm::Smg => (BRASS, 8, 22.0, 3, 30, 1, 5, 0.78, 0.075),
            Arm::Shotgun => (FERAL, 5, 90.0, 1, 6, 2, 6, 0.97, 0.04),
            Arm::Rifle => (BONE, 16, 65.0, 1, 10, 2, 5, 0.95, 0.035),
            Arm::Laser => (LASER, 40, 45.0, 1, 12, 2, 6, 1.0, 0.0),
            Arm::Flamer => (FLAME, 4, 25.0, 1, 8, 2, 8, 1.0, 0.0),
            Arm::Launcher => (WHITE, 14, 280.0, 1, 1, 3, 8, 1.0, 0.0),
        };
        Make {
            tint,
            reach,
            harm,
            burst,
            clip,
            cost,
            reload,
            aim,
            falloff,
        }
    }
}

struct Gun {
    arm: Arm,
    loaded: usize,
    /// Rounds carried outside the gun.
    spare: usize,
}

impl Gun {
    /// A loaded gun with `clips` clips in all.
    fn full(arm: Arm, clips: usize) -> Self {
        let clip = arm.make().clip;
        Self {
            arm,
            loaded: clip,
            spare: clip * (clips - 1),
        }
    }
}

/// What keeps a survivor's hands full.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Doing {
    Nothing,
    Reload,
    Bandage,
}

struct Survivor {
    tint: Rgb,
    hp: f64,
    arsenal: Vec<Gun>,
    wield: usize,
    grenades: usize,
    firebombs: usize,
    /// Turns their hands stay full, and with what.
    busy: usize,
    doing: Doing,
    /// Turns they stay shocked, and blinded by bile.
    stun: usize,
    blind: usize,
    /// Seconds of flash left from a wound, and of arriving.
    hurt: f64,
    arriving: f64,
}

impl Survivor {
    fn new(rng: &mut Rng) -> Self {
        let mut arsenal = vec![Gun::full(Arm::Pistol, 4)];
        arsenal.extend(
            rng.sample(LONG.len(), 2)
                .into_iter()
                .map(|pick| Gun::full(LONG[pick], 2)),
        );
        Self {
            tint: SKIN[rng.below(SKIN.len())],
            hp: 100.0,
            arsenal,
            wield: 0,
            grenades: 1 + rng.below(2),
            firebombs: rng.below(3),
            busy: 0,
            doing: Doing::Nothing,
            stun: 0,
            blind: 0,
            hurt: 0.0,
            arriving: ARRIVE,
        }
    }
}

/// Another survivor, standing two tiles off.
struct Ally {
    x: usize,
    tint: Rgb,
    hp: f64,
    cool: usize,
}

struct Corpse {
    x: usize,
    kind: Kind,
    tint: Rgb,
    /// Turns it has lain, and those until it rises if something is raising it.
    age: usize,
    rising: Option<usize>,
}

/// What lies on a tile: blood, and the turns its fire, acid, smoke and bile have left.
#[derive(Clone, Copy, Default)]
struct Tile {
    blood: f64,
    fire: usize,
    acid: usize,
    smoke: usize,
    bile: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Load {
    Grenade,
    Firebomb,
    Spit,
    Rocket,
}

/// A thing in flight toward the tile it will land on.
struct Missile {
    x: f64,
    to: usize,
    load: Load,
}

/// Energy loosed on the street, which colors tiles and moves nothing.
#[derive(Clone, Copy)]
enum Fx {
    Tracer {
        from: usize,
        to: usize,
        tint: Rgb,
    },
    Spray {
        from: usize,
        to: usize,
    },
    Beam {
        from: usize,
        to: usize,
    },
    Blast {
        at: usize,
        reach: usize,
    },
    Zap {
        from: usize,
        to: usize,
    },
    Ring {
        at: usize,
    },
    /// A flash of light at a tile, or over the whole street.
    Flash {
        at: Option<usize>,
        power: f64,
    },
}

struct Effect {
    fx: Fx,
    age: f64,
    life: f64,
}

struct Gib {
    x: f64,
    /// Tiles a second.
    speed: f64,
    glyph: char,
    age: f64,
    life: f64,
}

struct Cataclysm {
    seed: i64,
    rng: Rng,
    /// Seconds of the street's time, the share of a turn gathered toward the next, and the
    /// seconds of work since the outbreak.
    clock: f64,
    beat: f64,
    days: f64,
    survivor: Option<Survivor>,
    /// Seconds until a new survivor arrives, with none alive; and the color of the last one, who
    /// has yet to come back.
    vacant: f64,
    risen: Option<Rgb>,
    ally: Option<Ally>,
    monsters: Vec<Monster>,
    corpses: Vec<Corpse>,
    missiles: Vec<Missile>,
    effects: Vec<Effect>,
    gibs: Vec<Gib>,
    ground: [Tile; SPAN],
    /// The director: the toll gathered toward the next arrival, which is already drawn, and the
    /// seconds of work until it stops sparing the survivor.
    pressure: f64,
    next: Kind,
    doom: f64,
    /// Turns of thunderstorm left.
    storm: usize,
    /// Tiles of street on show left and right of the survivor.
    left: usize,
    right: usize,
}

fn gap(x: usize) -> usize {
    x.abs_diff(HOME)
}

/// The tile a step from `x` toward the survivor.
fn inward(x: usize) -> usize {
    if x < HOME { x + 1 } else { x - 1 }
}

/// The tile `by` steps from `x` away from the survivor, kept on the street.
fn outward(x: usize, by: usize) -> usize {
    if x < HOME {
        x.saturating_sub(by)
    } else {
        (x + by).min(SPAN - 1)
    }
}

/// The tile `by` steps from the survivor on one side.
fn off(right: bool, by: usize) -> usize {
    if right {
        (HOME + by).min(SPAN - 1)
    } else {
        HOME.saturating_sub(by)
    }
}

fn between(from: usize, to: usize, x: usize) -> bool {
    (from.min(to)..=from.max(to)).contains(&x)
}

/// Seconds of work until the director dooms a survivor: a quarter hour or so.
fn doom(rng: &mut Rng) -> f64 {
    500.0 + 800.0 * rng.unit()
}

impl Cataclysm {
    fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let survivor = Survivor::new(&mut rng);
        let doom = doom(&mut rng);
        Self {
            seed: seed.cast_signed(),
            rng,
            clock: 0.0,
            beat: 0.0,
            days: 0.0,
            survivor: Some(survivor),
            vacant: 0.0,
            risen: None,
            ally: None,
            monsters: Vec::new(),
            corpses: Vec::new(),
            missiles: Vec::new(),
            effects: Vec::new(),
            gibs: Vec::new(),
            ground: [Tile::default(); SPAN],
            pressure: 0.0,
            next: Kind::Zombie,
            doom,
            storm: 0,
            left: 0,
            right: TAIL,
        }
    }

    /// How much of the day's light is left, from 0 at night to 1.
    fn daylight(&self) -> f64 {
        smooth(-0.8, -0.3, (TAU * self.clock / DAY).cos())
    }

    /// How far the dead have evolved, from 0 at the outbreak to 1.
    fn dread(&self) -> f64 {
        (self.days / 600.0).min(1.0)
    }

    fn within(&self, x: usize) -> bool {
        x + self.left >= HOME && x <= HOME + self.right
    }

    fn taken(&self, x: usize) -> bool {
        x == HOME && self.survivor.is_some()
            || self.ally.as_ref().is_some_and(|ally| ally.x == x)
            || self.monster_at(x).is_some()
    }

    fn monster_at(&self, x: usize) -> Option<usize> {
        self.monsters
            .iter()
            .position(|monster| monster.x == x && monster.hp > 0.0)
    }

    /// Whether firelight falls on `x`.
    fn lit(&self, x: usize) -> bool {
        (x.saturating_sub(2)..=(x + 2).min(SPAN - 1)).any(|at| self.ground[at].fire > 0)
    }

    /// Whether the survivor can see `monster`.
    fn seen(&self, monster: &Monster) -> bool {
        let far = gap(monster.x);
        let lit = self.lit(monster.x);
        if !self.within(monster.x) || self.ground[monster.x].smoke > 0 && far > 2 {
            return false;
        }
        match monster.kind.breed().power {
            Power::Shroud => far <= 3 || lit,
            _ => lit || far <= 7 + cell(9.0 * self.daylight()),
        }
    }

    /// The nearest monster in sight on one side, within `reach`.
    fn prey(&self, right: bool, reach: usize) -> Option<usize> {
        (0..self.monsters.len())
            .filter(|&i| {
                let monster = &self.monsters[i];
                monster.hp > 0.0
                    && (monster.x > HOME) == right
                    && gap(monster.x) <= reach
                    && self.seen(monster)
            })
            .min_by_key(|&i| gap(self.monsters[i].x))
    }

    fn show(&mut self, fx: Fx, life: f64) {
        self.effects.push(Effect { fx, age: 0.0, life });
    }

    /// Spatters `amount` of blood at `x` and on past it, away from the survivor.
    fn spatter(&mut self, x: usize, amount: f64) {
        for (at, share) in [
            (x, 1.0),
            (outward(x, 1), 0.6),
            (outward(x, 2), 0.3),
            (if x == HOME { x } else { inward(x) }, 0.2),
        ] {
            let blood = &mut self.ground[at].blood;
            *blood = (*blood + amount * share).min(1.0);
        }
    }

    /// Flings `count` gibs from `x`.
    fn gib(&mut self, x: usize, count: usize) {
        for _ in 0..count {
            let speed =
                (4.0 + 12.0 * self.rng.unit()) * if self.rng.chance(0.5) { 1.0 } else { -1.0 };
            self.gibs.push(Gib {
                x: real(x) + 0.5,
                speed,
                glyph: GIBS[self.rng.below(GIBS.len())],
                age: 0.0,
                life: 0.15 + 0.3 * self.rng.unit(),
            });
        }
        self.spatter(x, 0.8);
    }

    /// Wounds monster `i` by `harm`; one blown far past dead is gibbed.
    fn wound(&mut self, i: usize, harm: f64, fate: Fate) {
        let monster = &mut self.monsters[i];
        monster.hp -= harm;
        monster.struck = STRUCK;
        monster.fate = if monster.hp < -45.0 && fate == Fate::Felled {
            Fate::Gibbed
        } else {
            fate
        };
        let x = monster.x;
        self.spatter(x, (harm / 220.0).min(0.6));
    }

    /// Hurts the survivor by `harm`, and kills them if that is too much.
    fn maul(&mut self, harm: f64) {
        let Some(me) = self.survivor.as_mut() else {
            return;
        };
        // their leathers take a third of it
        me.hp -= harm * 2.0 / 3.0;
        me.hurt = HURT;
        let dead = me.hp <= 0.0;
        self.spatter(HOME, (harm / 40.0).min(1.0));
        if dead && let Some(me) = self.survivor.take() {
            self.gib(HOME, 4);
            self.corpses.push(Corpse {
                x: HOME,
                kind: Kind::Risen,
                tint: me.tint,
                age: 0,
                rising: None,
            });
            self.risen = Some(me.tint);
            self.vacant = MOURN;
            self.missiles.clear();
        }
    }

    /// An explosion at `at`: it harms everything within `reach`, the survivor a little, and
    /// leaves no corpse whole.
    fn blast(&mut self, at: usize, reach: usize, harm: f64) {
        self.show(Fx::Blast { at, reach }, 0.75);
        let near = |x: usize| 1.0 - real(x.abs_diff(at)) / real(reach + 1);
        for i in 0..self.monsters.len() {
            let x = self.monsters[i].x;
            if self.monsters[i].hp > 0.0 && x.abs_diff(at) <= reach {
                self.wound(i, harm * near(x), Fate::Gibbed);
            }
        }
        if let Some(ally) = self
            .ally
            .as_mut()
            .filter(|ally| ally.x.abs_diff(at) <= reach)
        {
            ally.hp -= 0.3 * harm * near(ally.x);
        }
        if gap(at) <= reach {
            self.maul(0.15 * harm * near(HOME));
        }
        self.corpses
            .retain(|corpse| corpse.x == HOME || corpse.x.abs_diff(at) > reach);
        for x in at.saturating_sub(reach)..=(at + reach).min(SPAN - 1) {
            self.ground[x].smoke = 0;
        }
    }

    /// Sets the tiles from `from` to `to` alight for some turns.
    fn ignite(&mut self, from: usize, to: usize) {
        for x in from.min(to)..=from.max(to).min(SPAN - 1) {
            if x != HOME {
                self.ground[x].fire = 6 + self.rng.below(5);
            }
        }
    }

    /// Sends a monster of `kind` in from one end of the street on show.
    fn spawn(&mut self, kind: Kind, tint: Option<Rgb>) {
        let right = self.left < 3 || self.rng.chance(0.5);
        let edge = if right { self.right } else { self.left };
        let past = 1 + self.rng.below(3);
        let Some(x) = (past..past + 4)
            .map(|past| off(right, edge + past))
            .find(|&x| !self.taken(x))
        else {
            return;
        };
        let breed = kind.breed();
        self.monsters.push(Monster {
            kind,
            tint: tint.unwrap_or(breed.tint),
            x,
            hp: breed.hp,
            wait: 1 + self.rng.below(breed.pace),
            cool: 2 + self.rng.below(4),
            burning: 0,
            struck: 0.0,
            fate: Fate::Felled,
        });
    }

    /// Draws the next breed for the director to send.
    fn draft(&mut self) -> Kind {
        let dread = self.dread();
        let weight = |&(_, base, gain): &(Kind, f64, f64)| base + gain * dread;
        let mut draw = self.rng.unit() * DRAFT.iter().map(weight).sum::<f64>();
        for entry in &DRAFT {
            draw -= weight(entry);
            if draw < 0.0 {
                return entry.0;
            }
        }
        Kind::Zombie
    }

    /// The director: gathers toll with the work and sends the next of the dead when it can pay
    /// for it. It spares a wounded survivor until their doom has come.
    fn muster(&mut self, spell: Spell, work: f64) {
        let Some(me) = &self.survivor else {
            return;
        };
        let doomed = self.doom <= 0.0;
        let mercy = if doomed {
            2.5
        } else {
            0.15 + 0.85 * smooth(20.0, 60.0, me.hp)
        };
        let living = self
            .monsters
            .iter()
            .filter(|monster| monster.hp > 0.0)
            .count();
        // it keeps the street as full as the work is brisk
        let wanted = 3.0 + 5.0 * work.min(1.5) + if doomed { 4.0 } else { 0.0 };
        self.pressure += match spell {
            Spell::Busy => 0.07 * (wanted - real(living)).max(0.5) * mercy,
            Spell::Wait => 0.02,
            Spell::Idle => 0.0,
        };
        self.pressure = self.pressure.min(12.0);
        if self.pressure >= self.next.breed().toll && living < CROWD {
            self.pressure -= self.next.breed().toll;
            let kind = self.next;
            self.next = self.draft();
            self.spawn(kind, None);
        }
    }

    /// The long tail: what happens only now and then.
    fn befall(&mut self) {
        let dread = self.dread();
        if self.rng.chance(1.0 / 800.0) {
            self.spawn(Kind::Moose, None);
        }
        if dread > 0.5 && self.rng.chance(1.0 / 3500.0) {
            self.spawn(Kind::Jabberwock, None);
        }
        if dread > 0.2 && self.rng.chance(1.0 / 1400.0) {
            // a mi-go steps out of a portal in plain sight
            let right = self.left < 8 || self.rng.chance(0.5);
            let x = off(right, 5 + self.rng.below(3));
            if !self.taken(x) {
                self.show(Fx::Ring { at: x }, 0.5);
                self.show(
                    Fx::Flash {
                        at: Some(x),
                        power: 1.0,
                    },
                    0.4,
                );
                let breed = Kind::Migo.breed();
                self.monsters.push(Monster {
                    kind: Kind::Migo,
                    tint: breed.tint,
                    x,
                    hp: breed.hp,
                    wait: 3,
                    cool: 0,
                    burning: 0,
                    struck: STRUCK,
                    fate: Fate::Felled,
                });
            }
        }
        if self.storm == 0 && self.rng.chance(1.0 / 1100.0) {
            self.storm = 70;
        }
        if self.ally.is_none() && self.rng.chance(1.0 / 1500.0) {
            let right = self.left < 4 || self.rng.chance(0.5);
            let x = off(right, 2);
            if !self.taken(x) {
                self.ally = Some(Ally {
                    x,
                    tint: SKIN[self.rng.below(SKIN.len())],
                    hp: 80.0,
                    cool: 2,
                });
            }
        }
        if self.rng.chance(1.0 / 600.0) {
            self.cache();
        }
    }

    /// The survivor comes by a cache: a long arm they lacked, or failing that a launcher, and
    /// things to throw.
    fn cache(&mut self) {
        let pick = LONG[self.rng.below(LONG.len())];
        let Some(me) = self.survivor.as_mut() else {
            return;
        };
        let find = if me.arsenal.iter().any(|gun| gun.arm == pick) {
            Arm::Launcher
        } else {
            pick
        };
        match me.arsenal.iter_mut().find(|gun| gun.arm == find) {
            Some(gun) => gun.spare += 2 * find.make().clip,
            None => me.arsenal.push(Gun::full(find, 3)),
        }
        me.grenades += 2;
        me.firebombs += 1;
    }

    /// The thunderstorm: now and then a bolt comes down somewhere on the street.
    fn thunder(&mut self) {
        self.storm -= 1;
        if !self.rng.chance(1.0 / 9.0) {
            return;
        }
        let right = self.left < 4 || self.rng.chance(0.5);
        let edge = if right { self.right } else { self.left };
        let at = off(right, 3 + self.rng.below(edge.saturating_sub(2).max(1)));
        self.show(
            Fx::Flash {
                at: None,
                power: 0.7,
            },
            0.35,
        );
        self.blast(at, 1, 170.0);
        self.ignite(at, at);
    }

    /// The survivor's turn.
    fn act(&mut self) {
        let Some(mut me) = self.survivor.take() else {
            return;
        };
        self.resolve(&mut me);
        self.survivor = Some(me);
    }

    fn resolve(&mut self, me: &mut Survivor) {
        me.blind = me.blind.saturating_sub(1);
        if me.stun > 0 {
            me.stun -= 1;
            return;
        }
        let beset = self.prey(false, 1).or_else(|| self.prey(true, 1)).is_some();
        if beset && me.doing != Doing::Nothing {
            // no time for that with teeth at their throat
            (me.doing, me.busy) = (Doing::Nothing, 0);
        }
        if me.busy > 0 {
            me.busy -= 1;
            if me.busy == 0 {
                match me.doing {
                    Doing::Reload => {
                        let gun = &mut me.arsenal[me.wield];
                        let rounds = (gun.arm.make().clip - gun.loaded).min(gun.spare);
                        gun.loaded += rounds;
                        gun.spare -= rounds;
                    }
                    Doing::Bandage => me.hp = (me.hp + 18.0).min(100.0),
                    Doing::Nothing => {}
                }
                me.doing = Doing::Nothing;
            }
            return;
        }
        let nearest = [self.prey(false, SPAN), self.prey(true, SPAN)]
            .into_iter()
            .flatten()
            .min_by_key(|&i| {
                let monster = &self.monsters[i];
                gap(monster.x).saturating_sub(1) * monster.kind.breed().pace
            });
        let Some(target) = nearest else {
            // a quiet street: top up a gun, then see to the wounds
            let low = me
                .arsenal
                .iter()
                .position(|gun| 2 * gun.loaded <= gun.arm.make().clip && gun.spare > 0);
            if let Some(low) = low {
                me.wield = low;
                (me.doing, me.busy) = (Doing::Reload, me.arsenal[low].arm.make().reload);
            } else if me.hp < 90.0 {
                (me.doing, me.busy) = (Doing::Bandage, 3);
            }
            return;
        };
        let (x, hp) = (self.monsters[target].x, self.monsters[target].hp);
        let (far, right) = (gap(x), x > HOME);
        if far > 3 && me.hp < 55.0 {
            (me.doing, me.busy) = (Doing::Bandage, 3);
            return;
        }
        let crowd = |from: usize, to: usize| {
            self.monsters
                .iter()
                .filter(|monster| {
                    monster.hp > 0.0
                        && (monster.x > HOME) == right
                        && (from..=to).contains(&gap(monster.x))
                        && self.seen(monster)
                })
                .count()
        };
        let (close, lined, pack, mob) = (crowd(1, 4), crowd(1, 16), crowd(3, 9), crowd(2, 7));
        if far >= 3 && pack >= 3 && me.grenades > 0 && self.rng.chance(0.45) {
            me.grenades -= 1;
            self.missiles.push(Missile {
                x: real(HOME) + 0.5,
                to: off(right, (far + 2).min(8)),
                load: Load::Grenade,
            });
            return;
        }
        if (2..=5).contains(&far) && mob >= 2 && me.firebombs > 0 && self.rng.chance(0.3) {
            me.firebombs -= 1;
            self.missiles.push(Missile {
                x: real(HOME) + 0.5,
                to: off(right, far + 2),
                load: Load::Firebomb,
            });
            return;
        }
        let score = |gun: &Gun| -> f64 {
            let fit = match gun.arm {
                Arm::Shotgun if far <= 2 => 5.0,
                Arm::Shotgun if far <= 4 => 3.2,
                Arm::Flamer if close >= 2 => 4.5,
                Arm::Flamer if far <= 4 => 1.0,
                Arm::Laser if lined >= 3 => 4.2,
                Arm::Laser => 2.2,
                Arm::Rifle if far >= 6 => 3.6,
                Arm::Rifle => 2.0,
                Arm::Smg if far <= 6 => 2.8,
                Arm::Smg => 1.5,
                Arm::Pistol if far <= 9 => 2.3,
                Arm::Launcher if far >= 5 && (hp > 250.0 || pack >= 4) => 6.0,
                _ => 0.0,
            };
            match (gun.loaded, gun.spare) {
                (0, 0) => -1.0,
                (0, _) => 0.6 * fit,
                _ => fit,
            }
        };
        let best = (0..me.arsenal.len())
            .max_by(|&a, &b| score(&me.arsenal[a]).total_cmp(&score(&me.arsenal[b])))
            .unwrap_or(me.wield);
        let held = &me.arsenal[me.wield];
        // what is at arm's length gets the blade, unless the gun in hand is made for it
        let handy = matches!(held.arm, Arm::Shotgun | Arm::Smg | Arm::Flamer) && held.loaded > 0;
        if far == 1 && (!handy || hp <= 45.0) {
            let harm = 40.0 + 35.0 * self.rng.unit();
            self.wound(target, harm, Fate::Felled);
            return;
        }
        if best != me.wield && score(&me.arsenal[best]) > score(held) + 1.0 {
            me.wield = best;
            me.busy = 1;
            return;
        }
        let make = held.arm.make();
        if held.loaded == 0 {
            if held.spare > 0 && far > 1 {
                (me.doing, me.busy) = (Doing::Reload, make.reload);
            }
            return;
        }
        if far > make.reach {
            if far > 5 && 2 * held.loaded < make.clip && held.spare > 0 {
                (me.doing, me.busy) = (Doing::Reload, make.reload);
            } else if far > 5 && me.hp < 60.0 {
                (me.doing, me.busy) = (Doing::Bandage, 3);
            }
            return;
        }
        let (arm, rounds) = (held.arm, make.burst.min(held.loaded));
        me.arsenal[me.wield].loaded -= rounds;
        me.busy = make.cost - 1;
        self.show(
            Fx::Flash {
                at: Some(HOME),
                power: 0.45,
            },
            0.1,
        );
        let blind = if me.blind > 0 { 0.35 } else { 0.0 };
        match arm {
            Arm::Pistol | Arm::Smg | Arm::Rifle => {
                for _ in 0..rounds {
                    self.bullet(HOME, right, &make, blind, arm == Arm::Rifle);
                }
            }
            Arm::Shotgun => self.buckshot(right, &make),
            Arm::Laser => {
                let end = off(right, if right { self.right } else { self.left });
                self.show(
                    Fx::Beam {
                        from: off(right, 1),
                        to: end,
                    },
                    0.24,
                );
                for i in 0..self.monsters.len() {
                    let monster = &mut self.monsters[i];
                    if monster.hp > 0.0
                        && (monster.x > HOME) == right
                        && between(HOME, end, monster.x)
                    {
                        if self.rng.chance(0.25) {
                            monster.burning = 4;
                        }
                        self.wound(i, make.harm, Fate::Felled);
                    }
                }
            }
            Arm::Flamer => {
                self.ignite(off(right, 1), off(right, make.reach));
                self.show(
                    Fx::Flash {
                        at: Some(off(right, 2)),
                        power: 0.8,
                    },
                    0.3,
                );
            }
            Arm::Launcher => self.missiles.push(Missile {
                x: real(HOME) + 0.5,
                to: x,
                load: Load::Rocket,
            }),
        }
    }

    /// One round from `from` down one side: it hits the nearest of the dead in sight or flies on.
    fn bullet(&mut self, from: usize, right: bool, make: &Make, blind: f64, pierces: bool) {
        let reach = make.reach.min(if right { self.right } else { self.left });
        let odds = |far: usize| make.aim - make.falloff * real(far) - blind;
        let hit = self
            .prey(right, reach)
            .filter(|&i| self.monsters[i].x.abs_diff(from) > 0)
            .filter(|&i| {
                let far = gap(self.monsters[i].x);
                self.rng.chance(odds(far))
            });
        let Some(i) = hit else {
            let to = off(right, reach);
            self.show(
                Fx::Tracer {
                    from,
                    to,
                    tint: make.tint,
                },
                real(reach) / BULLET + 0.07,
            );
            return;
        };
        let x = self.monsters[i].x;
        self.show(
            Fx::Tracer {
                from,
                to: x,
                tint: make.tint,
            },
            real(gap(x)) / BULLET + 0.07,
        );
        let crit = if self.rng.chance(0.12) { 1.9 } else { 1.0 };
        let harm = make.harm * crit * (0.8 + 0.4 * self.rng.unit());
        let plate = self.monsters[i].kind.breed().plate;
        self.wound(i, harm * (1.0 - plate), Fate::Felled);
        if pierces {
            let behind = (1..=3)
                .filter_map(|past| self.monster_at(outward(x, past)))
                .find(|&j| j != i);
            if let Some(j) = behind {
                self.wound(j, 0.6 * harm, Fate::Felled);
            }
        }
    }

    /// A shell of buckshot down one side: it shreds the nearest, throws it back a tile and
    /// peppers the one behind.
    fn buckshot(&mut self, right: bool, make: &Make) {
        let Some(i) = self.prey(right, make.reach) else {
            self.show(
                Fx::Spray {
                    from: off(right, 1),
                    to: off(right, make.reach),
                },
                0.14,
            );
            return;
        };
        let x = self.monsters[i].x;
        let far = gap(x);
        self.show(
            Fx::Spray {
                from: off(right, 1),
                to: outward(x, 1),
            },
            0.14,
        );
        let harm = make.harm * (1.15 - 0.15 * real(far)) * (0.8 + 0.4 * self.rng.unit());
        let breed = self.monsters[i].kind.breed();
        self.wound(i, harm * (1.0 - 0.5 * breed.plate), Fate::Felled);
        if let Some(j) = (1..=2).find_map(|past| self.monster_at(outward(x, past))) {
            self.wound(j, 0.4 * harm, Fate::Felled);
        }
        let back = outward(x, 1);
        if !breed.big && back != x && !self.taken(back) {
            self.monsters[i].x = back;
        }
    }

    /// The other survivor's turn: they shoot down their own side, and fall where they stand.
    fn assist(&mut self) {
        let Some(mut ally) = self.ally.take() else {
            return;
        };
        if ally.hp <= 0.0 {
            self.gib(ally.x, 3);
            self.corpses.push(Corpse {
                x: ally.x,
                kind: Kind::Risen,
                tint: ally.tint,
                age: 0,
                rising: Some(14),
            });
            return;
        }
        ally.cool = ally.cool.saturating_sub(1);
        if ally.cool == 0 {
            ally.cool = 2;
            self.bullet(ally.x, ally.x > HOME, &Arm::Pistol.make(), 0.1, false);
        }
        self.ally = Some(ally);
    }

    /// With no survivor the street waits: the dead wander off, and then someone new arrives.
    fn mourn(&mut self) {
        self.vacant -= TURN;
        let empty = !self.monsters.iter().any(|monster| self.within(monster.x));
        if self.vacant > 0.0 || !empty && self.vacant > -10.0 {
            return;
        }
        self.monsters.clear();
        self.corpses.retain(|corpse| corpse.x != HOME);
        self.survivor = Some(Survivor::new(&mut self.rng));
        self.doom = doom(&mut self.rng);
        self.pressure = 0.0;
        if let Some(tint) = self.risen.take() {
            self.spawn(Kind::Risen, Some(tint));
        }
    }

    /// What lies on the street does its work: fire, acid, smoke and bile wear off, and burn what
    /// stands in them.
    fn smolder(&mut self) {
        for i in 0..self.monsters.len() {
            let tile = self.ground[self.monsters[i].x];
            let monster = &mut self.monsters[i];
            if monster.hp <= 0.0 {
                continue;
            }
            if tile.fire > 0 {
                monster.burning = monster.burning.max(5);
            }
            let scald = if tile.acid > 0 { 6.0 } else { 0.0 };
            let harm = scald + if monster.burning > 0 { 16.0 } else { 0.0 };
            monster.burning = monster.burning.saturating_sub(1);
            if harm > 0.0 {
                monster.hp -= harm;
                monster.fate = Fate::Charred;
            }
        }
        let here = self.ground[HOME];
        if here.fire > 0 || here.acid > 0 {
            self.maul(3.0);
        }
        for tile in &mut self.ground {
            tile.fire = tile.fire.saturating_sub(1);
            tile.acid = tile.acid.saturating_sub(1);
            tile.smoke = tile.smoke.saturating_sub(1);
            tile.bile = tile.bile.saturating_sub(1);
        }
    }

    /// Clears away the monsters that died, each in the manner of its death and its breed.
    fn reap(&mut self) {
        let mut i = 0;
        while i < self.monsters.len() {
            if self.monsters[i].hp > 0.0 {
                i += 1;
                continue;
            }
            let dead = self.monsters.swap_remove(i);
            let x = dead.x;
            match dead.fate {
                Fate::Gone => continue,
                Fate::Gibbed => {
                    let count = 3 + self.rng.below(4);
                    self.gib(x, count);
                }
                Fate::Felled | Fate::Charred => {
                    self.corpses.push(Corpse {
                        x,
                        kind: dead.kind,
                        tint: if dead.fate == Fate::Charred {
                            SOOT
                        } else {
                            dead.tint
                        },
                        age: 0,
                        rising: None,
                    });
                    if self.corpses.len() > 32 {
                        self.corpses.remove(0);
                    }
                }
            }
            // the survivor scavenges what the dead carried
            if self.rng.chance(0.3)
                && let Some(me) = self.survivor.as_mut()
            {
                let pick = self.rng.below(me.arsenal.len());
                let gun = &mut me.arsenal[pick];
                gun.spare += (gun.arm.make().clip / 2).max(1);
            }
            match dead.kind.breed().power {
                Power::Burst => {
                    for at in x.saturating_sub(2)..=(x + 2).min(SPAN - 1) {
                        self.ground[at].bile = 12;
                    }
                    self.show(
                        Fx::Flash {
                            at: Some(x),
                            power: 0.5,
                        },
                        0.2,
                    );
                    if gap(x) <= 2
                        && let Some(me) = self.survivor.as_mut()
                    {
                        me.blind = 8;
                    }
                    // the stench draws more of them
                    self.pressure += 1.5;
                }
                Power::Shock if gap(x) <= 2 => {
                    self.show(Fx::Zap { from: x, to: HOME }, 0.22);
                    if let Some(me) = self.survivor.as_mut() {
                        me.stun = me.stun.max(1);
                    }
                }
                Power::Smoke => {
                    for at in x.saturating_sub(2)..=(x + 2).min(SPAN - 1) {
                        self.ground[at].smoke = 8;
                    }
                }
                Power::Supply => {
                    if let Some(me) = self.survivor.as_mut() {
                        for gun in &mut me.arsenal {
                            gun.spare += gun.arm.make().clip;
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// The monsters' turn, the nearest first so that the ones behind can follow.
    fn shamble(&mut self) {
        let mut order: Vec<usize> = (0..self.monsters.len()).collect();
        order.sort_by_key(|&i| gap(self.monsters[i].x));
        let fringe = self.left.max(self.right) + 3;
        for i in order {
            let monster = &mut self.monsters[i];
            if monster.hp <= 0.0 {
                continue;
            }
            monster.wait = monster.wait.saturating_sub(1);
            monster.cool = monster.cool.saturating_sub(1);
            let (x, wait, cool) = (monster.x, monster.wait, monster.cool);
            let breed = monster.kind.breed();
            let far = gap(x);
            if self.survivor.is_none() {
                // nothing left to eat: it wanders off the way it came
                let out = outward(x, 1);
                if far > fringe || out == x {
                    (self.monsters[i].hp, self.monsters[i].fate) = (0.0, Fate::Gone);
                } else if wait == 0 && !self.taken(out) {
                    (self.monsters[i].x, self.monsters[i].wait) = (out, breed.pace);
                }
                continue;
            }
            let shown = self.within(x);
            match breed.power {
                Power::Spit if shown && cool == 0 && (3..=7).contains(&far) => {
                    self.missiles.push(Missile {
                        x: real(x) + 0.5,
                        to: HOME,
                        load: Load::Spit,
                    });
                    (self.monsters[i].cool, self.monsters[i].wait) = (9, 2);
                    continue;
                }
                Power::Shock if cool == 0 && far <= 3 => {
                    self.show(Fx::Zap { from: x, to: HOME }, 0.22);
                    self.maul(5.0);
                    if let Some(me) = self.survivor.as_mut() {
                        me.stun = 1;
                    }
                    self.monsters[i].cool = 10;
                    continue;
                }
                Power::Smoke if cool == 0 => {
                    for at in x.saturating_sub(1)..=(x + 1).min(SPAN - 1) {
                        self.ground[at].smoke = 7;
                    }
                    self.monsters[i].cool = 5;
                }
                Power::Screech if shown && cool == 0 && far <= 9 => {
                    self.show(Fx::Ring { at: x }, 0.7);
                    self.pressure += 5.0;
                    self.monsters[i].cool = 40;
                    continue;
                }
                Power::Raise if cool == 0 => {
                    let fallen = self
                        .corpses
                        .iter_mut()
                        .filter(|corpse| corpse.rising.is_none() && corpse.x != HOME)
                        .find(|corpse| corpse.x.abs_diff(x) <= 7);
                    if let Some(corpse) = fallen {
                        corpse.rising = Some(4);
                        self.monsters[i].cool = 9;
                    }
                }
                _ => {}
            }
            if wait > 0 {
                continue;
            }
            let next = inward(x);
            let blocker = self.monster_at(next);
            if next == HOME {
                let bite = breed.bite * (0.6 + 0.6 * self.rng.unit());
                self.maul(bite);
                self.monsters[i].wait = breed.pace.max(3);
            } else if let Some(ally) = self.ally.as_mut().filter(|ally| ally.x == next) {
                ally.hp -= breed.bite;
                self.monsters[i].wait = breed.pace.max(2);
            } else if breed.power == Power::Raise && far <= 6 {
                self.monsters[i].wait = breed.pace;
            } else if let Some(j) = blocker {
                if breed.power == Power::Trample {
                    (self.monsters[j].hp, self.monsters[j].fate) = (0.0, Fate::Gibbed);
                }
            } else {
                let leap = inward(next);
                let leaps =
                    breed.power == Power::Leap && (3..=4).contains(&far) && !self.taken(leap);
                self.monsters[i].x = if leaps { leap } else { next };
                self.monsters[i].wait = breed.pace;
            }
        }
    }

    /// The fallen: a body something is raising gets up, one left whole may get up by itself, and
    /// the rest rot away.
    fn fester(&mut self) {
        let mut i = 0;
        while i < self.corpses.len() {
            let corpse = &mut self.corpses[i];
            corpse.age += 1;
            corpse.rising = corpse.rising.map(|turns| turns.saturating_sub(1));
            let (x, age, tint) = (corpse.x, corpse.age, corpse.tint);
            let whole = tint != SOOT && x != HOME;
            if corpse.rising.is_none() && whole && age == 45 && self.rng.chance(0.12) {
                self.corpses[i].rising = Some(5);
            }
            let (kind, rising) = (self.corpses[i].kind, self.corpses[i].rising);
            if rising == Some(0) && !self.taken(x) {
                let kind = if kind == Kind::Risen {
                    kind
                } else {
                    Kind::Zombie
                };
                self.monsters.push(Monster {
                    kind,
                    tint: if kind == Kind::Risen { tint } else { ROT },
                    x,
                    hp: 0.75 * kind.breed().hp,
                    wait: 2,
                    cool: 0,
                    burning: 0,
                    struck: STRUCK,
                    fate: Fate::Felled,
                });
                self.corpses.swap_remove(i);
            } else if age > 70 && rising.is_none() && x != HOME {
                self.corpses.swap_remove(i);
            } else {
                i += 1;
            }
        }
    }

    /// One turn of the game.
    fn turn(&mut self, spell: Spell, work: f64) {
        let busy = spell == Spell::Busy;
        if busy {
            if self.doom > 0.0 && self.doom <= TURN && self.survivor.is_some() {
                // their doom comes for them in person
                self.spawn(Kind::Hulk, None);
                self.spawn(Kind::Brute, None);
            }
            self.doom -= TURN;
            self.days += TURN;
        }
        self.smolder();
        if self.survivor.is_some() {
            self.muster(spell, work);
            if busy {
                self.befall();
            }
            self.act();
            self.reap();
            self.assist();
        } else {
            self.mourn();
        }
        self.reap();
        self.shamble();
        self.reap();
        self.fester();
        if self.storm > 0 {
            self.thunder();
            self.reap();
        }
    }

    /// What moves between turns: flashes fade, gibs fly, and things in flight land.
    fn animate(&mut self) {
        for effect in &mut self.effects {
            effect.age += TICK_SECS;
        }
        self.effects.retain(|effect| effect.age < effect.life);
        let mut i = 0;
        while i < self.gibs.len() {
            let gib = &mut self.gibs[i];
            gib.x += TICK_SECS * gib.speed;
            gib.age += TICK_SECS;
            if gib.age < gib.life && (0.0..real(SPAN)).contains(&gib.x) {
                i += 1;
            } else {
                let at = cell(gib.x).min(SPAN - 1);
                self.ground[at].blood = (self.ground[at].blood + 0.25).min(1.0);
                self.gibs.swap_remove(i);
            }
        }
        for monster in &mut self.monsters {
            monster.struck = (monster.struck - TICK_SECS).max(0.0);
        }
        if let Some(me) = self.survivor.as_mut() {
            me.hurt = (me.hurt - TICK_SECS).max(0.0);
            me.arriving = (me.arriving - TICK_SECS).max(0.0);
        }
        let dry = (-TICK_SECS / 9.0_f64).exp();
        for tile in &mut self.ground {
            tile.blood *= dry;
        }
        let mut i = 0;
        while i < self.missiles.len() {
            let missile = &mut self.missiles[i];
            let pace = if missile.load == Load::Rocket {
                3.0 * LOB
            } else {
                LOB
            };
            let aim = real(missile.to) + 0.5;
            let step = TICK_SECS * pace;
            if (aim - missile.x).abs() > step {
                missile.x += step.copysign(aim - missile.x);
                i += 1;
                continue;
            }
            let landed = self.missiles.swap_remove(i);
            let at = landed.to;
            match landed.load {
                Load::Grenade => self.blast(at, 3, 170.0),
                Load::Rocket => self.blast(at, 4, 300.0),
                Load::Firebomb => {
                    self.ignite(at.saturating_sub(2), at + 2);
                    self.show(
                        Fx::Flash {
                            at: Some(at),
                            power: 0.9,
                        },
                        0.35,
                    );
                }
                Load::Spit => {
                    self.ground[at].acid = 3;
                    self.maul(6.0);
                }
            }
        }
    }
}

impl Shader for Cataclysm {
    fn tick(&mut self, stage: &Stage) {
        let letters = stage.caption.len();
        self.left = (letters / 2).min(HOME - 4);
        self.right = (letters - letters / 2 + TAIL)
            .saturating_sub(1)
            .min(SPAN - HOME - 6);
        self.clock += TICK_SECS;
        self.animate();
        let work = stage.flow(/*window*/ 0.8) / 100.0;
        let tempo = if stage.busy() {
            0.6 + 0.4 * work.min(1.0) + 0.25 * work.max(1.0).ln()
        } else {
            0.6
        };
        self.beat += TICK_SECS * tempo / TURN;
        while self.beat >= 1.0 {
            self.beat -= 1.0;
            self.turn(stage.spell, work);
        }
    }

    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let paint = Paint {
            game: self,
            palette,
        };
        let letters = stage.caption.len();
        let street = |at: usize| (HOME + at).checked_sub(letters / 2).filter(|&x| x < SPAN);
        canvas.letters = stage.letters(|i, letter| match street(i) {
            Some(x) => paint.tile(x, letter.trim().is_empty(), false),
            None => Ink::default(),
        });
        canvas.tail = (letters..letters + TAIL)
            .map(|at| street(at).map_or_else(Ink::default, |x| paint.tile(x, true, true)))
            .collect();
        canvas.mark = paint.mark();
    }

    fn bullet(&self, _stage: &Stage, palette: Palette) -> Ink {
        match &self.survivor {
            Some(me) => Ink::of('@').fg(palette.legible(me.tint)).bold(true),
            None => Ink::of('%').fg(palette.legible(BLOOD)),
        }
    }
}

/// One frame's paint of the street.
struct Paint<'a> {
    game: &'a Cataclysm,
    palette: Palette,
}

impl Paint<'_> {
    /// Whether an alternation with half period `half` shows its second face now.
    fn blink(&self, half: f64) -> bool {
        frac(self.game.clock / (2.0 * half)) >= 0.5
    }

    /// A flame's color at `x` now.
    fn flame(&self, x: usize) -> Rgb {
        if frac(self.game.clock / (2.0 * FLICKER) + hash(self.game.seed ^ salt(x))) < 0.5 {
            FLAME
        } else {
            BLAZE
        }
    }

    /// The mark: the survivor's health, and the rounds left in their gun.
    fn mark(&self) -> Vec<Ink> {
        let palette = self.palette;
        let Some(me) = &self.game.survivor else {
            return vec![Ink::of('%').fg(palette.legible(BLOOD)), Ink::of(' ')];
        };
        let health = if me.hurt > 0.0 {
            WHITE
        } else {
            ramp(&[GORE, CORAL, SUN, MINT], me.hp / 100.0)
        };
        let gun = &me.arsenal[me.wield];
        let make = gun.arm.make();
        let rounds = (7 * gun.loaded).div_ceil(make.clip).min(7);
        let loading = me.doing == Doing::Reload && self.blink(BLINK);
        let chamber = if gun.loaded == 0 || loading {
            Ink::of(BARS[0]).fg(palette.grey(0.4))
        } else {
            Ink::of(BARS[rounds]).fg(palette.legible(make.tint))
        };
        vec![Ink::of('♥').fg(palette.legible(health)).bold(true), chamber]
    }

    /// How much light falls on `x`, and how much of it is firelight.
    fn light(&self, x: usize) -> (f64, f64) {
        let game = self.game;
        let mut light = 0.18 + 0.6 * game.daylight();
        if game.survivor.is_some() {
            light += 0.55 * glow(real(gap(x)), 3.0);
        }
        let mut heat = (x.saturating_sub(3)..=(x + 3).min(SPAN - 1))
            .filter(|&at| game.ground[at].fire > 0)
            .map(|at| 0.3 * glow(real(at.abs_diff(x)), 1.5))
            .sum::<f64>();
        for effect in &game.effects {
            let fade = 1.0 - effect.age / effect.life;
            match effect.fx {
                Fx::Flash {
                    at: Some(at),
                    power,
                } => {
                    heat += power * fade * glow(real(at.abs_diff(x)), 2.5);
                }
                Fx::Flash { at: None, power } => light += power * fade,
                Fx::Blast { at, reach } => {
                    heat += fade * glow(real(at.abs_diff(x)), 1.5 * real(reach));
                }
                _ => {}
            }
        }
        ((light + heat).min(1.0), heat.min(1.0))
    }

    fn survivor(&self, me: &Survivor) -> Ink {
        let palette = self.palette;
        let alternate = self.blink(BLINK);
        let (glyph, tint) = if me.stun > 0 && alternate {
            ('*', SPARK)
        } else if me.doing == Doing::Reload && alternate {
            ('=', BRASS)
        } else if me.doing == Doing::Bandage && alternate {
            ('+', MINT)
        } else if me.blind > 0 && alternate {
            ('@', BILE)
        } else {
            ('@', me.tint)
        };
        let tint = if me.hurt > 0.0 && self.blink(FLICKER) {
            GORE
        } else {
            tint
        };
        let ink = Ink::of(glyph).fg(palette.legible(tint)).bold(true);
        if me.arriving > 0.0 && alternate {
            ink.bg(palette.grey(0.35))
        } else {
            ink
        }
    }

    fn monster(&self, monster: &Monster, light: f64) -> Ink {
        let palette = self.palette;
        let breed = monster.kind.breed();
        let tint = if monster.struck > 0.0 {
            WHITE
        } else if monster.burning > 0 {
            self.flame(monster.x)
        } else {
            monster.tint
        };
        let seen = palette
            .legible(tint)
            .blend(palette.grey(0.4), 0.45 + 0.55 * light);
        let ink = Ink::of(breed.glyph).fg(seen).bold(true);
        if breed.big {
            ink.bg(monster.tint.blend(palette.bg, 0.3))
        } else {
            ink
        }
    }

    /// The thing on tile `x` that stands in for its letter, the liveliest first; a `blank` tile
    /// shows what only lies there too.
    fn thing(&self, x: usize, blank: bool, light: f64) -> Option<Ink> {
        let game = self.game;
        let palette = self.palette;
        if let Some(me) = game.survivor.as_ref().filter(|_| x == HOME) {
            return Some(self.survivor(me));
        }
        if let Some(ally) = game.ally.as_ref().filter(|ally| ally.x == x) {
            return Some(Ink::of('@').fg(palette.legible(ally.tint)));
        }
        if let Some(missile) = game.missiles.iter().find(|missile| cell(missile.x) == x) {
            let (glyph, tint) = match missile.load {
                Load::Grenade => ('o', ASH),
                Load::Firebomb => ('!', self.flame(x)),
                Load::Spit => ('o', ACID),
                Load::Rocket => ('=', WHITE),
            };
            return Some(Ink::of(glyph).fg(palette.legible(tint)).bold(true));
        }
        if let Some(monster) = game
            .monsters
            .iter()
            .find(|monster| monster.x == x && monster.hp > 0.0 && game.seen(monster))
        {
            return Some(self.monster(monster, light));
        }
        if !blank && x != HOME {
            return None;
        }
        if let Some(gib) = game.gibs.iter().find(|gib| cell(gib.x) == x) {
            return Some(Ink::of(gib.glyph).fg(palette.legible(GORE)));
        }
        game.corpses
            .iter()
            .rev()
            .find(|corpse| corpse.x == x)
            .map(|corpse| {
                let tint = if corpse.rising.is_some() && self.blink(BLINK) {
                    NECRO
                } else {
                    corpse.tint
                };
                Ink::of('%').fg(palette.legible(tint).blend(palette.grey(0.4), 0.7))
            })
    }

    /// The tile at `x`: its letter in the light that falls on it, colored by what lies and
    /// burns there and by the energy passing over it, or the thing that stands in for the letter.
    fn tile(&self, x: usize, blank: bool, tail: bool) -> Ink {
        let game = self.game;
        let palette = self.palette;
        let ground = game.ground[x];
        let (light, heat) = self.light(x);
        let mut fg = palette
            .legible(FERAL)
            .blend(palette.grey(0.42 + 0.58 * light), 0.35 * heat);
        let mut bg = palette.bg;
        let mut bold = false;
        // a glyph for energy crossing a tile with no letter to color
        let mut bare = None;
        if ground.blood > 0.03 {
            fg = palette.legible(GORE).blend(fg, 0.35 * ground.blood);
            bg = BLOOD.blend(bg, 0.45 * ground.blood);
        }
        if ground.bile > 0 {
            bg = BILE.blend(bg, 0.3);
        }
        if ground.acid > 0 {
            fg = palette.legible(ACID).blend(fg, 0.5);
            bg = ACID.blend(bg, 0.3);
            bare = Some('~');
        }
        if ground.smoke > 0 {
            fg = palette.grey(0.42);
            bg = palette.grey(0.5).blend(bg, 0.4);
        }
        if ground.fire > 0 {
            bg = self.flame(x).blend(bg, 0.6);
            fg = palette.ink_on(bg);
            bare = Some('^');
        }
        for effect in &game.effects {
            let fade = 1.0 - effect.age / effect.life;
            match effect.fx {
                Fx::Tracer { from, to, tint } if x != from && between(from, to, x) => {
                    let behind = BULLET * effect.age - real(x.abs_diff(from));
                    if (0.0..STREAK).contains(&behind) {
                        fg = palette.legible(tint);
                        bold = true;
                        bare = Some('-');
                    }
                }
                Fx::Spray { from, to } if between(from, to, x) => {
                    fg = palette.legible(BRASS);
                    bold = true;
                    bare = Some(':');
                }
                Fx::Beam { from, to } if between(from, to, x) => {
                    bg = LASER.blend(bg, 0.6 * fade);
                    fg = palette.ink_on(bg);
                    bold = true;
                    bare = Some('=');
                }
                Fx::Zap { from, to } if between(from, to, x) => {
                    fg = palette.legible(if self.blink(FLICKER / 2.0) {
                        SPARK
                    } else {
                        WHITE
                    });
                    bold = true;
                    bare = Some('~');
                }
                Fx::Ring { at } => {
                    let front = 16.0 * effect.age;
                    if (real(x.abs_diff(at)) - front).abs() < 1.0 {
                        fg = palette.legible(SHRIEK).blend(fg, fade);
                        bare = Some(if x < at { '(' } else { ')' });
                    }
                }
                Fx::Blast { at, reach } => {
                    let far = real(x.abs_diff(at));
                    if far <= real(reach) * ease((effect.age / 0.15).min(1.0)) + 0.5 {
                        let fury = (1.0 - far / real(reach + 1)) * fade;
                        let fire = ramp(&[SOOT, GORE, FLAME, BLAZE, WHITE], fury);
                        bg = fire.blend(bg, (1.8 * fury).min(1.0));
                        fg = palette.ink_on(bg);
                        bold = true;
                        bare = Some(if fury > 0.4 { '*' } else { '.' });
                    }
                }
                _ => {}
            }
        }
        let mut ink = match self.thing(x, blank, light) {
            Some(thing) => thing,
            None if blank => match bare {
                Some(glyph) => Ink::of(glyph).fg(fg).bold(bold),
                // open ground, and rain on it in a storm
                None if tail => {
                    let wet = game.storm > 0
                        && hash(game.seed ^ salt(x) ^ salt(31 * cell(8.0 * game.clock))) < 0.3;
                    let glyph = if wet { '\'' } else { '.' };
                    let tint = if wet {
                        palette.legible(KEVLAR)
                    } else {
                        palette.fg
                    };
                    Ink::of(glyph).fg(tint.blend(palette.bg, 0.15 + 0.3 * light))
                }
                None => Ink::default(),
            },
            None => {
                let body = game.corpses.iter().rev().find(|corpse| corpse.x == x);
                let ink = Ink::default().fg(fg).bold(bold);
                match body {
                    Some(corpse) => {
                        ink.underline(palette.legible(corpse.tint).blend(palette.grey(0.4), 0.7))
                    }
                    None => ink,
                }
            }
        };
        if ink.bg.is_none() && bg != palette.bg {
            ink = ink.bg(bg);
        }
        ink
    }
}
