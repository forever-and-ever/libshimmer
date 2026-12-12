# Changelog

## 1.3.1

- fix a panic in Attention on captions made only of spaces or other separators
- compare attention patterns without building a matrix per head, and skip painting when both the mark and the letters are still
- keep preview cues in phase with the song at long uptimes

## 1.3.0

- add two recipes: Ants, leafcutters working a scent trail across the caption until rain or a bird breaks it up; and Half-Life, a heavy nucleus decaying down its series to lead, which now and then keeps a stray neutron or splits on one
- add rare moments, each earned by how the host works: a moth in Relay's contacts; divergence and grokking in Descent; mushrooms and a fairy ring in Mycelium; the Dragon Gate and a heron in Koi; a Type Ia detonation and Hawking evaporation in Supernova; a blown bulb in Moth; a wish in Dandelion; an ambulance in Gridlock; burnt steel in Forge; a snapped string in Yo-yo; a pan that spills in Popcorn; dizziness and hiccups in Critter; a comet in Orrery; the migrating generation in Caterpillar; a true crystal in Frost; and, in Backtrack, a formula with no answer
- add milestones: Relay's full period, Forge's dagger, Yo-yo's walk of the dog, Backtrack's flawless solve, and a koi that grows with every pellet; Supernova's pulsars now spin down
- keep Relay's lit letters legible on a light terminal
- redraw Belousov: smooth waves along the caption in the catalyst's own red and blue, set off by a spiral that no longer turns like clockwork
- `media/proofs.py` assembles proof sheets: pages on which the crate itself, compiled to wasm, reenacts chosen moments
- `media/hype.py` cuts short reels of one shimmer at work, under the transcript of an agent's turn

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
