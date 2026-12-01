libshimmer: animated status lines for terminal UIs, drawn in ratatui by `libshimmer-ratatui`; `SPEC.md` owns the design

## gate
- `./check.py check` after edits; `./check.py verify` runs same gate without writes
- Release only with current README reel: `media/roster.py check`; stale → `media/roster.py`, commit `media/`
- Release only after `cargo semver-checks` passes against last published version
- Release only after `cargo +<rust-version> check --workspace --locked` passes; hosted CI proves only the fleet compiler
- Release order: `CHANGELOG.md` entry, `cargo publish -p libshimmer`, then push signed `vX.Y.Z`; Foundry publisher refuses a tag crates.io lacks

## invariants
- No outbound calls: no clock, env, thread, global state or callback; paint is a pure function of recipe, seed, commands, palette, motion
- `Shader`, `Stage`, `kit` stay crate-private; ticks never see colors
- `libshimmer` takes no public dependency; ratatui types live only in `libshimmer-ratatui`
