//! Attention: the caption read as a causal language model reads it. A query walks the letters at
//! the pace of the work, and every letter behind it glows by the weight the query gives it; nothing
//! ahead is lit, for the future is masked. Each pass belongs to one head.
//!
//! The heads are freehand sketches of kinds that interpretability work keeps finding in trained
//! transformers, drawn in rules instead of weights. Some see only letters: the one before, and
//! others like the query. The rest see words: the head of each word, the stem a suffix belongs to,
//! an earlier copy of the query's word and the word that followed one, the modifiers of a noun, the
//! verb that governs it, the preposition over it, the rarest word so far, the bracket that is still
//! open, and anything that looks like a name. A head with nothing to attend to rests its weight on
//! the first word, as real heads rest theirs on the first token. Only the heads that find
//! something in a caption take a pass at it, and of two that find the same, only one.

use super::FABLE;
use crate::Spell;
use crate::kit::{
    AZURE, CORAL, CYAN, GOLD, ICE, LIME, MAGENTA, MINT, PINK, Rng, SUN, TANGERINE, VIOLET, cell,
    frac, lag, real,
};
use crate::paint::{Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Attention",
    blurb: "each letter attends to those before",
    credit: FABLE,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Attention::new(seed)),
};

/// Quanta that move the query one letter, and the letters' worth of pause between passes.
const STEP: f64 = 20.0;
const HOLD: f64 = 4.0;
/// The weight an idle head rests on the first word.
const REST: f64 = 0.3;

const DETERMINERS: &[&str] = &[
    "the", "a", "an", "this", "that", "these", "those", "my", "your", "its", "our", "their",
    "each", "every", "some", "any", "no", "all", "both",
];
const PREPOSITIONS: &[&str] = &[
    "of", "in", "on", "at", "for", "to", "from", "with", "by", "into", "onto", "over", "under",
    "through", "across", "against", "about", "after", "before", "between", "without", "within",
    "via", "per", "as", "until", "during", "toward", "towards", "upon", "than",
];
/// Words that carry grammar and nothing else.
const PARTICLES: &[&str] = &[
    "and", "or", "but", "nor", "is", "are", "was", "were", "be", "been", "being", "has", "have",
    "had", "will", "would", "can", "could", "should", "may", "might", "must", "do", "does", "did",
    "it", "they", "them", "he", "she", "we", "you", "i", "not", "if", "then", "so", "up", "out",
    "off",
];
/// Endings a tokenizer would split off a long word, the longest first.
const SUFFIXES: &[&str] = &[
    "tion", "sion", "ment", "ness", "able", "ible", "ence", "ance", "less", "ing", "ous", "ive",
    "ize", "ity", "ful", "ed", "er", "ly", "al",
];
/// Symbols that are words of their own: brackets, and the quotes that pair like them.
const BRACKETS: &str = "()[]{}\"`";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Determiner,
    Preposition,
    Particle,
    Verb,
    Bracket,
    /// A noun or what modifies one.
    Content,
}

struct Word {
    kind: Kind,
    /// The word as written, and its letters and digits in lower case.
    raw: String,
    core: String,
    /// Its first letter, the first letter of its suffix or else one past its last, and one past
    /// its last.
    first: usize,
    stem: usize,
    end: usize,
    /// The bracket open around it, or the one it closes.
    within: Option<usize>,
    /// Whether it looks like a name: a path, an identifier, a proper noun, or code.
    named: bool,
    rarity: f64,
}

struct Letter {
    /// The letter in lower case, whether it is blank, and its word: a blank's is the next.
    text: String,
    blank: bool,
    word: usize,
}

/// The caption as the heads see it.
#[derive(Default)]
struct Reading {
    letters: Vec<Letter>,
    words: Vec<Word>,
}

/// How seldom a word's letters are met, a stand-in for how seldom the word is.
fn rarity(core: &str) -> f64 {
    core.chars()
        .map(|letter| match letter {
            'j' | 'q' | 'x' | 'z' => 5.0,
            'k' | 'v' | 'w' => 3.0,
            'b' | 'c' | 'f' | 'g' | 'h' | 'm' | 'p' | 'y' => 2.0,
            _ => 1.0,
        })
        .sum()
}

