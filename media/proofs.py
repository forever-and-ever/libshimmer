#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.14"
# dependencies = ["fonttools[woff]"]
# ///
"""Assembles a proof sheet: this checkout's shimmers, compiled to wasm, reenacting the moments a
sheet lists, as one page for the demo server.

usage: media/proofs.py SHEET.toml    write ~/programming/projects/demos/libshimmer-<slug>.html

A sheet names itself and groups its proofs; media/proof/src/lib.rs owns the grammar of a script.
The page carries the faces it is drawn in, cut down to the base repertoire, and so needs
fontconfig to find JetBrains Mono NL, DejaVu Sans Mono and DejaVu Sans.
"""

import base64
import html
import io
import json
import subprocess
import sys
import tomllib
from dataclasses import asdict, dataclass
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont

HERE = Path(__file__).resolve().parent
CRATE = HERE / "proof" / "Cargo.toml"
DEMOS = Path.home() / "programming" / "projects" / "demos"
#: The faces a sheet carries, each beside the family it is cut from: the terminal's own, and two
#: for the symbols it lacks, in the order a glyph is sought in them.
FACES = (("Proof Mono", "JetBrains Mono NL"), ("Proof Symbols", "DejaVu Sans Mono"), ("Proof Signs", "DejaVu Sans"))
#: The base repertoire, which a recipe paints without declaring it: SPEC.md, P11.
BASE = ((0x20, 0x7E), (0xA0, 0x2FF), (0x370, 0x4FF), (0x2000, 0x206F), (0x2190, 0x23FF), (0x2500, 0x27BF), (0x2800, 0x28FF))


@dataclass(frozen=True, slots=True)
class Proof:
    """One moment of one recipe: the script that leads to it, and the seconds of it to play."""

    recipe: str
    name: str
    kind: str
    seed: int
    script: str
    start: float
    span: float
    what: str
    when: str


@dataclass(frozen=True, slots=True)
class Group:
    name: str
    note: str
    proofs: tuple[Proof, ...]


@dataclass(frozen=True, slots=True)
class Sheet:
    slug: str
    title: str
    description: str
    where: str
    groups: tuple[Group, ...]

    @classmethod
    def read(cls, path: Path) -> Sheet:
        raw = tomllib.loads(path.read_text())
        groups = tuple(
            Group(group["name"], group["note"], tuple(Proof(**proof) for proof in group["proof"]))
            for group in raw.pop("group")
        )
        return cls(groups=groups, **raw)


def cargo(*args: str) -> bytes:
    return subprocess.run(["cargo", *args, "--manifest-path", CRATE], check=True, stdout=subprocess.PIPE).stdout


def wasm() -> bytes:
    """The proof crate, built for the browser."""
    cargo("build", "--quiet", "--release", "--lib", "--target", "wasm32-unknown-unknown")
    target = Path(json.loads(cargo("metadata", "--format-version", "1", "--no-deps"))["target_directory"])
    return (target / "wasm32-unknown-unknown" / "release" / "proof.wasm").read_bytes()


def faces() -> str:
    """The @font-face rules of the faces: each cut down to what of the base repertoire it holds and the faces before it lack."""
    rules, lacking = [], {code for low, high in BASE for code in range(low, high + 1)}
    for name, family in FACES:
        held: set[int] = set()
        for weight, heft in ((400, "regular"), (700, "bold")):
            found = subprocess.run(["fc-match", "-f", "%{family}\t%{file}", f"{family}:weight={heft}"], check=True, capture_output=True, text=True).stdout
            families, path = found.split("\t")
            if family not in families.split(","):
                raise SystemExit(f"fontconfig has no {heft} {family}")
            font = TTFont(path)
            wanted = lacking & set(font.getBestCmap())
            options = subset.Options(layout_features=[], name_IDs=[], notdef_outline=True)
            # FontForge's timestamps, which nothing reads
            options.drop_tables += ["FFTM"]
            cut = subset.Subsetter(options)
            cut.populate(unicodes=wanted)
            cut.subset(font)
            font.flavor = "woff2"
            woff = io.BytesIO()
            font.save(woff)
            data = base64.b64encode(woff.getvalue()).decode()
            rules.append(f'@font-face {{ font-family: "{name}"; font-weight: {weight}; src: url("data:font/woff2;base64,{data}") format("woff2"); font-display: block; }}')
            held |= wanted
        lacking -= held
    return "\n".join(rules)


def main() -> None:
    match sys.argv[1:]:
        case [path]:
            sheet = Sheet.read(Path(path))
        case _:
            raise SystemExit(__doc__)
    page = (HERE / "proof" / "sheet.html").read_text()
    for mark, text in (
        ("/*TITLE*/", html.escape(sheet.title)),
        ("/*DESCRIPTION*/", html.escape(sheet.description)),
        ("/*WHERE*/", html.escape(sheet.where)),
        ("/*FACES*/", faces()),
        ("/*WASM*/", base64.b64encode(wasm()).decode()),
        ("/*SHEET*/null", json.dumps({"groups": [asdict(group) for group in sheet.groups]}, ensure_ascii=False)),
    ):
        page = page.replace(mark, text)
    out = DEMOS / f"libshimmer-{sheet.slug}.html"
    out.write_text(page)
    print(out)


main()
