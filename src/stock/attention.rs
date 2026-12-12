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

use std::collections::{BTreeMap, BTreeSet};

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

/// Relations decided by the words before the query. Capture each prefix
/// once rather than scanning it again for every pair of letters.
#[derive(Clone, Copy, Default)]
struct Prefix {
    verb: Option<usize>,
    site: Option<usize>,
    phrase: usize,
    rarest: f64,
}

impl Prefix {
    fn include(&mut self, index: usize, word: &Word) {
        if !matches!(word.kind, Kind::Content | Kind::Determiner) {
            self.phrase = index + 1;
        }
        if word.kind == Kind::Verb {
            self.verb = Some(index);
        }
        if matches!(word.kind, Kind::Verb | Kind::Content) {
            self.site = Some(index);
        }
        self.rarest = self.rarest.max(word.rarity);
    }
}

struct Word {
    before: Prefix,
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

impl Letter {
    fn family(&self) -> &str {
        if "aeiou".contains(self.text.as_str()) {
            "a"
        } else {
            &self.text
        }
    }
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
                    before: Prefix::default(),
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
        // A run of blanks has graphemes but no word for any of them.
        let Some(last) = words.len().checked_sub(1) else {
            return Self::default();
        };
        for letter in letters.iter_mut() {
            letter.word = letter.word.min(last);
        }
        let mut brackets: Vec<usize> = Vec::new();
        let mut prefix = Prefix::default();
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
            word.before = prefix;
            prefix.include(w, word);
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

    fn links(self, reading: &Reading, q: usize) -> impl Iterator<Item = (usize, f64)> + Clone {
        let a = reading.letters[q].word;
        let from = &reading.words[a];
        let before = from.before;
        // Blanks belong to the following word. A word's interval starts
        // immediately after the preceding word's last nonblank.
        let start = |word: usize| word.checked_sub(1).map_or(0, |i| reading.words[i].end);
        let word = |target: Option<usize>| target.map_or(0..0, |i| start(i)..reading.words[i].end);
        let range = match self {
            Self::Previous => q.saturating_sub(2)..q,
            Self::Kin | Self::Lead => 0..q,
            Self::Assembly if q >= from.stem => start(a)..from.stem,
            head if head.cumulative() => 0..start(a),
            Self::Modifier if from.kind == Kind::Content => start(before.phrase)..start(a),
            Self::Governor if matches!(from.kind, Kind::Content | Kind::Verb) => word(before.verb),
            Self::Preposition if from.kind == Kind::Preposition => word(before.site),
            Self::Preposition if matches!(from.kind, Kind::Content | Kind::Determiner) => word(
                before
                    .phrase
                    .checked_sub(1)
                    .filter(|&i| reading.words[i].kind == Kind::Preposition),
            ),
            Self::Bracket => word(from.within),
            _ => 0..0,
        };
        range.filter_map(move |j| {
            let weight = self.weigh(reading, q, j);
            (weight > 0.0).then_some((j, weight))
        })
    }

    /// The range in `links` has already masked irrelevant letters.
    fn weigh(self, reading: &Reading, q: usize, j: usize) -> f64 {
        let Reading { letters, words } = reading;
        let (a, b) = (letters[q].word, letters[j].word);
        let (from, to) = (&words[a], &words[b]);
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
            Self::Kin => 0.25 * f64::from(letters[q].family() == letters[j].family()),
            // the head of every word, the query's own above the rest
            Self::Lead if j != to.first || to.kind == Kind::Bracket => 0.0,
            Self::Lead => {
                if a == b {
                    1.0
                } else {
                    0.6
                }
            }
            Self::Assembly | Self::Preposition => 1.0,
            Self::Duplicate => f64::from(!from.core.is_empty() && to.core == from.core),
            Self::Induction => {
                f64::from(b > 0 && !from.core.is_empty() && words[b - 1].core == from.core)
            }
            Self::Modifier => {
                if b + 1 == a && to.kind == Kind::Content {
                    1.0
                } else {
                    0.6
                }
            }
            Self::Governor => {
                if from.kind == Kind::Content {
                    1.0
                } else {
                    0.6
                }
            }
            Self::Rare if from.before.rarest == 0.0 => 0.0,
            Self::Rare => (to.rarity / from.before.rarest).powi(4),
            // the bracket still open, and from the one that closes it, in full
            Self::Bracket => {
                if from.kind == Kind::Bracket {
                    1.0
                } else {
                    0.6
                }
            }
            // anything behind that looks like a name
            Self::Name => f64::from(to.named),
        }
    }

