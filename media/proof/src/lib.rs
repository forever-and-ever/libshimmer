//! A reenactment drives one shimmer of this checkout through a script of commands, tick by tick:
//! natively for the probe, and as wasm for the sheet that `../proofs.py` assembles.
//!
//! A script is words between blanks. `c=Dig_deeper` shows a caption, an underscore for each blank;
//! `b4:600` works at intensity 4 for 600 seconds of the host's, and `b:2` at brisk; `w:30` waits;
//! `i:120` rests. `12*(b:2 w:2)` says its bracket twelve times over.

use libshimmer::{
    Glyphs, Ink, Intensity, Motion, Palette, Recipe, Rgb, Row, Shimmer, Spell, TICK, stock,
};

/// What a script commands at one tick.
enum Command {
    Show(String),
    Cast(Spell, f64),
}

/// One shimmer and the script that drives it.
pub struct Reenactment {
    recipe: &'static Recipe,
    seed: u64,
    /// Each command beside the tick it falls on, in order.
    cues: Vec<(u32, Command)>,
    /// Ticks the script lasts.
    pub span: u32,
    shimmer: Shimmer,
    /// Ticks run, and cues given, so far.
    pub tick: u32,
    given: usize,
    pub spell: Spell,
    pub level: f64,
}

fn summon(recipe: &'static Recipe, seed: u64) -> Shimmer {
    Shimmer::new(recipe, seed, Glyphs::BASE.union(Glyphs::OCTANTS))
        .expect("every repertoire is granted")
}

impl Reenactment {
    /// Stages `script` for a shimmer of the recipe named `recipe`.
    ///
    /// # Errors
    ///
    /// The word of the script, or the recipe's name, that means nothing.
    pub fn stage(recipe: &str, seed: u64, script: &str) -> Result<Self, String> {
        let recipe = stock::named(recipe).ok_or_else(|| format!("no recipe is named {recipe}"))?;
        let (mut cues, mut span) = (Vec::new(), 0_u32);
        for word in unrolled(script)?.split_whitespace() {
            let bad = || format!("the script's word {word} means nothing");
            if let Some(caption) = word.strip_prefix("c=") {
                cues.push((span, Command::Show(caption.replace('_', " "))));
                continue;
            }
            let (head, seconds) = word.split_once(':').ok_or_else(bad)?;
            let seconds: f64 = seconds.parse().map_err(|_| bad())?;
            let level = |default: f64| {
                if head.len() > 1 {
                    head[1..].parse().map_err(|_| bad())
                } else {
                    Ok(default)
                }
            };
            let cast = match head.as_bytes().first() {
                Some(b'b') => Command::Cast(Spell::Busy, level(1.0)?),
                Some(b'w') => Command::Cast(Spell::Wait, level(0.0)?),
                Some(b'i') => Command::Cast(Spell::Idle, 0.0),
                _ => return Err(bad()),
            };
            cues.push((span, cast));
            span += (seconds / TICK.as_secs_f64()).round() as u32;
        }
        Ok(Self {
            recipe,
            seed,
            cues,
            span,
            shimmer: summon(recipe, seed),
            tick: 0,
            given: 0,
            spell: Spell::Idle,
            level: 0.0,
        })
    }

    /// Runs one tick of the host's, after the commands that fall on it.
    pub fn step(&mut self) {
        while let Some((_, command)) = self.cues.get(self.given).filter(|(at, _)| *at <= self.tick)
        {
            match command {
                Command::Show(caption) => self.shimmer.show(caption),
                &Command::Cast(spell, level) => {
                    (self.spell, self.level) = (spell, level);
                    self.shimmer.set_spell(spell);
                    self.shimmer.set_intensity(Intensity::new(level));
                }
            }
            self.given += 1;
        }
        self.shimmer.advance(TICK);
        self.tick += 1;
    }

    /// Runs to `tick`, from the script's start when that is already past.
    pub fn seek(&mut self, tick: u32) {
        if tick < self.tick {
            (self.shimmer, self.tick, self.given) = (summon(self.recipe, self.seed), 0, 0);
        }
        while self.tick < tick {
            self.step();
        }
    }

    #[must_use]
    pub fn row(&self, palette: Palette) -> Row {
        self.shimmer.status(
            palette,
            Motion {
                mark: true,
                letters: true,
            },
        )
    }

    /// What it paints on a terminal of `palette`, on the wire: the spell, the intensity as a
    /// little-endian f64, and the row.
    #[must_use]
    pub fn painted(&self, palette: Palette) -> Vec<u8> {
        let mut painted = vec![self.spell as u8];
        painted.extend(self.level.to_le_bytes());
        painted.extend(wire(&self.row(palette)));
        painted
    }
}

/// A terminal of these default colors, each 0xRRGGBB.
#[must_use]
pub fn ground(fg: u32, bg: u32) -> Palette {
    let rgb = |color: u32| {
        let [_, r, g, b] = color.to_be_bytes();
        Rgb::new(r, g, b)
    };
    Palette {
        fg: rgb(fg),
        bg: rgb(bg),
    }
}

