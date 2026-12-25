#!/usr/bin/env python3
"""Cuts the Symbols-*.ttf fallback fonts out of the Noto fonts.

Usage: symbols.py <folder with the Noto fonts> <NotoEmoji.ttf> <egui's fonts folder>

Each file holds only what the text fonts and the files before it lack. Needs fontTools.
"""
import sys
from pathlib import Path

from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

noto, emoji, egui = map(Path, sys.argv[1:])
here = Path(__file__).parent

TEXT = [
    (0x02B0, 0x036F), (0x0370, 0x03FF), (0x1D00, 0x1DBF), (0x1E00, 0x1EFF),
    (0x2000, 0x23FF), (0x2460, 0x2BFF), (0x1D400, 0x1D7FF), (0x1F100, 0x1F1FF),
    (0x1F780, 0x1F7DF),
]
EMOJI = [(0x1F300, 0x1F64F), (0x1F680, 0x1F6FF), (0x1F7E0, 0x1F7EB), (0x1F900, 0x1FAFF), (0x2600, 0x27BF)]

have = set(TTFont(here / "Inter.ttf").getBestCmap())
for font in egui.glob("*.ttf"):
    if "Hack" not in font.name:
        have |= set(TTFont(font).getBestCmap())

for name, source, blocks in [
    ("Math", noto / "NotoSansMath-Regular.ttf", TEXT),
    ("Letters", noto / "NotoSans-Regular.ttf", TEXT),
    ("Shapes", noto / "NotoSansSymbols2-Regular.ttf", TEXT),
    ("Signs", noto / "NotoSansSymbols-Regular.ttf", TEXT),
    ("Emoji", emoji, EMOJI),
]:
    font = TTFont(source)
    if "fvar" in font:
        font = instantiateVariableFont(font, {"wght": 400})
    wanted = {c for a, b in blocks for c in range(a, b + 1)} & set(font.getBestCmap()) - have
    options = Options(layout_features=[], hinting=False, notdef_outline=True, name_IDs=[0, 1, 2, 13, 14])
    options.drop_tables += ["MATH", "STAT"]
    subsetter = Subsetter(options)
    subsetter.populate(unicodes=wanted)
    subsetter.subset(font)
    font.save(here / f"Symbols-{name}.ttf")
    have |= wanted
    print(name, len(wanted), (here / f"Symbols-{name}.ttf").stat().st_size)
