"""Rebuild the chain portraits from the source ledger. See art/PHOSPHOR.md."""

from pathlib import Path
import numpy as np
from PIL import Image, ImageFilter
import re

ramp = {
    "Solar": "AF582C FFCF76 FFF5CC",
    "Crimson": "A31D48 FF7769 FFDEAC",
    "Emerald": "137169 73EDB0 D8FFBC",
    "Cobalt": "3643A5 78BCFF D4F4FF",
    "Violet": "7238AD E5A1FF FFDBF5",
}
families = {
    r[3].replace(" ", ""): r[2].strip()
    for r in (
        s.split("|")
        for s in Path("balance/pool/cards.md").read_text().splitlines()
        if re.match(r"^\| [1-4] ", s)
    )
}
bayer = np.array([[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]])


def print_image(src, x, y, width, power, family):
    W, H = src.size
    w = min(round(W * width / 100), round(H * 194 / 124))
    h = round(w * 124 / 194)
    l = max(0, min(W - w, round(W * x / 100 - w / 2)))
    t = max(0, min(H - h, round(H * y / 100 - h / 2)))
    rgb = src.crop((l, t, l + w, t + h)).resize((148, 95), Image.Resampling.LANCZOS)
    Y = np.asarray(rgb) @ [0.25, 0.65, 0.1]
    if power < 0:
        Y = 255 - Y
    L, U = np.percentile(Y, [9, 98.2])
    z = np.pad(Y, 2, mode="edge")
    b = (z[2:-2, :-4] + z[2:-2, 4:] + z[4:, 2:-2] + z[:-4, 2:-2]) / 4
    q = np.maximum(0, (Y - L + 0.48 * (Y - b)) / max(1, U - L))
    cells = np.tile(bayer, (24, 37))[:95]
    index = np.minimum(3, np.floor(3 * q ** abs(power) + (cells + 0.5) / 16)).astype(
        int
    )
    palette = np.array(
        [list(bytes.fromhex(c)) for c in ("090911 " + ramp[family]).split()],
        dtype=np.uint8,
    )
    a = Image.fromarray(palette[index]).resize((194, 124), Image.Resampling.NEAREST)
    blur = np.asarray(a.filter(ImageFilter.GaussianBlur(4))) / 255
    glow = 255 - (255 - np.asarray(a)) * (1 - 0.28 * blur)
    glow[::3] = glow[::3] * 0.87 + np.array([6, 6, 11]) * 0.13
    return Image.fromarray(np.rint(glow).astype("uint8"))


def main():
    ledger = Path("art/SOURCES.md").read_text().split("## Phosphor Open ·")[1]
    rows = re.findall(r"^\| `(\w+)` \| .*? \| .*? \| ([.\d -]+) \|$", ledger, re.M)
    assert len(rows) == len(families) and dict(rows).keys() == families.keys()
    for name, crop in rows:
        with Image.open(f"art/refs/chains/{name}.jpg") as src:
            image = print_image(src, *map(float, crop.split()), families[name])
            image.save(f"assets/chains/{name}.png", optimize=True)


if __name__ == "__main__":
    main()
