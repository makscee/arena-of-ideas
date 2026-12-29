"""Print trial abbreviations with the game's own typeface. No new emblem art."""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[4]
# The same glyphs appear in the tiny shop tiles, battle chips and gallery.
LABELS = {
    "athorns": "Th",
    "arob": "R",
    "asiphon": "Si",
    "ablessing": "B+",
    "agrow": "G+",
    "tanydeath": "AD",
    "tarob": "R",
}


def render(word):
    def font(n):
        return ImageFont.truetype(str(ROOT / "game/assets/fonts/SometypeMono-Bold.ttf"), n)

    img = Image.new("L", (128, 128))
    draw = ImageDraw.Draw(img)
    for n in range(160, 20, -1):
        f = font(n)
        l, t, r, b = draw.textbbox((0, 0), word, font=f, stroke_width=2)
        if max(r - l, b - t) <= 116:
            break
    draw.text(((128 - r - l) // 2, (128 - b - t) // 2), word, font=f, fill=255, stroke_width=2)
    return img.tobytes()


if __name__ == "__main__":
    for key, label in LABELS.items():
        (ROOT / f"game/src/alchemy/icons/{key}.alpha").write_bytes(render(label))
