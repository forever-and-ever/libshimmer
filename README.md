# libshimmer

Animated status lines. Let it shimmer!

![The stock recipes, each painting its own name through a bout and the rest after it](media/roster.webp)

Workload-dependent animations, with workload defined by the caller, can spruce up any status line, loading bar or similar.

- 40 recipes; the reel shows each one playing its own name
- no clock, no threads, no I/O: time goes in, cells come out

## Use

```sh
cargo add libshimmer libshimmer-ratatui
```

```rust
use libshimmer::{Glyphs, Intensity, Motion, Palette, Rgb, Shimmer, Spell, stock};
use libshimmer_ratatui::RowExt as _;

let recipe = stock::named("Lava Lamp").expect("a stock recipe");
let mut shimmer = Shimmer::new(recipe, 7, Glyphs::BASE)?;
shimmer.set_spell(Spell::Busy);
shimmer.show("Compiling");

// Each frame:
shimmer.set_intensity(Intensity::new(tokens_per_second / 100.0));
shimmer.advance(since_last_frame);
let palette = Palette { fg: Rgb::new(208, 208, 208), bg: Rgb::new(21, 21, 21) };
let row = shimmer.status(palette, Motion { mark: true, letters: true });
let spans = row.spans();
row.shade(area, buf);

// When the work ends:
shimmer.set_spell(Spell::Idle);
```

No ratatui? A row is plain data:

```rust
for (symbol, ink) in row.cells() {
    // ink.fg, ink.bg and ink.underline are Option<Rgb>; ink.bold is a bool
}
```

## Good to know

- **Picker:** list `stock::ROSTER`, and preview with `script::cue`, a 20-second demo of work and rest.
- **Sound:** feed samples to `shimmer.hear` and Hi-fi dances to them.
- **Reduced motion:** `Motion { mark: false, letters: false }` paints the caption as is.
- **Fonts:** recipes draw symbols like `✦ ❅ ◈ ⣿`; where your terminal's font lacks one, the system's fallback font draws it. Three recipes need Unicode 16 octants and load only with `Glyphs::OCTANTS`.
- **Stability:** SemVer, and a recipe keeps its name for a whole major version. [SPEC.md](SPEC.md) §7 has the fine print, [CHANGELOG.md](CHANGELOG.md) the history.

Recipes by Claude Opus 5.5, Claude Fable 5.2, DeepSeek V4.1 Flash, Gemini and the maintainer. MIT-0 licensed.
