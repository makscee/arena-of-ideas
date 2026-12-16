"""Check 960x600 Visual lab screenshots (Right), PNG or PPM, with Pillow.

On Right, select all and paste Tile(136,82). Capture flat. Choose Tile → Add →
Diamond → Use. Choose Diamond → Wrap → Glow → Use. Capture mixed. Choose
Tile → Remove. Capture alone. Undo, wrap the diamond in Turn (30°), and
repeat the last two captures. Run for each angle with Pillow installed:
python3 game/tests/glow.py alone.png mixed.png flat.png
"""
import sys

from PIL import Image, ImageChops


def check(alone, mixed, flat):
    assert alone.size == mixed.size == flat.size
    scale = alone.width / 960
    assert alone.height == 600 * scale
    radius = 536 / 7.4
    cx = 268 + 2.15 * radius
    cy = 600 * 0.445

    def pixel(x, y):
        return round((cx - radius * x) * scale), round((cy - radius * y) * scale)

    # From the first clear pixel off the tile to the diamond's bright edge.
    start, y = pixel(0.71, 0)
    end, _ = pixel(0.96, 0)
    line = [(x, y) for x in range(start, end - 1, -1)]
    reference = [max(alone.getpixel(p)) for p in line]
    actual = [max(mixed.getpixel(p)) for p in line]
    print("Gap, alone and mixed:", reference, actual)
    assert min(reference) > 5 and max(reference) > 100, "missing reference glow"
    difference = ImageChops.difference(alone, mixed)
    assert all(max(difference.getpixel(p)) <= 2 for p in line), "clipped glow"
    interior = (*pixel(0.65, 0.38), *pixel(-0.65, -0.38))
    assert max(flat.getpixel(pixel(0, 0))) > 100, "missing flat tile"
    assert not ImageChops.difference(flat, mixed).crop(interior).getbbox(), "tinted tile"


if __name__ == "__main__":
    check(*(Image.open(path).convert("RGB") for path in sys.argv[1:]))
