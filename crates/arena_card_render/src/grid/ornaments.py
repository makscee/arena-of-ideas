"""Rebuild ornaments.png from the approved arena-battle-log.html with librsvg.
Run with the prototype path as the only argument. No browser or SVG runtime in-game.
"""
import hashlib
from pathlib import Path
import re
import subprocess
import sys

source = Path(sys.argv[1]).read_bytes()
assert hashlib.sha256(source).hexdigest() == "22d13bbc7f42e63fb1545d7c42fb686e81b19df4f7032a44127fea0a843127f1"
symbols = dict(re.findall(r'<symbol id="(\w+)"(.*?)</symbol>', source.decode(), re.S))


def use(name, x, y, w, h):
    # Inline the symbol viewport so librsvg respects nested leaf transforms.
    return f'<svg x="{x}" y="{y}" width="{w}" height="{h}"{symbols[name]}</svg>'


verso = use("verso", 0, 0, 640, 796)
verso = verso.replace('<use href="#leaf" x="14" y="14" width="64" height="64"/>',
                      use("leaf", 14, 14, 64, 64))
layers = [verso, use("leaf", 472, 796, 68, 68)]
for index, family in enumerate(("Solar", "Crimson", "Emerald", "Cobalt", "Violet")):
    y = 796 + 272 * index
    layers.extend([use("sig" + family, 0, y, 272, 272),
                   use("fl" + family, 272, y, 200, 96)])
svg = '<svg xmlns="http://www.w3.org/2000/svg" width="640" height="2156" color="white">' + ''.join(layers) + '</svg>'
subprocess.run(["rsvg-convert", "-o", Path(__file__).with_suffix(".png")],
               input=svg.encode(), check=True)