impl Reading {
    fn of(stage: &Stage) -> Self {
        let mut reading = Self::default();
        let Self { letters, words } = &mut reading;
        // whether the last letter can take another onto its word
        let mut open = false;
        for (i, letter) in stage.caption.iter().enumerate() {
            let blank = letter.trim().is_empty();
            let bracket = BRACKETS.contains(letter);
            if !blank && (bracket || !open) {
                words.push(Word {
                    kind: Kind::Content,
                    raw: String::new(),
                    core: String::new(),
                    first: i,
                    stem: i,
                    end: i,
                    within: None,
                    named: false,
                    rarity: 0.0,
                });
            }
            if let Some(word) = words.last_mut().filter(|_| !blank) {
                word.raw.push_str(letter);
                word.end = i + 1;
            }
            open = !blank && !bracket;
            letters.push(Letter {
                text: letter.to_lowercase(),
                blank,
                word: words.len() - usize::from(!blank),
            });
        }
        let last = words.len().saturating_sub(1);
        for letter in letters.iter_mut() {
            letter.word = letter.word.min(last);
        }
        let mut brackets: Vec<usize> = Vec::new();
        for w in 0..words.len() {
            let outer = brackets.last().copied();
            let opener = outer.map(|outer| words[outer].raw.clone());
            let word = &mut words[w];
            let lower = word.raw.to_lowercase();
            let core = lower.trim_matches(|symbol: char| !symbol.is_alphanumeric());
            core.clone_into(&mut word.core);
            word.within = outer;
            word.kind = if BRACKETS.contains(word.raw.as_str()) {
                let closes = matches!(
                    (opener.as_deref(), word.raw.as_str()),
                    (Some("("), ")")
                        | (Some("["), "]")
                        | (Some("{"), "}")
                        | (Some("\""), "\"")
                        | (Some("`"), "`")
                );
                if closes {
                    brackets.pop();
                } else if "([{\"`".contains(word.raw.as_str()) {
                    brackets.push(w);
                }
                Kind::Bracket
            } else if DETERMINERS.contains(&core) {
                Kind::Determiner
            } else if PREPOSITIONS.contains(&core) {
                Kind::Preposition
            } else if PARTICLES.contains(&core) {
                Kind::Particle
            } else if w == 0 || core.len() >= 5 && (core.ends_with("ing") || core.ends_with("ed")) {
                // a status line leads with its verb
                Kind::Verb
            } else {
                Kind::Content
            };
            word.stem = word.end;
            if core.len() >= 6 && core.chars().all(|symbol| symbol.is_ascii_alphabetic()) {
                let suffix = SUFFIXES.iter().find(|suffix| {
                    core.ends_with(**suffix) && core.len() - suffix.len() >= 5 - suffix.len().min(2)
                });
                // what trails the core trails the suffix too
                let trail = lower.trim_start_matches(|symbol: char| !symbol.is_alphanumeric());
                let trail = trail.chars().count() - core.len();
                if let Some(suffix) = suffix {
                    word.stem = word
                        .end
                        .saturating_sub(suffix.len() + trail)
                        .max(word.first);
                }
            }
            let inner = word
                .raw
                .trim_matches(|symbol: char| !symbol.is_alphanumeric());
            word.named = word.kind != Kind::Bracket
                && (opener.as_deref() == Some("`")
                    || inner.contains(['/', '.', '_', ':'])
                    || inner.chars().skip(1).any(char::is_uppercase)
                    || w > 0 && inner.chars().next().is_some_and(char::is_uppercase)
                    || inner.chars().any(|symbol| symbol.is_ascii_digit())
                        && inner.chars().any(char::is_alphabetic));
            // a status line's verbs are its commonplaces
            if word.kind == Kind::Content {
                word.rarity = rarity(core);
            }
        }
        reading
    }
}

#[derive(Clone, Copy)]
enum Head {
    Previous,
    Kin,
    Lead,
    Assembly,
    Duplicate,
    Induction,
    Modifier,
    Governor,
    Preposition,
    Rare,
    Bracket,
    Name,
}

