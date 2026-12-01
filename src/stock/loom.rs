//! Loom: a Jacquard loom weaves the caption as warp and weft. A three-cell braille punch card
//! scrolls vertically while a gold shuttle darts back and forth across the line, flipping the shed
//! and stamping twill, herringbone, houndstooth or damask drafts into the cells; each bout advances
//! to a new draft and dyed yarn.

use super::GEMINI;
use crate::Spell;
use crate::kit::{GOLD, Rng, bump, lag, real};
use crate::paint::{Ink, Palette, Rgb};
use crate::recipe::{Glyphs, Recipe};
use crate::stage::{Canvas, Shader, Stage, TICK_SECS};

pub(super) const RECIPE: Recipe = Recipe {
    name: "Loom",
    blurb: "a jacquard shuttle weaves the line",
    credit: GEMINI,
    needs: Glyphs::BASE,
    listens: false,
    summon: |seed| Box::new(Loom::new(seed)),
};

/// Unicode Braille dot masks for a 2x4 punch-card cell, indexed by row then column.
const BRAILLE_DOTS: [[u8; 2]; 4] = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];

fn braille(bits: u8) -> char {
    char::from_u32(0x2800 | u32::from(bits)).unwrap_or('⠀')
}

const CARD_PAPER: Rgb = Rgb(218.0, 198.0, 152.0);

struct Draft {
    /// Four repeating weft rows; bit (col % period) lifts the warp thread over the weft.
    rows: [u8; 4],
    period: usize,
    weft: Rgb,
    warp: Rgb,
}

impl Draft {
    fn over(&self, pick: usize, col: usize) -> bool {
        (self.rows[pick % self.rows.len()] >> (col % self.period)) & 1 == 1
    }
}

const DRAFTS: [Draft; 4] = [
    // Twill 2/2 in madder crimson and raw linen.
    Draft {
        rows: [0b1100, 0b0110, 0b0011, 0b1001],
        period: 4,
        weft: Rgb(220.0, 72.0, 92.0),
        warp: Rgb(235.0, 200.0, 128.0),
    },
    // Six-column herringbone in woad indigo and ecru.
    Draft {
        rows: [0b11_0010, 0b01_1001, 0b00_1110, 0b10_0100],
        period: 6,
        weft: Rgb(78.0, 148.0, 245.0),
        warp: Rgb(228.0, 224.0, 210.0),
    },
    // Houndstooth in saffron ochre and plum.
    Draft {
        rows: [0b1100, 0b1001, 0b0011, 0b0110],
        period: 4,
        weft: Rgb(245.0, 168.0, 48.0),
        warp: Rgb(172.0, 130.0, 240.0),
    },
    // Damask in verdigris silk and gilt.
    Draft {
        rows: [0b1010, 0b0110, 0b1101, 0b0100],
        period: 4,
        weft: Rgb(56.0, 208.0, 164.0),
        warp: Rgb(245.0, 214.0, 132.0),
    },
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Travel {
    Right,
    Left,
}

struct Loom {
    draft: usize,
    shuttle: f64,
    travel: Travel,
    pick: usize,
    snap: f64,
    woven: Vec<usize>,
}

impl Loom {
    fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        Self {
            draft: rng.below(DRAFTS.len()),
            shuttle: 0.0,
            travel: Travel::Right,
            pick: 0,
            snap: 0.0,
            woven: Vec::new(),
        }
    }

    fn card_cell(&self, col_offset: usize) -> char {
        let draft = &DRAFTS[self.draft];
        let mut bits = 0_u8;
        for (row, masks) in BRAILLE_DOTS.iter().enumerate() {
            for (dx, &mask) in masks.iter().enumerate() {
                if draft.over(self.pick + row, col_offset + dx) {
                    bits |= mask;
                }
            }
        }
        braille(bits)
    }
}

