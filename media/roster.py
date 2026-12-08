#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.12"
# dependencies = ["fonttools", "pillow>=11"]
# ///
"""Renders the README's roster reel, media/roster.webp, from this checkout: every stock recipe paints
its own name through the preview script, drawn as a terminal draws it.

usage: media/roster.py                       render roster.webp and record its frames' fingerprint
       media/roster.py check                 fail unless roster.webp shows this checkout's frames
       media/roster.py stills OUT.png N...   a sheet of frames N..., for review

Rendering needs ffmpeg with libwebp and the JetBrains Mono NL font; checking needs only cargo.
"""
import hashlib, json, math, subprocess, sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageEnhance, ImageFilter

from press import Press

HERE = Path(__file__).resolve().parent
WEBP, FINGERPRINT = HERE / 'roster.webp', HERE / 'roster.sha256'
SIZE = 32                     # font px; the reel is drawn at twice its display size
COLUMNS, ITEM_CELLS = 3, 22   # columns of the wall, cells each item keeps
FADE_CELLS = 6                # cells over which a clipped backdrop fades out
RADIUS = 28                   # px, the card's corners
PAD, GUTTER = 72, 76          # px
FG, BG = (208, 208, 208), (14, 14, 17)
GLOW, GLOW_RADIUS = 0.55, 9
FPS = 31.25                   # one frame a 32 ms tick


def dump():
    """The reel's JSON lines from this checkout's code, and their running fingerprint."""
    digest = hashlib.sha256()
    reel = subprocess.Popen(['cargo', 'run', '-q', '--release', '--manifest-path', HERE / 'reel' / 'Cargo.toml', '--', '1'], stdout=subprocess.PIPE)

    def lines():
        for line in reel.stdout:
            digest.update(line)
            yield json.loads(line)
        if reel.wait():
            raise SystemExit(f'roster.py: the reel failed with {reel.returncode}')

    return lines(), digest


def rgb(hexcode, default):
    return default if hexcode == '-' else tuple(int(hexcode[i:i + 2], 16) for i in (0, 2, 4))


class Wall:
    """The roster on a card: columns of recipes, each painting its own name."""

    def __init__(self, head):
        self.press = Press(SIZE)
        self.cw, self.ch = self.press.cw, self.press.ch
        self.gap = round(self.ch * 0.62)
        self.octants = head['octants']
        self.rows = math.ceil(len(head['names']) / COLUMNS)
        self.width = 2 * PAD + COLUMNS * ITEM_CELLS * self.cw + (COLUMNS - 1) * GUTTER
        self.height = 2 * PAD + self.rows * self.ch + (self.rows - 1) * self.gap
        # 255 at the left edge, 0 at the right
        self.fade = Image.linear_gradient('L').rotate(90, expand=True).resize((FADE_CELLS * self.cw, self.ch))
        self.card = Image.new('L', (self.width, self.height), 0)
        ImageDraw.Draw(self.card).rounded_rectangle([0, 0, self.width - 1, self.height - 1], RADIUS, fill=255)

    def origin(self, i):
        col, row = divmod(i, self.rows)
        return PAD + col * (ITEM_CELLS * self.cw + GUTTER), PAD + row * (self.ch + self.gap)

    def frame(self, frame):
        img = Image.new('RGB', (self.width, self.height), BG)
        draw = ImageDraw.Draw(img)
        for i, row in enumerate(frame['rows']):
            x0, y = self.origin(i)
            for col, (sym, fg, bg, heavy, under) in enumerate(row[:ITEM_CELLS]):
                x = x0 + col * self.cw
                fgc, bgc = rgb(fg, FG), rgb(bg, BG)
                if bgc != BG:
                    draw.rectangle([x, y, x + self.cw - 1, y + self.ch - 1], fill=bgc)
                if sym[0] in self.octants:
                    self.press.octant(draw, x, y, self.octants[sym[0]], fgc)
                elif sym != ' ':
                    self.press.glyph(draw, x, y, sym, fgc, bgc, bool(heavy))
                if under != '-':
                    self.press.underline(draw, x, y, rgb(under, FG))
            # A backdrop clipped at the item's edge fades out rather than stopping.
            fx = x0 + (ITEM_CELLS - FADE_CELLS) * self.cw
            box = (fx, y, fx + FADE_CELLS * self.cw, y + self.ch)
            img.paste(Image.composite(img.crop(box), Image.new('RGB', self.fade.size, BG), self.fade), box[:2])
        if GLOW:
            halo = ImageEnhance.Brightness(img.filter(ImageFilter.GaussianBlur(GLOW_RADIUS))).enhance(GLOW)
            img = ImageChops.screen(img, halo)
        img.putalpha(self.card)
        return img


def render():
    frames, digest = dump()
    wall = Wall(next(frames))
    staged = WEBP.with_name('roster.webp.part')
    encoder = subprocess.Popen(['ffmpeg', '-loglevel', 'error', '-y', '-f', 'rawvideo', '-pix_fmt', 'rgba', '-s', f'{wall.width}x{wall.height}', '-framerate', str(FPS), '-i', '-', '-c:v', 'libwebp_anim', '-pix_fmt', 'yuva420p', '-quality', '80', '-compression_level', '6', '-loop', '0', '-f', 'webp', staged], stdin=subprocess.PIPE)
    try:
        for frame in frames:
            encoder.stdin.write(wall.frame(frame).tobytes())
        encoder.stdin.close()
        if encoder.wait():
            raise SystemExit(f'roster.py: ffmpeg failed with {encoder.returncode}')
        staged.replace(WEBP)
    finally:
        staged.unlink(missing_ok=True)
    FINGERPRINT.write_text(digest.hexdigest() + '\n')


def check():
    frames, digest = dump()
    for _ in frames:
        pass
    if not FINGERPRINT.exists() or FINGERPRINT.read_text().strip() != digest.hexdigest():
        raise SystemExit('roster.py: media/roster.webp no longer shows this checkout; run media/roster.py and commit the reel')


def stills(out, picks):
    frames, _ = dump()
    wall = Wall(next(frames))
    kept = {n: frame for n, frame in enumerate(frames) if n in picks}
    sheet = Image.new('RGBA', (wall.width, wall.height * len(picks)), (255, 255, 255, 255))
    for k, n in enumerate(picks):
        sheet.alpha_composite(wall.frame(kept[n]), (0, k * wall.height))
    sheet.save(out)


def main():
    match sys.argv[1:]:
        case []:
            render()
        case ['check']:
            check()
        case ['stills', out, *picks] if picks:
            stills(out, [int(n) for n in picks])
        case _:
            raise SystemExit(__doc__)


if __name__ == '__main__':
    main()