/// `script` with every `N*(…)` written out N times.
fn unrolled(script: &str) -> Result<String, String> {
    let Some((before, after)) = script.split_once("*(") else {
        return Ok(script.to_owned());
    };
    let (inner, rest) = after
        .split_once(')')
        .ok_or("the script opens a bracket it never closes")?;
    let (before, times) = before
        .rsplit_once(char::is_whitespace)
        .map_or(("", before), |(before, times)| (before, times));
    let times: usize = times
        .parse()
        .map_err(|_| format!("the script repeats a bracket {times} times"))?;
    Ok(format!(
        "{before} {} {}",
        vec![inner; times].join(" "),
        unrolled(rest)?
    ))
}

/// The pixels of the octant-repertoire glyph that `symbol` is, or of the block element it shares
/// with one.
#[must_use]
pub fn octant(symbol: &str) -> Option<u8> {
    let mut chars = symbol.chars();
    let glyph = chars
        .next()
        .filter(|glyph| !glyph.is_ascii() && chars.next().is_none())?;
    (0..=u8::MAX).find(|&pixels| Glyphs::octant(pixels) == glyph)
}

/// A row on the wire: the backdrop's length and colors, then the cells' count and each cell.
fn wire(row: &Row) -> Vec<u8> {
    let mut wire = vec![row.backdrop().len() as u8];
    wire.extend(row.backdrop().iter().flat_map(|color| color.bytes()));
    let at = wire.len();
    wire.push(0);
    for (symbol, ink) in row.cells() {
        wire[at] += 1;
        match octant(symbol) {
            Some(pixels) => wire.extend([1, pixels]),
            None => {
                wire.extend([0, symbol.len() as u8]);
                wire.extend(symbol.bytes());
            }
        }
        let Ink {
            fg,
            bg,
            bold,
            underline,
            ..
        } = ink;
        wire.push(
            u8::from(bold)
                | u8::from(fg.is_some()) << 1
                | u8::from(bg.is_some()) << 2
                | u8::from(underline.is_some()) << 3,
        );
        for color in [fg, bg, underline] {
            wire.extend(color.unwrap_or(Rgb::new(0, 0, 0)).bytes());
        }
    }
    wire
}

/// The sheet's side of the wasm boundary: reenactments in numbered slots, text in through the
/// inbox, bytes out over the wire.
#[cfg(target_arch = "wasm32")]
mod side {
    use std::cell::RefCell;

    use super::Reenactment;

    const INBOX: usize = 8192;

    struct Side {
        inbox: Box<[u8; INBOX]>,
        wire: Vec<u8>,
        cast: Vec<Option<Reenactment>>,
    }

    thread_local! {
        static SIDE: RefCell<Side> = RefCell::new(Side { inbox: Box::new([0; INBOX]), wire: Vec::new(), cast: Vec::new() });
    }

    fn with<T>(act: impl FnOnce(&mut Side) -> T) -> T {
        SIDE.with_borrow_mut(act)
    }

    fn on<T>(slot: u32, act: impl FnOnce(&mut Reenactment) -> T) -> T {
        with(|side| act(side.cast[slot as usize].as_mut().expect("a staged slot")))
    }

    #[unsafe(no_mangle)]
    extern "C" fn inbox() -> *mut u8 {
        with(|side| side.inbox.as_mut_ptr())
    }

    #[unsafe(no_mangle)]
    extern "C" fn wire() -> *const u8 {
        with(|side| side.wire.as_ptr())
    }

    /// Stages in `slot` the recipe named by the inbox's first `recipe` bytes under the script in
    /// its next `script` bytes. The script's ticks; or, negated, the length of the complaint on
    /// the wire.
    #[unsafe(no_mangle)]
    extern "C" fn stage(slot: u32, recipe: u32, seed: u32, script: u32) -> i32 {
        with(|side| {
            let (slot, recipe, script) = (slot as usize, recipe as usize, script as usize);
            let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
            let staged = Reenactment::stage(
                &text(&side.inbox[..recipe]),
                u64::from(seed),
                &text(&side.inbox[recipe..recipe + script]),
            );
            if side.cast.len() <= slot {
                side.cast.resize_with(slot + 1, || None);
            }
            match staged {
                Ok(reenactment) => {
                    let span = reenactment.span as i32;
                    side.cast[slot] = Some(reenactment);
                    span
                }
                Err(complaint) => {
                    side.wire = complaint.into_bytes();
                    -(side.wire.len() as i32)
                }
            }
        })
    }

    #[unsafe(no_mangle)]
    extern "C" fn seek(slot: u32, tick: u32) {
        on(slot, |reenactment| reenactment.seek(tick));
    }

    #[unsafe(no_mangle)]
    extern "C" fn step(slot: u32) {
        on(slot, Reenactment::step);
    }

    /// Ticks `slot` has run.
    #[unsafe(no_mangle)]
    extern "C" fn tick(slot: u32) -> u32 {
        on(slot, |reenactment| reenactment.tick)
    }

    /// Paints `slot` on a terminal of these default colors, each 0xRRGGBB, onto the wire; the
    /// wire's length.
    #[unsafe(no_mangle)]
    extern "C" fn paint(slot: u32, fg: u32, bg: u32) -> u32 {
        let painted = on(slot, |reenactment| {
            reenactment.painted(super::ground(fg, bg))
        });
        with(|side| {
            side.wire = painted;
            side.wire.len() as u32
        })
    }
}
