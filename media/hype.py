#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.14"
# dependencies = ["fonttools", "numpy", "pillow>=11"]
# ///
"""Cuts a hype reel: one shimmer of this checkout at work on a terminal's status row, under the
transcript of the work it is waiting on, as at most twenty silent seconds of 1920x1080 H.264.

usage: media/hype.py REEL.toml           write the reel and its contact sheet
       media/hype.py REEL.toml stills    write the contact sheet alone
       media/hype.py scout OUT.png RECIPE SEED SCRIPT FROM TO
                                         chart a reenactment's colors, to find its moments

A reel and its sheet go to ~/programming/projects/demos as libshimmer-hype-<the reel's file name>,
and are not committed. media/hype/README.md owns a reel's grammar and its manner. Cutting needs
ffmpeg with libx264 and the JetBrains Mono NL font.
"""

import math
import re
import struct
import subprocess
import sys
import tomllib
from bisect import bisect_right
from collections.abc import Iterable, Iterator
from dataclasses import dataclass
from enum import Enum
from itertools import pairwise
from pathlib import Path
from typing import Any, Self

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

from press import Press, Rgb

HERE = Path(__file__).resolve().parent
CRATE = HERE / "proof" / "Cargo.toml"
DEMOS = Path.home() / "programming" / "projects" / "demos"

W, H, FPS = 1920, 1080, 30
#: Seconds a reel may run.
LIMIT = 20
#: libshimmer's tick, in seconds.
TICK = 0.032
#: Frames the status row takes to dip into the card before a cut and to rise from it after, and the reel to fade out.
DIP, FADE = 4, 15
#: Font px a reel may be set in, largest first: the transcript decides.
SIZES = range(72, 43, -1)
#: Of the font size, between lines.
LEADING = 0.12
#: px: the least stage about the card, the card about its text, the card's corners and its rim.
EDGE, PAD, RADIUS, RIM = 56, 60, 36, 3
#: px: the stage kept beneath the card, and the type of the credit set on it.
FOOT, CREDIT = 104, 38
#: px a glyph's glow reaches.
REACH = 128
#: The terminal's default colors.
FG, BG = (208, 208, 208), (14, 14, 17)
STAGE, BORDER, TURN = (6, 6, 8), (40, 40, 48), (22, 22, 28)
SOFT, MUTED, FAINT = (150, 150, 160), (118, 118, 128), (84, 84, 94)
#: The host's own text on the status row: halfway from the foreground to the background.
DIM = (111, 111, 113)
#: What a mark in braces makes of its text: a color, and whether it is bold.
MARKS: dict[str, tuple[Rgb, bool]] = {"*": (MUTED, True), "+": ((86, 150, 98), False), "-": ((156, 64, 64), False)}
MARKED = re.compile(r"\{([*+-])([^}]*)\}")

type Run = tuple[str, Rgb, bool]


class Spell(Enum):
    IDLE = 0
    BUSY = 1
    WAIT = 2


class Octant(int):
    """A glyph of the octant repertoire, as its eight pixels."""


class Wire:
    """A reader of the proof crate's wire, whose layout media/proof/src/lib.rs owns."""

    def __init__(self, data: bytes) -> None:
        self.data, self.at = data, 0

    def __bool__(self) -> bool:
        return self.at < len(self.data)

    def take(self, length: int) -> bytes:
        self.at += length
        return self.data[self.at - length : self.at]

    def byte(self) -> int:
        return self.take(1)[0]

    def rgb(self) -> Rgb:
        r, g, b = self.take(3)
        return r, g, b


@dataclass(frozen=True, slots=True)
class Cell:
    glyph: str | Octant
    bold: bool = False
    fg: Rgb | None = None
    bg: Rgb | None = None
    underline: Rgb | None = None

    @classmethod
    def read(cls, wire: Wire) -> Self:
        glyph = Octant(wire.byte()) if wire.byte() else wire.take(wire.byte()).decode()
        flags, fg, bg, underline = wire.byte(), wire.rgb(), wire.rgb(), wire.rgb()
        return cls(glyph, bool(flags & 1), fg if flags & 2 else None, bg if flags & 4 else None, underline if flags & 8 else None)


