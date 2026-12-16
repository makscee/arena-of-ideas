"""Run with Pillow on 960×600 Visual lab screenshots, PNG or PPM.

Pause the opening pair. Capture base, then Sparks → Wrap. Capture each
candidate (mint, gold, coral, white, rgb for Color, rose). Use Coral and
capture applied. Undo and capture restored. Supply those nine paths in order.
"""
import io
import math
import sys

from PIL import Image, ImageChops, ImageCms


def srgb(path):
    frame = Image.open(path)
    profile = frame.info.get("icc_profile")
    rgb = frame.convert("RGB")
    if profile:
        # A browser screenshot may use the display's wide-gamut profile.
        src = ImageCms.ImageCmsProfile(io.BytesIO(profile))
        return ImageCms.profileToProfile(rgb, src, ImageCms.createProfile("sRGB"))
    return rgb


def check(frames):
    base, *previews, applied, restored = frames
    scale = base.width / 960
    assert all(im.size == (base.width, 600 * scale) for im in frames)
    radius = scale * 536 / 7.4
    x, y = 268 * scale - 2.15 * radius, 267 * scale

    def left(im):
        return im.crop((0, int(y - 1.4 * radius), round(255 * scale), int(y + 1.4 * radius)))

    def matches(pixel, rgb):
        return max(abs(a - b) for a, b in zip(pixel, rgb)) <= 2

    colors = [(89, 229, 206), (255, 211, 106), (255, 128, 98),
              (255, 255, 255), (89, 231, 218), (255, 70, 134)]
    assert len(previews) == len(colors)
    for im, color in zip(previews, colors):
        sectors = set()
        halo = 0
        for i in range(round(222 * scale)):
            for j in range(int(y - 1.25 * radius), int(y + 1.25 * radius)):
                dx, dy = i + .5 - x, j + .5 - y
                distance = math.hypot(dx, dy) / radius
                pixel = im.getpixel((i, j))
                if 1.04 < distance < 1.22 and matches(pixel, color):
                    sectors.add(int((math.atan2(dy, dx) / math.tau % 1) * 9))
                if .25 < distance < .52 and matches(pixel, colors[2]):
                    halo += 1
        assert len(sectors) == 9, (color, sectors)
        assert halo > 40, (color, halo)
    assert not ImageChops.difference(left(previews[2]), left(applied)).getbbox()
    assert not ImageChops.difference(left(base), left(restored)).getbbox()
    print("All nine sparks, six paints, coral halo, commit and undo passed")


if __name__ == "__main__":
    check([srgb(path) for path in sys.argv[1:]])
