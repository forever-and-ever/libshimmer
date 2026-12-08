#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.14"
# dependencies = []
# ///
"""Assembles a proof sheet: this checkout's shimmers, compiled to wasm, reenacting the moments a
sheet lists, as one page for the demo server.

usage: media/proofs.py SHEET.toml    write ~/programming/projects/demos/libshimmer-<slug>.html

A sheet names itself and groups its proofs; media/proof/src/lib.rs owns the grammar of a script.
"""

import base64
import html
import json
import subprocess
import sys
import tomllib
from dataclasses import asdict, dataclass
from pathlib import Path

HERE = Path(__file__).resolve().parent
CRATE = HERE / "proof" / "Cargo.toml"
DEMOS = Path.home() / "programming" / "projects" / "demos"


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
        ("/*WASM*/", base64.b64encode(wasm()).decode()),
        ("/*SHEET*/null", json.dumps({"groups": [asdict(group) for group in sheet.groups]}, ensure_ascii=False)),
    ):
        page = page.replace(mark, text)
    out = DEMOS / f"libshimmer-{sheet.slug}.html"
    out.write_text(page)
    print(out)


main()
