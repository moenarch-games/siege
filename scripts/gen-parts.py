#!/usr/bin/env python3
"""Writes the simulation's table of parts (crates/siege-sim/src/parts/table.rs) from the pinned
castle kit's descriptor, so that what collides and what is drawn have one source: each part's solid
boxes, how much of them is solid, and what each material weighs. How strong a part is, is the
game's own choice and stands here.

  scripts/fetch-castle-kit.sh && python3 -I scripts/gen-parts.py [--check]
"""
import json
import pathlib
import subprocess
import sys
import tarfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
TABLE = ROOT / "crates/siege-sim/src/parts/table.rs"
# Beside a plain block of the same stuff and volume.
STRENGTH = {"arch": 1.2, "deck": 0.3, "roof": 0.6}
# The order the simulation knows them in: moving one changes every state hash.
PARTS = """stretcher header half loop merlon voussoir-8 voussoir-10 voussoir-12 arch door
deck-r8 deck-r10 deck-r12 deck-s2 deck-s3 deck-s4 deck-s5
roof-r8 roof-r10 roof-r12 roof-s2 roof-s3 roof-bay standard
bar portcullis ram-frame ram-beam""".split()
# What the pinned kit does not have yet, as it will: (its boxes' middles and sizes, how much of them is solid).
AHEAD = {
    "bar": ([([0, 0, 0], [2.9, 0.22, 0.18])], 1.0),
    "portcullis": ([([0, 0, 0], [2.94, 2.36, 0.16])], 0.45),
    "ram-frame": (
        [([side * 1.2, 0.35, 0], [0.3, 0.7, 5.4]) for side in (-1, 1)]
        + [([x * 1.2, 1.65, z * 2.25], [0.26, 1.9, 0.26]) for x in (-1, 1) for z in (-1, 1)]
        + [([0, 2.75, 0], [3.0, 0.3, 5.6]), ([0, 3.1, 0], [1.9, 0.4, 5.6]), ([0, 3.5, 0], [0.8, 0.4, 5.6])],
        0.3,
    ),
    "ram-beam": ([([0, 0, 0], [0.46, 0.46, 6.6])], 0.8),
}
MATERIALS = "limestone sandstone brick granite timber tile slate".split()


def descriptor():
    with tarfile.open(ROOT / "target/siege-castle/kit.tar") as tar:
        manifest = json.load(tar.extractfile("manifest.json"))
        for asset in manifest["assets"]:
            for attachment in asset["attachments"]:
                if attachment["name"] == "siege-castle-descriptor":
                    return json.load(tar.extractfile(attachment["path"]))
    sys.exit("the kit has no siege-castle-descriptor")


def number(value):
    return repr(round(float(value), 4))


def vector(values):
    return f"[{', '.join(number(value) for value in values)}]"


def camel(name):
    return "".join(word.capitalize() for word in name.split("-"))


def main():
    pieces = descriptor()["assets"]
    first = {}
    density = {}
    for piece in pieces:
        material, part = piece["role"].split(".")[:2]
        if material in MATERIALS:
            first.setdefault(part, piece)
            if "density" in piece:
                density[material] = piece["density"]
        elif piece["role"].startswith("standard.pole"):
            first["standard"] = piece
        elif material == "ram":
            first[f"ram-{part}"] = piece
    for name, (boxes, fill) in AHEAD.items():
        proxies = [{"center": centre, "size": size} for centre, size in boxes]
        first.setdefault(name, {"class": "timber", "fill": fill, "collisionProxies": proxies})
    lines = [
        "//! Every part, written by `scripts/gen-parts.py` from the kit's descriptor; see [`super`].",
        "",
        "use super::{Class, PartBox, Spec};",
        "use crate::material::Material;",
        "use crate::math::Vector;",
        "",
        "/// A kind of piece.",
        "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]",
        "pub enum Part {",
        *(f"    {camel(name)}," for name in PARTS),
        "}",
        "",
        "/// Kilograms per cubic metre.",
        "pub const fn density(material: Material) -> f32 {",
        "    match material {",
        *(f"        Material::{camel(name)} => {number(density[name])}," for name in MATERIALS),
        "    }",
        "}",
        "",
        "const fn solid(centre: [f32; 3], size: [f32; 3]) -> PartBox {",
        "    PartBox { centre: Vector(centre[0], centre[1], centre[2]), half: Vector(size[0] / 2.0, size[1] / 2.0, size[2] / 2.0) }",
        "}",
        "",
        "impl Part {",
        f"    pub const ALL: [Self; {len(PARTS)}] = [",
        *(f"        Self::{camel(name)}," for name in PARTS),
        "    ];",
        "",
        "    #[must_use]",
        "    #[allow(clippy::too_many_lines)]",
        "    pub const fn spec(self) -> Spec {",
        "        match self {",
    ]
    for name in PARTS:
        piece = first[name]
        kind = {"stone": "Stone", "roof": "Roof"}.get(piece["class"], "Timber")
        boxes = ", ".join(f"solid({vector(box['center'])}, {vector(box['size'])})" for box in piece["collisionProxies"])
        strength = STRENGTH.get(name.split("-")[0], 1.0)
        lines.append(
            f'            Self::{camel(name)} => Spec {{ name: "{name}", class: Class::{kind}, '
            f'boxes: const {{ &[{boxes}] }}, fill: {number(piece["fill"])}, strength: {number(strength)} }},'
        )
    lines += ["        }", "    }", "}", ""]
    rustfmt = subprocess.run(["rustfmt", "--edition", "2024"], input="\n".join(lines), capture_output=True, text=True, check=True)
    if "--check" in sys.argv[1:]:
        if TABLE.read_text() != rustfmt.stdout:
            sys.exit(f"{TABLE.relative_to(ROOT)} is not what the pinned kit says: run scripts/gen-parts.py")
        return
    TABLE.write_text(rustfmt.stdout)


main()