@dataclass(frozen=True, slots=True)
class Paint:
    """What a shimmer paints at one tick."""

    spell: Spell
    backdrop: tuple[Rgb, ...]
    cells: tuple[Cell, ...]

    @classmethod
    def read(cls, wire: Wire) -> Self:
        spell = Spell(wire.byte())
        wire.take(8)  # the intensity
        backdrop = tuple(wire.rgb() for _ in range(wire.byte()))
        return cls(spell, backdrop, tuple(Cell.read(wire) for _ in range(wire.byte())))

    def ground(self, col: int) -> Rgb:
        """What lies under a column: its cell's own background, else the backdrop, else the terminal's."""
        own = self.cells[col].bg if col < len(self.cells) else None
        return own or (self.backdrop[col] if col < len(self.backdrop) else BG)


@dataclass(frozen=True, slots=True)
class Cue:
    """A line of the transcript, and the frame of its scene it is said on."""

    frame: int
    line: str


@dataclass(frozen=True, slots=True)
class Scene:
    """A stretch of one reenactment, as a reel's file writes it."""

    seed: int
    script: str
    start: float
    span: float
    #: Ticks a frame.
    pace: float = 1.0
    #: The host's timer as the scene opens; None lets it run on from the scene before.
    elapsed: float | None = None
    cues: tuple[Cue, ...] = ()

    @classmethod
    def read(cls, raw: dict[str, Any]) -> Self:
        said = (row.partition(" ") for row in raw.pop("transcript", "").splitlines())
        return cls(cues=tuple(Cue(round(float(at) * FPS), line) for at, _, line in said), **raw)

    def film(self, recipe: str) -> tuple[Paint, ...]:
        """What the recipe's shimmer paints through the scene, tick by tick."""
        fg, bg = (bytes(color).hex() for color in (FG, BG))
        window = (str(self.start), str(self.start + self.span))
        command = ["cargo", "run", "--quiet", "--release", "--manifest-path", CRATE, "--bin", "film", "--", recipe, str(self.seed), self.script, *window, fg, bg]
        wire, paints = Wire(subprocess.run(command, check=True, stdout=subprocess.PIPE).stdout), []
        while wire:
            (length,) = struct.unpack("<H", wire.take(2))
            paints.append(Paint.read(Wire(wire.take(length))))
        return tuple(paints)


@dataclass(frozen=True, slots=True)
class Shot:
    """A scene on film, in its place in the reel."""

    paints: tuple[Paint, ...]
    pace: float
    #: The reel's frame it opens on.
    first: int
    #: The host's timer as it opens.
    clock: float
    #: Whether it opens on a cut, rather than on the tick after the shot before it.
    cut: bool

    @property
    def frames(self) -> int:
        return math.ceil(len(self.paints) / self.pace)


def runs(line: str) -> Iterator[Run]:
    """A transcript line as runs of one color and weight. What the user and the agent say is soft; a tool call, which marks its
    `{*verb}`, and its output are faint, but for the verb and each `{+pass}` and `{-failure}`."""
    plain, at = SOFT if line.startswith(("›", "•")) and "{*" not in line else FAINT, 0
    for marked in MARKED.finditer(line):
        yield line[at : marked.start()], plain, False
        yield marked[2], *MARKS[marked[1]]
        at = marked.end()
    yield line[at:], plain, False


def write(draw: ImageDraw.ImageDraw, press: Press, x: int, y: int, text: Iterable[Run]) -> None:
    """Sets runs along the cell grid from x, y."""
    for run, tone, heavy in text:
        for sym in run:
            if sym != " ":
                press.glyph(draw, x, y, sym, tone, BG, heavy)
            x += press.cw


def clock(seconds: float) -> str:
    hours, minutes, seconds = int(seconds) // 3600, int(seconds) // 60 % 60, int(seconds) % 60
    return f"{hours}h {minutes:02d}m {seconds:02d}s" if hours else f"{minutes}m {seconds:02d}s" if minutes else f"{seconds}s"


def smooth(t: float) -> float:
    t = min(1.0, max(0.0, t))
    return t * t * (3 - 2 * t)