impl Shader for Loom {
    fn idle(&mut self, _stage: &Stage) {
        self.draft = (self.draft + 1) % DRAFTS.len();
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Shuttle sweep endpoints are clamped into 0..len before stamping woven picks."
    )]
    fn tick(&mut self, stage: &Stage) {
        let len = stage.caption.len();
        if self.woven.len() != len {
            self.woven.resize(len, self.pick);
        }
        self.snap = (self.snap - TICK_SECS * 4.5).max(0.0);
        if len == 0 {
            self.shuttle = 0.0;
            return;
        }
        let max_x = real(len - 1);
        if stage.busy() {
            let speed = 10.0 + stage.flow(0.4) * 0.24;
            let prev = self.shuttle;
            match self.travel {
                Travel::Right => self.shuttle += speed * TICK_SECS,
                Travel::Left => self.shuttle -= speed * TICK_SECS,
            }
            let lo = prev.min(self.shuttle).floor().clamp(0.0, max_x) as usize;
            let hi = prev.max(self.shuttle).ceil().clamp(0.0, max_x) as usize;
            for slot in &mut self.woven[lo..=hi] {
                *slot = self.pick;
            }
            if self.shuttle >= max_x + 0.5 {
                self.shuttle = max_x + 0.5;
                self.travel = Travel::Left;
                self.pick += 1;
                self.snap = 1.0;
            } else if self.shuttle <= 0.0 {
                self.shuttle = 0.0;
                self.travel = Travel::Right;
                self.pick += 1;
                self.snap = 1.0;
            }
        } else if stage.spell == Spell::Wait {
            let selvedge = match self.travel {
                Travel::Right => 0.0,
                Travel::Left => max_x,
            };
            self.shuttle = lag(self.shuttle, selvedge, 0.25);
        }
    }

    fn status(&self, stage: &Stage, palette: Palette, canvas: &mut Canvas) {
        let draft = &DRAFTS[self.draft];
        let weft = palette.legible(draft.weft);
        let warp = palette.legible(draft.warp);
        let shuttle_gold = palette.legible(GOLD);
        let card = palette.legible(CARD_PAPER);
        let dark = palette.bg.luma() < 0.5;

        // Three-cell Braille Jacquard punch card scrolling vertically with each pick.
        canvas.mark = (0..3)
            .map(|c| {
                let lit = c == self.pick % 3;
                let fg = if lit {
                    shuttle_gold
                } else {
                    card.blend(palette.grey(0.5), 0.55)
                };
                Ink::of(self.card_cell(2 * c))
                    .fg(fg)
                    .bold(lit && stage.busy())
            })
            .collect();

        canvas.letters = stage.letters(|i, _| {
            let row_pick = self.woven.get(i).copied().unwrap_or(self.pick);
            let over = draft.over(row_pick, i);
            let hit = if stage.busy() {
                bump(real(i) - self.shuttle, 1.9)
            } else {
                0.0
            };
            let bg_alpha = match (dark, over) {
                (true, true) => 0.24,
                (true, false) => 0.09,
                (false, true) => 0.16,
                (false, false) => 0.05,
            };
            let bg = (if over { weft } else { warp }).blend(palette.bg, bg_alpha + hit * 0.22);
            let base_fg = if over {
                weft.blend(palette.fg, 0.45)
            } else {
                warp.blend(palette.fg, 0.35)
            };
            let fg = if hit > 0.35 {
                shuttle_gold.blend(base_fg, hit)
            } else {
                base_fg
            };
            let shed_ul = (over != (self.pick % 2 == 1)).then(|| weft.blend(palette.bg, 0.65));
            let ink = Ink::default().fg(fg).bg(bg).bold(hit > 0.55);
            if hit > 0.35 {
                ink.underline(shuttle_gold)
            } else if let Some(ul) = shed_ul {
                ink.underline(ul)
            } else {
                ink
            }
        });

        let selvage = if self.snap > 0.3 {
            if self.pick.is_multiple_of(2) {
                '╮'
            } else {
                '╯'
            }
        } else if stage.spell == Spell::Wait {
            '┄'
        } else {
            '─'
        };
        let tail_fg = if self.snap > 0.3 {
            shuttle_gold
        } else {
            weft.blend(palette.grey(0.5), 0.6)
        };
        canvas.tail = vec![Ink::of(selvage).fg(tail_fg).bold(self.snap > 0.5)];
    }

    fn bullet(&self, _stage: &Stage, palette: Palette) -> Ink {
        let weft = palette.legible(DRAFTS[self.draft].weft);
        Ink::of(self.card_cell(0)).fg(weft)
    }
}
