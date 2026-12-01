# Changelog

## 1.2.1

- draw Kintsugi's bowl with plain parentheses; `⟮` and `⟯` had no fallback font on most Linux desktops
- define the base glyph set by Unicode block and hold every recipe to it under test
- README: plain-data example, picker, sound, reduced motion and fonts
- prove every commit on Linux, macOS and Windows in hosted CI

## 1.2.0

- add fifteen recipes: Kintsugi, Orrery, Belousov and Loom; Attention, Logit, Backtrack, Caustic, Gridlock, Descent, Mycelium and Popcorn; Neuron, Koi and Cataclysm
- rewrite Phyllotaxis, Tectonic, Sandpile, Supernova and Quipu, and touch up Relay, Neon and Fireflies

## 1.1.0

- let shimmers hear: `Shimmer::hear`, `Recipe::listens`, `SAMPLE_RATE` and `script::sound`
- add Hi-fi, the first listening recipe

## 1.0.1

- keep Fortress's miner off the rock he digs

## 1.0.0

- settle the API under SemVer; SPEC §7 states what a release may change
- drop `Shimmer`'s type parameter: every recipe paints wide graphemes, and `Gauge`, `Wide`, `Narrow`, `NarrowStr`, `Recipe::wide` and `Unfit::narrow` go
- move the ratatui integration into libshimmer-ratatui 0.1; libshimmer takes no public dependency
- make `Spell`, `Ink` and `Cue` non-exhaustive and `Rgb`'s channels private
- promise `Send` and `Sync`, and set `rust-version` to 1.88
- add Fortress

Releases before 1.0.0 are in the Git history.