impl Head {
    const ALL: [Self; 12] = [
        Self::Previous,
        Self::Kin,
        Self::Lead,
        Self::Assembly,
        Self::Duplicate,
        Self::Induction,
        Self::Modifier,
        Self::Governor,
        Self::Preposition,
        Self::Rare,
        Self::Bracket,
        Self::Name,
    ];

    fn hue(self) -> Rgb {
        match self {
            Self::Previous => CYAN,
            Self::Kin => MAGENTA,
            Self::Lead => GOLD,
            Self::Assembly => LIME,
            Self::Duplicate => PINK,
            Self::Induction => TANGERINE,
            Self::Modifier => MINT,
            Self::Governor => AZURE,
            Self::Preposition => VIOLET,
            Self::Rare => SUN,
            Self::Bracket => ICE,
            Self::Name => CORAL,
        }
    }

    /// The weight the query at letter `q` gives letter `j` behind it, from 0 to 1.
    fn weigh(self, reading: &Reading, q: usize, j: usize) -> f64 {
        let Reading { letters, words } = reading;
        let (a, b) = (letters[q].word, letters[j].word);
        let (from, to) = (&words[a], &words[b]);
        let vowel = |letter: &Letter| "aeiou".contains(letter.text.as_str());
        // a noun phrase is a run of nouns, what modifies them, and their determiner
        let phrase = |word: &Word| matches!(word.kind, Kind::Content | Kind::Determiner);
        let verb = |word: &Word| word.kind == Kind::Verb;
        match self {
            // the letter before, and a little of the one before that
            Self::Previous => match q - j {
                1 => 1.0,
                2 => 0.3,
                _ => 0.0,
            },
            // the same letter, or faintly another vowel
            Self::Kin if letters[j].blank => 0.0,
            Self::Kin if letters[j].text == letters[q].text => 1.0,
            Self::Kin => 0.25 * f64::from(vowel(&letters[q]) && vowel(&letters[j])),
            // the head of every word, the query's own above the rest
            Self::Lead if j != to.first || to.kind == Kind::Bracket => 0.0,
            Self::Lead => {
                if a == b {
                    1.0
                } else {
                    0.6
                }
            }
            // from a suffix, the stem it was cut from
            Self::Assembly => f64::from(a == b && q >= from.stem && j < from.stem),
            // an earlier copy of the query's word
            Self::Duplicate => f64::from(b < a && !to.core.is_empty() && to.core == from.core),
            // the word that followed an earlier copy
            Self::Induction => f64::from(
                (1..a).contains(&b) && !from.core.is_empty() && words[b - 1].core == from.core,
            ),
            // from a noun, what stands before it in its phrase
            Self::Modifier if from.kind != Kind::Content || b >= a => 0.0,
            Self::Modifier if !words[b..a].iter().all(phrase) => 0.0,
            Self::Modifier => {
                if b + 1 == a && to.kind == Kind::Content {
                    1.0
                } else {
                    0.6
                }
            }
            // from a noun, the verb that governs it, and from a verb, faintly, the verb before
            Self::Governor if words[..a].iter().rposition(verb) != Some(b) => 0.0,
            Self::Governor => match from.kind {
                Kind::Content => 1.0,
                Kind::Verb => 0.6,
                _ => 0.0,
            },
            // from a preposition, what it attaches to; from its phrase, the preposition
            Self::Preposition if from.kind == Kind::Preposition => {
                let site = |word: &Word| matches!(word.kind, Kind::Verb | Kind::Content);
                f64::from(words[..a].iter().rposition(site) == Some(b))
            }
            Self::Preposition => {
                let run = words[..=a]
                    .iter()
                    .rev()
                    .take_while(|word| phrase(word))
                    .count();
                f64::from(run > 0 && a + 1 == b + 1 + run && to.kind == Kind::Preposition)
            }
            // the rarest word so far
            Self::Rare if b >= a => 0.0,
            Self::Rare => {
                let rarest = words[..a]
                    .iter()
                    .map(|word| word.rarity)
                    .fold(0.0, f64::max);
                if rarest > 0.0 {
                    (to.rarity / rarest).powi(4)
                } else {
                    0.0
                }
            }
            // the bracket still open, and from the one that closes it, in full
            Self::Bracket if from.within != Some(b) => 0.0,
            Self::Bracket => {
                if from.kind == Kind::Bracket {
                    1.0
                } else {
                    0.6
                }
            }
            // anything behind that looks like a name
            Self::Name => f64::from(b < a && to.named),
        }
    }

