//! Morse: an operator keys the caption, letter by letter, at the pace of the work. The letter on the
//! key glows with the lamp, the letters already sent keep a little of its warmth, and a paper tape
//! in the tail inks the line as a register would: a dash three times a dot, three units between
//! letters, seven between words. A wait is the prosign for one, AS, sent until the work resumes.

use std::cmp::Ordering;
use std::iter::repeat_n;

use super::FABLE;
use crate::Spell;
use crate::kit::{GOLD, SUN, cell, lag, real};
use crate::paint::{Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Morse",
    blurb: "an operator keys the caption",
    credit: FABLE,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Morse::new(seed)),
};

/// Units of tape the tail keeps.
const TAPE: usize = 12;
const CREAM: Rgb = Rgb(255.0, 226.0, 170.0);
/// The place of a prosign, which no caption letter has.
const PROSIGN: usize = usize::MAX;

/// One unit of keying: the letter it belongs to, and whether the key is down.
#[derive(Clone, Copy)]
struct Beat {
    letter: usize,
    down: bool,
}

/// The code of `letter`, empty for one that has none.
fn code(letter: &str) -> &'static str {
    let mut chars = letter.chars();
    let (Some(symbol), None) = (chars.next(), chars.next()) else {
        return "";
    };
    match symbol.to_ascii_uppercase() {
        'A' => ".-",
        'B' => "-...",
        'C' => "-.-.",
        'D' => "-..",
        'E' => ".",
        'F' => "..-.",
        'G' => "--.",
        'H' => "....",
        'I' => "..",
        'J' => ".---",
        'K' => "-.-",
        'L' => ".-..",
        'M' => "--",
        'N' => "-.",
        'O' => "---",
        'P' => ".--.",
        'Q' => "--.-",
        'R' => ".-.",
        'S' => "...",
        'T' => "-",
        'U' => "..-",
        'V' => "...-",
        'W' => ".--",
        'X' => "-..-",
        'Y' => "-.--",
        'Z' => "--..",
        '0' => "-----",
        '1' => ".----",
        '2' => "..---",
        '3' => "...--",
        '4' => "....-",
        '5' => ".....",
        '6' => "-....",
        '7' => "--...",
        '8' => "---..",
        '9' => "----.",
        '.' => ".-.-.-",
        ',' => "--..--",
        '?' => "..--..",
        '\'' => ".----.",
        '!' => "-.-.--",
        '/' => "-..-.",
        '(' => "-.--.",
        ')' => "-.--.-",
        '&' => ".-...",
        ':' => "---...",
        ';' => "-.-.-.",
        '=' => "-...-",
        '+' => ".-.-.",
        '-' => "-....-",
        '_' => "..--.-",
        '"' => ".-..-.",
        '$' => "...-..-",
        '@' => ".--.-.",
        _ => "",
    }
}

/// The units that key `message`, each place with its code; a place without one is a gap.
fn key(message: impl Iterator<Item = (usize, &'static str)>) -> Vec<Beat> {
    let mut beats = Vec::new();
    for (letter, code) in message {
        let up = Beat {
            letter,
            down: false,
        };
        if code.is_empty() {
            // with the three after a letter, the seven between words
            beats.extend([up; 4]);
            continue;
        }
        for (k, element) in code.chars().enumerate() {
            if k > 0 {
                beats.push(up);
            }
            let down = Beat { letter, down: true };
            beats.extend(repeat_n(down, if element == '-' { 3 } else { 1 }));
        }
        beats.extend([up; 3]);
    }
    beats
}

struct Morse {
    beats: Vec<Beat>,
    /// The caption and the spell the beats key.
    keyed: (i64, bool),
    /// Units into the beats.
    unit: f64,
    /// The latest units' key, the newest last.
    tape: [bool; TAPE],
    lamp: f64,
}

impl Morse {
    fn new(_seed: u64) -> Self {
        Self {
            beats: Vec::new(),
            keyed: (0, false),
            unit: 0.0,
            tape: [false; TAPE],
            lamp: 0.0,
        }
    }

    fn beat(&self, stage: &Stage) -> Option<Beat> {
        (stage.spell != Spell::Idle)
            .then(|| self.beats.get(cell(self.unit)).copied())
            .flatten()
    }
}

impl Shader for Morse {
    fn tick(&mut self, stage: &Stage) {
        let waiting = stage.spell == Spell::Wait;
        if self.keyed != (stage.captions, waiting) {
            self.keyed = (stage.captions, waiting);
            self.unit = 0.0;
            let pause = |place| [(place, ""); 2];
            self.beats = if waiting {
                key([(PROSIGN, ".-...")].into_iter().chain(pause(PROSIGN)))
            } else {
                let letters = stage.caption.iter().map(code).enumerate();
                key(letters.chain(pause(stage.caption.len())))
            };
        }
        let down = self.beat(stage).is_some_and(|beat| beat.down);
        self.lamp = lag(self.lamp, f64::from(down), 0.03);
        if stage.spell == Spell::Idle || self.beats.is_empty() {
            return;
        }
        let rate = if waiting {
            0.22
        } else {
            (0.5 * (stage.flow(/*window*/ 0.8) / 100.0).sqrt()).clamp(0.14, 0.5)
        };
        let before = cell(self.unit);
        self.unit = (self.unit + rate) % real(self.beats.len());
        if let Some(beat) = self.beats.get(cell(self.unit))
            && cell(self.unit) != before
        {
            self.tape.rotate_left(1);
            self.tape[TAPE - 1] = beat.down;
        }
    }

    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let at = self.beat(stage).map_or(PROSIGN, |beat| beat.letter);
        let sent = palette.legible(CREAM).blend(palette.grey(0.6), 0.5);
        let ink = palette.legible(SUN);
        canvas.letters = stage.letters(|i, _| match i.cmp(&at) {
            Ordering::Less => Ink::default().fg(sent),
            Ordering::Equal => Ink::default()
                .fg(ink.blend(sent, 0.45 + 0.55 * self.lamp))
                .bg(GOLD.blend(palette.bg, 0.28 * self.lamp))
                .bold(self.lamp > 0.5),
            Ordering::Greater => Ink::default().fg(palette.grey(0.42)),
        });
        canvas.mark = vec![self.bullet(stage, palette)];
        canvas.tail = std::iter::once(Ink::default())
            .chain(self.tape.iter().enumerate().map(|(k, &down)| {
                if down {
                    Ink::of('━').fg(ink.blend(palette.bg, 0.25 + 0.75 * real(k + 1) / real(TAPE)))
                } else {
                    Ink::default()
                }
            }))
            .collect();
    }

    fn bullet(&self, _stage: &Stage, palette: Palette) -> Ink {
        Ink::of(if self.lamp > 0.5 { '●' } else { '○' })
            .fg(palette.legible(GOLD).blend(palette.grey(0.5), self.lamp))
            .bold(self.lamp > 0.5)
    }
}
