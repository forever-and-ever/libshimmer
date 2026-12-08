"""A terminal's type: sets cells as a terminal draws them, for roster.py and hype.py."""

import functools
import subprocess
from pathlib import Path

from fontTools.ttLib import TTFont
from PIL import ImageDraw, ImageFont

FAMILY = "JetBrains Mono NL"

type Rgb = tuple[int, int, int]


@functools.cache
def faces() -> tuple[str, str]:
    """The primary regular and bold files, as fontconfig finds them."""
    regular, bold = (
        subprocess.run(["fc-match", "-f", "%{file}", f"{FAMILY}:style={style}"], capture_output=True, text=True, check=True).stdout
        for style in ("Regular", "Bold")
    )
    for path in (regular, bold):
        if "JetBrainsMono" not in Path(path).name:
            raise SystemExit(f"install {FAMILY}; fontconfig offers {path}")
    return regular, bold


@functools.cache
def face(path: str, size: int, index: int = 0) -> ImageFont.FreeTypeFont:
    return ImageFont.truetype(path, size, index=index)


@functools.cache
def coverage(path: str, index: int = 0) -> frozenset[int]:
    return frozenset(TTFont(path, fontNumber=index, lazy=True)["cmap"].getBestCmap())


@functools.cache
def font_for(sym: str, heavy: bool, size: int) -> ImageFont.FreeTypeFont:
    """The font a terminal draws sym in: the primary face when it has every code point, else the
    first face fontconfig falls back to that does. Never a face that would draw a missing glyph."""
    primary = faces()[heavy]
    if all(ord(c) in coverage(primary) for c in sym):
        return face(primary, size)
    family = FAMILY + (":bold" if heavy else "")
    charset = " ".join(f"{ord(c):x}" for c in sym)
    found = subprocess.run(["fc-match", "-s", "-f", "%{file}\t%{index}\n", f"{family}:charset={charset}"], capture_output=True, text=True).stdout
    for line in found.splitlines():
        path, _, index = line.partition("\t")
        if path.endswith((".ttf", ".otf", ".ttc")) and all(ord(c) in coverage(path, int(index or 0)) for c in sym):
            return face(path, size, int(index or 0))
    raise SystemExit(f"no installed font draws {sym!r}")


class Press:
    """The type at one size, and the cell grid it sets: `cw` by `ch` px a cell."""

    def __init__(self, size: int) -> None:
        self.size = size
        regular = face(faces()[0], size)
        self.ascent, descent = regular.getmetrics()
        self.cw, self.ch = round(regular.getlength("M")), self.ascent + descent

    def octant(self, draw: ImageDraw.ImageDraw, x: int, y: int, pixels: int, fg: Rgb) -> None:
        """Draws the octant of these pixels on the cell grid, as terminals do natively."""
        for bit in range(8):
            if pixels >> bit & 1:
                px, py = bit & 1, bit >> 1
                x0, x1 = x + round(px * self.cw / 2), x + round((px + 1) * self.cw / 2)
                y0, y1 = y + round(py * self.ch / 4), y + round((py + 1) * self.ch / 4)
                draw.rectangle([x0, y0, x1 - 1, y1 - 1], fill=fg)

    def block(self, draw: ImageDraw.ImageDraw, x: int, y: int, sym: str, fg: Rgb, bg: Rgb) -> bool:
        """Draws a block element on the cell grid, as terminals do natively. False if sym is not one."""
        cw, height, o = self.cw, self.ch, ord(sym)
        if 0x2581 <= o <= 0x2588:  # lower eighths
            h = round(height * (o - 0x2580) / 8)
            draw.rectangle([x, y + height - h, x + cw - 1, y + height - 1], fill=fg)
        elif 0x2589 <= o <= 0x258F:  # left eighths
            w = round(cw * (0x2590 - o) / 8)
            draw.rectangle([x, y, x + w - 1, y + height - 1], fill=fg)
        elif o == 0x2594:  # upper eighth
            draw.rectangle([x, y, x + cw - 1, y + round(height / 8) - 1], fill=fg)
        elif o == 0x2595:  # right eighth
            draw.rectangle([x + cw - round(cw / 8), y, x + cw - 1, y + height - 1], fill=fg)
        elif 0x2591 <= o <= 0x2593:  # shades
            a = (o - 0x2590) / 4
            draw.rectangle([x, y, x + cw - 1, y + height - 1], fill=tuple(round(f * a + b * (1 - a)) for f, b in zip(fg, bg, strict=True)))
        else:
            return False
        return True

    def glyph(self, draw: ImageDraw.ImageDraw, x: int, y: int, sym: str, fg: Rgb, bg: Rgb, heavy: bool) -> None:
        """Draws sym from the cell at x, y: a block element natively, anything else centred in the cells its font gives it."""
        if not self.block(draw, x, y, sym[0], fg, bg):
            font = font_for(sym, heavy, self.size)
            w = font.getlength(sym)
            draw.text((x + (self.cw * max(1, round(w / self.cw)) - w) / 2, y + self.ascent), sym, font=font, fill=fg, anchor="ls")

    def underline(self, draw: ImageDraw.ImageDraw, x: int, y: int, color: Rgb) -> None:
        uy = y + self.ascent + max(2, round(self.size * 0.1))
        draw.rectangle([x, uy, x + self.cw - 1, uy + max(1, round(self.size / 16)) - 1], fill=color)