    /// Skip entire zero regions before comparing two traces. In particular,
    /// neither an unseen word nor an unseen letter has a predecessor to find.
    fn start(self, reading: &Reading) -> Option<usize> {
        let Reading { letters, words } = reading;
        match self {
            Self::Kin => {
                let mut seen = BTreeSet::new();
                letters
                    .iter()
                    .position(|letter| !letter.blank && !seen.insert(letter.family()))
            }
            Self::Duplicate | Self::Induction => {
                let gap = usize::from(matches!(self, Self::Induction));
                let mut first = BTreeMap::new();
                for (i, word) in words.iter().enumerate() {
                    if !word.core.is_empty() && *first.entry(&word.core).or_insert(i) + gap < i {
                        return Some(words[i - 1].end);
                    }
                }
                None
            }
            Self::Lead => words
                .iter()
                .find(|word| word.kind != Kind::Bracket)
                .map(|word| word.first + 1),
            Self::Name => words.iter().find(|word| word.named).map(|word| word.end),
            Self::Rare => words
                .iter()
                .find(|word| word.rarity > 0.0)
                .map(|word| word.end),
            _ => Some(1),
        }
    }

    /// The nonzero entries of this head's causal matrix, in query order.
    /// Compare them only up to the first mismatch. In particular, never
    /// materialize a triangular array of weights for each head.
    fn pattern(self, reading: &Reading) -> impl Iterator<Item = (usize, usize, f64)> + Clone {
        let start = self.start(reading).unwrap_or(reading.letters.len());
        (start..reading.letters.len()).flat_map(move |q| {
            self.links(reading, q)
                .map(move |(j, weight)| (q, j, weight))
        })
    }

    /// These heads score earlier words, not individual letters. For a
    /// repeated query core and unchanged rarity scale, earlier columns
    /// keep their weights; only the word just passed can distinguish them.
    fn cumulative(self) -> bool {
        matches!(
            self,
            Self::Duplicate | Self::Induction | Self::Name | Self::Rare
        )
    }

    #[expect(
        clippy::float_cmp,
        reason = "Head identity requires exactly equal weights, not visual similarity."
    )]
    fn same_prefixes(self, other: Self, reading: &Reading) -> bool {
        let words = &reading.words;
        (1..words.len()).all(|a| {
            let (old, new) = (&words[a - 1], &words[a]);
            let unchanged = |head| match head {
                Self::Name => true,
                Self::Rare => old.before.rarest == new.before.rarest,
                _ => old.core == new.core,
            };
            let start = if unchanged(self) && unchanged(other) {
                a - 1
            } else {
                0
            };
            (start..a).all(|b| {
                let weight = |head: Self| head.weigh(reading, new.first, words[b].first);
                weight(self) == weight(other)
            })
        })
    }

    fn distinct(reading: &Reading) -> Vec<Self> {
        let mut traces = Vec::with_capacity(Self::ALL.len());
        for head in Self::ALL {
            let mut trace = head.pattern(reading);
            let Some(first) = trace.next() else { continue };
            let duplicate = traces
                .iter()
                .cloned()
                .any(|(prior, start, rest): (Self, _, _)| {
                    if start != first {
                        return false;
                    }
                    if head.cumulative() && prior.cumulative() {
                        head.same_prefixes(prior, reading)
                    } else {
                        trace.clone().eq(rest)
                    }
                });
            if !duplicate {
                traces.push((head, first, trace));
            }
        }
        traces.into_iter().map(|(head, _, _)| head).collect()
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
            let live = Head::distinct(&self.reading);
            let order = self.rng.sample(live.len(), live.len());
            self.heads = order.into_iter().map(|k| live[k]).collect();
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
        let mut weights = head.links(&self.reading, query).peekable();
        let idle = weights.peek().is_none();
        let letters = &self.reading.letters;
        for (j, glow) in self.glow.iter_mut().enumerate() {
            let resting = idle && letters[j].word == 0 && letters[query].word != 0;
            let weight = if resting {
                REST
            } else {
                weights
                    .next_if(|&(at, _)| at == j)
                    .map_or(0.0, |(_, weight)| weight)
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