    /// Every weight the head gives in `reading`, query by query.
    fn pattern(self, reading: &Reading) -> Vec<f64> {
        (0..reading.letters.len())
            .flat_map(|q| (0..q).map(move |j| self.weigh(reading, q, j)))
            .collect()
    }
}

struct Attention {
    rng: Rng,
    /// The caption read, and the heads that find something in it, in the order they take passes.
    read: i64,
    reading: Reading,
    heads: Vec<Head>,
    pass: usize,
    /// The query's place among the letters, running past the last for the pause between passes.
    at: f64,
    /// Each letter's weight under the query, eased.
    glow: Vec<f64>,
}

impl Attention {
    fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            read: 0,
            reading: Reading::default(),
            heads: Vec::new(),
            pass: 0,
            at: 0.0,
            glow: Vec::new(),
        }
    }

    fn head(&self) -> Head {
        match self.heads.len() {
            0 => Head::Previous,
            n => self.heads[self.pass % n],
        }
    }
}

impl Shader for Attention {
    fn tick(&mut self, stage: &Stage) {
        let n = stage.caption.len();
        self.glow.resize(n, 0.0);
        if stage.captions != self.read {
            self.read = stage.captions;
            self.reading = Reading::of(stage);
            // a head takes passes if it finds something, and something no head before it found
            let mut live: Vec<(Head, Vec<f64>)> = Vec::new();
            for head in Head::ALL {
                let pattern = head.pattern(&self.reading);
                let found = pattern.iter().any(|&weight| weight > 0.0);
                if found && live.iter().all(|(_, seen)| *seen != pattern) {
                    live.push((head, pattern));
                }
            }
            let order = self.rng.sample(live.len(), live.len());
            self.heads = order.into_iter().map(|k| live[k].0).collect();
        }
        if self.reading.words.is_empty() {
            return;
        }
        if stage.spell != Spell::Idle {
            self.at += 0.5 * TICK_SECS + f64::from(stage.fresh()) / STEP;
        }
        if self.at >= real(n) + HOLD {
            self.at = 0.0;
            self.pass += 1;
        }
        let query = cell(self.at).min(n - 1);
        let head = self.head();
        let weights: Vec<f64> = (0..query)
            .map(|j| head.weigh(&self.reading, query, j))
            .collect();
        let idle = weights.iter().all(|&weight| weight <= 0.0);
        let letters = &self.reading.letters;
        for (j, glow) in self.glow.iter_mut().enumerate() {
            let resting = idle && letters[j].word == 0 && letters[query].word != 0;
            let weight = if resting {
                REST
            } else {
                weights.get(j).copied().unwrap_or(0.0)
            };
            *glow = lag(*glow, weight, if weight > *glow { 0.05 } else { 0.2 });
        }
    }

    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let n = stage.caption.len();
        let query = cell(self.at).min(n.saturating_sub(1));
        let reading = self.at < real(n) && stage.spell != Spell::Idle;
        let hue = palette.legible(self.head().hue());
        canvas.letters = stage.letters(|j, _| {
            let glow = self.glow.get(j).copied().unwrap_or(0.0);
            let read = palette.grey(if j <= query { 0.62 } else { 0.4 });
            if j == query && reading {
                Ink::default().bold(true).underline(hue)
            } else {
                Ink::default()
                    .fg(hue.blend(read, glow.powf(0.7)))
                    .bold(glow > 0.6)
            }
        });
        canvas.mark = vec![self.bullet(stage, palette)];
    }

    fn bullet(&self, stage: &Stage, palette: Palette) -> Ink {
        let pulse = if stage.spell == Spell::Idle {
            0.0
        } else {
            1.0 - 0.6 * frac(self.at)
        };
        Ink::of('◉')
            .fg(palette
                .legible(self.head().hue())
                .blend(palette.grey(0.5), pulse))
            .bold(pulse > 0.8)
    }
}
