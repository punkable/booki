"""The letters of Booki, from Inter (SIL Open Font License 1.1).

Four cuts with the alphabets of its five languages and the rest of Europe, so
they weigh little. Any other alphabet is written by Windows with its own.

    pip install fonttools && python3 tools/fonts/make.py
"""
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

ROOT = Path(__file__).resolve().parents[2]
FROM = ROOT / "tools/presentation/fonts/Inter.ttf"
TO = ROOT / "app/assets/fonts"
LETTERS = [
    *range(0x20, 0x7F), *range(0xA0, 0x180), 0x1E9E, *range(0x2010, 0x2023), 0x2026, 0x2030,
    0x2032, 0x2033, 0x2039, 0x203A, 0x2044, 0x20AC, 0x20BF, 0x2122, *range(0x2190, 0x219A),
    0x2212, 0x2215, 0x2248, 0x2260, 0x2264, 0x2265, 0x2022, 0x25CF,
]
# Its family, its weight and its optical size.
CUTS = {
    "text-400": ("Booki Text", 400, 14),
    "text-500": ("Booki Text", 500, 14),
    "text-600": ("Booki Text", 600, 14),
    "display-600": ("Booki Display", 600, 32),
}

for file, (family, weight, size) in CUTS.items():
    font = TTFont(FROM)
    axes = {axis.axisTag for axis in font["fvar"].axes}
    wanted = {"wght": weight, "opsz": size}
    font = instancer.instantiateVariableFont(font, {k: v for k, v in wanted.items() if k in axes})
    options = subset.Options()
    options.layout_features = ["kern", "mark", "mkmk", "ccmp", "locl", "calt", "tnum", "case"]
    options.hinting = False
    options.name_IDs = [0, 1, 2, 3, 4, 5, 6, 13, 14]
    options.notdef_outline = True
    cut = subset.Subsetter(options)
    cut.populate(unicodes=LETTERS)
    cut.subset(font)
    style = {400: "Regular", 500: "Medium", 600: "SemiBold"}[weight]
    for record in list(font["name"].names):
        if record.nameID in (16, 17, 21, 22, 25):
            font["name"].removeNames(nameID=record.nameID)
    said = {1: family, 2: "Regular", 3: f"{family} {style}", 4: f"{family} {style}",
            6: f"{family.replace(' ', '')}-{style}", 16: family, 17: style}
    for which, text in said.items():
        font["name"].setName(text, which, 3, 1, 0x409)
    font["OS/2"].usWeightClass = weight
    path = TO / f"{file}.ttf"
    font.save(path)
    print(path.name, path.stat().st_size // 1024, "KB", len(font.getGlyphOrder()), "glyphs", sorted(axes))