def glow(picture: Image.Image) -> np.ndarray:
    """The light a picture's bright and saturated pixels shed about them. Its sides are multiples of 4."""
    small = np.asarray(picture.resize((picture.width // 4, picture.height // 4), Image.Resampling.BOX), np.float32)
    hi, lo = small.max(axis=2), small.min(axis=2)
    gain = np.clip((hi - 90) / 165, 0, 1) * (0.3 + 0.7 * (hi - lo) / np.maximum(hi, 1))
    lit = Image.fromarray(np.clip(small * gain[..., None], 0, 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(5))
    return np.asarray(lit.resize(picture.size, Image.Resampling.BILINEAR), np.float32)


class Card:
    """The terminal on its stage: the transcript above the status row, in the largest type that fits both."""

    def __init__(self, recipe: str, lines: tuple[str, ...], cols: int) -> None:
        rows = len(lines) + 2  # the transcript, a blank line, the status row
        for size in SIZES:
            press = Press(size)
            pitch = press.ch + round(size * LEADING)
            width, height = cols * press.cw + 2 * PAD, rows * pitch + 2 * PAD
            if width <= W - 2 * EDGE and height <= H - EDGE - FOOT:
                break
        else:
            raise SystemExit(f"hype.py: no legible type sets {cols} columns by {rows} rows: say less")
        self.recipe, self.lines, self.cols, self.press, self.pitch = recipe, lines, cols, press, pitch
        left, top = (W - width) // 2, EDGE + (H - EDGE - FOOT - height) // 2
        self.box = (left, top, left + width - 1, top + height - 1)
        #: Where the status row starts, and its px to the card's rim.
        self.row_at, self.row_width = (left + PAD, top + PAD + (rows - 1) * pitch), width - PAD - RIM

    def ground(self, depth: int) -> Image.Image:
        """The frame once `depth` lines are said, the status row bare."""
        ground = Image.new("RGB", (W, H), STAGE)
        draw = ImageDraw.Draw(ground)
        left, top, right, bottom = self.box
        draw.rounded_rectangle(self.box, RADIUS, fill=BG, outline=BORDER, width=RIM)
        for at, line in enumerate(self.lines[:depth]):
            y = top + PAD + at * self.pitch
            if line.startswith("›"):
                swell = round(self.press.size * 0.16)
                draw.rectangle([left + PAD // 2, y - swell, right - PAD // 2, y + self.press.ch + swell - 1], fill=TURN)
            write(draw, self.press, left + PAD, y, runs(line))
        credit = Press(CREDIT)
        plug = "cargo add libshimmer"
        write(draw, credit, left + RADIUS // 2, bottom + 24, [(f"libshimmer \u00b7 {self.recipe}", MUTED, False)])
        write(draw, credit, right - RADIUS // 2 - len(plug) * credit.cw, bottom + 24, [(plug, MUTED, False)])
        return ground

    def row(self, paint: Paint, suffix: str) -> Image.Image:
        """The status row: the shimmer's paint and the host's suffix after it, on the backdrop."""
        press = self.press
        strip = Image.new("RGB", (self.row_width, press.ch), BG)
        draw = ImageDraw.Draw(strip)
        cells = (*paint.cells, *(Cell(sym, fg=DIM) for sym in suffix))
        for col in range(max(len(cells), len(paint.backdrop))):
            draw.rectangle([col * press.cw, 0, (col + 1) * press.cw - 1, press.ch - 1], fill=paint.ground(col))
        for col, cell in enumerate(cells):
            x, fg = col * press.cw, cell.fg or FG
            match cell.glyph:
                case Octant() as pixels:
                    press.octant(draw, x, 0, pixels, fg)
                case str() as sym if sym.strip():
                    press.glyph(draw, x, 0, sym, fg, paint.ground(col), cell.bold)
            if cell.underline:
                press.underline(draw, x, 0, cell.underline)
        return strip


class Reel:
    """A cut: shots end to end on one card, the transcript said over them."""

    def __init__(self, path: Path) -> None:
        raw = tomllib.loads(path.read_text())
        recipe, scenes = raw["recipe"], tuple(Scene.read(scene) for scene in raw["scene"])
        self.name = path.stem
        shots: list[Shot] = []
        cues: list[tuple[int, str]] = []
        first, timer = 0, 0.0
        for before, scene in pairwise((None, *scenes)):
            runs_on = before is not None and (before.seed, before.script) == (scene.seed, scene.script) and abs(before.start + before.span - scene.start) < TICK / 2
            shot = Shot(scene.film(recipe), scene.pace, first, timer if scene.elapsed is None else scene.elapsed, cut=before is not None and not runs_on)
            cues += ((first + cue.frame, cue.line) for cue in scene.cues)
            shots.append(shot)
            first, timer = first + shot.frames, shot.clock + len(shot.paints) * TICK
        cues.sort(key=lambda cue: cue[0])
        self.shots, self.frames = tuple(shots), first
        #: The frame each line of the transcript is said on, in the transcript's order.
        self.said = [frame for frame, _ in cues]
        lines = tuple(line for _, line in cues)
        widest = max(len(paint.cells) + len(suffix) for paint, suffix, _ in map(self.status, range(self.frames)))
        self.card = Card(recipe, lines, max(widest, *(sum(len(run) for run, _, _ in runs(line)) for line in lines)))
        top, bottom = self.card.row_at[1] - REACH, self.card.row_at[1] + self.card.press.ch + REACH
        #: The rows of the frame the status row lights.
        self.band = slice(max(0, top // 4 * 4), min(H, math.ceil(bottom / 4) * 4))
        yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
        radius = np.hypot((xx - W / 2) / (W * 0.6), (yy - H * 0.46) / (H * 0.62))
        self.vignette = (1 - 0.55 * np.clip((radius - 0.5) / 0.8, 0, 1) ** 1.5)[..., None]
        #: Dither, against banding in the dark.
        self.noise = np.random.default_rng(7).uniform(-0.8, 0.8, (H, W, 3)).astype(np.float32)
        self.grounds: dict[int, tuple[np.ndarray, np.ndarray]] = {}

    def __str__(self) -> str:
        cut = "\n".join(
            f"  scene {n}  {shot.first / FPS:5.2f}s to {(shot.first + shot.frames) / FPS:5.2f}s  from {clock(shot.clock)}{'' if shot.cut or not n else '  runs on'}"
            for n, shot in enumerate(self.shots)
        )
        return f"{self.name}: {self.frames / FPS:.1f} s, {self.card.cols} columns by {len(self.said) + 2} rows in {self.card.press.size} px type\n{cut}"

    def status(self, k: int) -> tuple[Paint, str, float]:
        """What the status row shows on frame k: the paint, the host's suffix, and how far the row has risen from the card."""
        at = bisect_right([shot.first for shot in self.shots], k) - 1
        shot, j = self.shots[at], k - self.shots[at].first
        tick = int(j * shot.pace)
        paint = shot.paints[tick]
        suffix = "" if paint.spell is Spell.IDLE else f" ({clock(shot.clock + tick * TICK)} \u2022 esc)"
        risen = (j + 1) / (DIP + 1) if shot.cut else 1.0
        if at + 1 < len(self.shots) and self.shots[at + 1].cut:
            risen = min(risen, (shot.frames - j) / (DIP + 1))
        return paint, suffix, smooth(risen)

    def ground(self, depth: int) -> tuple[np.ndarray, np.ndarray]:
        """The finished frame once `depth` lines are said, the status row bare; and its band, in light, before the dither."""
        if depth not in self.grounds:
            bare = self.card.ground(depth)
            lit = np.asarray(bare, np.float32) * self.vignette + glow(bare)
            self.grounds[depth] = np.clip(np.rint(lit + self.noise), 0, 255).astype(np.uint8), lit[self.band]
        return self.grounds[depth]

    def frame(self, k: int) -> np.ndarray:
        paint, suffix, risen = self.status(k)
        ground, lit = self.ground(bisect_right(self.said, k))
        # Where the row goes the ground is bare card, and light adds: only the band is worked again.
        band = Image.new("RGB", (W, self.band.stop - self.band.start), BG)
        strip = self.card.row(paint, suffix)
        x, y = self.card.row_at
        band.paste(strip if risen == 1 else Image.blend(Image.new("RGB", strip.size, BG), strip, risen), (x, y - self.band.start))
        lit = lit + (np.asarray(band, np.float32) - np.float32(BG)) * self.vignette[self.band] + glow(band)
        frame = ground.copy()
        frame[self.band] = np.clip(np.rint(lit + self.noise[self.band]), 0, 255)
        if (left := self.frames - 1 - k) < FADE:
            frame = np.rint(frame * smooth(left / FADE)).astype(np.uint8)
        return frame


def encoder(out: Path) -> subprocess.Popen[bytes]:
    """An ffmpeg that takes the reel's frames, raw, and writes them to `out` for a feed."""
    tagged = "scale=out_color_matrix=bt709:out_range=tv:flags=lanczos+accurate_rnd+full_chroma_int,format=yuv420p,setparams=color_primaries=bt709:color_trc=bt709:colorspace=bt709:range=tv"
    codec = ["-c:v", "libx264", "-preset", "slow", "-crf", "16", "-profile:v", "high", "-level:v", "4.1", "-x264-params", "aq-mode=3", "-g", str(2 * FPS)]
    raw = ["-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{W}x{H}", "-r", str(FPS), "-i", "-"]
    return subprocess.Popen(["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", *raw, "-vf", tagged, *codec, "-movflags", "+faststart", "-f", "mp4", out], stdin=subprocess.PIPE)


def scout(out: Path, recipe: str, scene: Scene) -> None:
    """Charts the scene for whoever is looking for its moments: time runs down, a tick a row and thirty seconds a panel, each second
    numbered; across lie the cells, at left what is under each and at right its ink."""
    paints = scene.film(recipe)
    cols = max(max(len(paint.cells), len(paint.backdrop)) for paint in paints)
    cell, deep = 10, round(30 / TICK)
    wide = 2 * cols * cell + 80
    chart = Image.new("RGB", (math.ceil(len(paints) / deep) * wide, deep), STAGE)
    draw = ImageDraw.Draw(chart)
    for tick, paint in enumerate(paints):
        panel, y = divmod(tick, deep)
        x = panel * wide + 50
        for col in range(cols):
            draw.line([x + col * cell, y, x + (col + 1) * cell - 1, y], fill=paint.ground(col))
            if col < len(paint.cells) and paint.cells[col].glyph != " ":
                draw.line([x + (cols + col + 1) * cell, y, x + (cols + col + 2) * cell - 1, y], fill=paint.cells[col].fg or FG)
        if math.floor(tick * TICK) != math.floor((tick - 1) * TICK):
            draw.text((x - 44, y - 5), f"{scene.start + tick * TICK:5.0f}", fill=SOFT)
    chart.save(out)


def main() -> None:
    match sys.argv[1:]:
        case ["scout", out, recipe, seed, script, start, end]:
            return scout(Path(out), recipe, Scene(int(seed), script, float(start), float(end) - float(start)))
        case [path]:
            whole = True
        case [path, "stills"]:
            whole = False
        case _:
            raise SystemExit(__doc__)
    reel = Reel(Path(path))
    print(reel)
    if reel.frames > LIMIT * FPS:
        raise SystemExit(f"hype.py: a reel has {LIMIT} s: show less")
    out = DEMOS / f"libshimmer-hype-{reel.name}.mp4"
    # A quarter and three quarters of the way through each shot.
    picks = [shot.first + shot.frames * quarter // 4 for shot in reel.shots for quarter in (1, 3)]
    if whole:
        staged = out.with_name(out.name + ".part")
        ffmpeg = encoder(staged)
        assert ffmpeg.stdin
        try:
            stills = {}
            for k in range(reel.frames):
                frame = reel.frame(k)
                ffmpeg.stdin.write(frame.tobytes())
                if k in picks:
                    stills[k] = frame
            ffmpeg.stdin.close()
            if ffmpeg.wait():
                raise SystemExit(f"hype.py: ffmpeg failed with {ffmpeg.returncode}")
            staged.replace(out)
        finally:
            staged.unlink(missing_ok=True)
        print(out)
    else:
        stills = {k: reel.frame(k) for k in picks}
    sheet = Image.new("RGB", (W, len(reel.shots) * H // 2))
    for n, k in enumerate(picks):
        sheet.paste(Image.fromarray(stills[k]).resize((W // 2, H // 2), Image.Resampling.LANCZOS), (n % 2 * W // 2, n // 2 * H // 2))
    sheet.save(out.with_suffix(".jpg"), quality=88)
    print(out.with_suffix(".jpg"))


if __name__ == "__main__":
    main()
