#!/usr/bin/env python3
"""Check the approved roster and export a self-contained Blackletter proof."""
import argparse
import base64
import collections
import io
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

from PIL import Image, ImageDraw, ImageFont

RAMPS = dict(Solar="gilded_ash", Crimson="blood_wire", Violet="abyssal_zine",
             Emerald="phosphor", Cobalt="cobalt_optic")
CRATE = Path("crates/arena_card_render")
# Blackletter verification merge, for checkouts predating the UI landing on main.
BLACKLETTER = "ecc6d2aac03595ada447911b045b54c8976f5800"


def roster():
    sheet = json.loads(Path("balance/cards.json").read_text())
    records = json.loads(Path("art/portraits.json").read_text())
    recipes = json.loads(Path("assets/cards/forge_recipes.json").read_text())["cards"]
    assert len(records) == len(sheet["cards"]) == 50
    assert collections.Counter(r["color"] for r in records) == dict.fromkeys(RAMPS, 10)
    for field in ("number", "id", "url", "source"):
        assert len({r[field] for r in records}) == 50, f"duplicate {field}"
    scans = set()
    for r, card in zip(records, sheet["cards"]):
        assert r["number"] == card["number"] and r["color"] == card["color"], r
        assert r["id"] == card["name"].lower().replace(" ", "_"), r
        assert r["rights"] in ("CC0", "Public domain") and r["url"].startswith("https://"), r
        scan = Path(f"art/refs/roster/{r['id']}.jpg").read_bytes()
        assert scan not in scans, r
        scans.add(scan)
        r.update(card)
    token = sheet["tokens"][0]
    assert token["name"] == "Skeleton"
    records.append(dict(id="skeleton", name=token["name"], base=token["text"], tier="T",
                        color="Violet", method="Legacy token", source="Original scan unrecorded",
                        edit="Existing Forge plate", rights="Legacy"))
    inks = set()
    for r in records:
        key = r["id"]
        chain = recipes[key]
        path = f"plates/{key}.png"
        assert chain["subject"]["scene_plate"] and chain["subject"]["plate_path"] == path, key
        assert chain["grade"]["ramp"] == RAMPS[r["color"]], key
        assert not chain["grade"].get("secondary_ramp"), key
        with Image.open(Path("assets") / path) as plate:
            assert plate.size == (516, 332) and plate.mode == "RGBA", key
            assert all(lo < hi for lo, hi in plate.getextrema()), key
            ink = plate.getchannel("R").tobytes()
            assert ink not in inks, key
            inks.add(ink)
    return records


def faces(records):
    for r in records:
        key, color = r["id"], r["color"].lower()
        seed = 17
        for byte in key.encode():
            seed = (seed * 31 + byte) % (1 << 64)
        for variant in ("base", "golden"):
            if variant not in r:
                continue
            golden = variant == "golden"
            yield dict(id=key, name=r["name"], tier=r["tier"], color=color,
                       copies=3 if golden else 1, golden=golden, warded=False, sealed=False,
                       is_shop_card=r["tier"] != "T", seed_offset=len(key) * 1.37,
                       print_seed=seed, author="3×3 Chain Grid",
                       idea=[dict(t=r[variant], style="plain", color=color)])


def render(records, tmp):
    (tmp / "faces.json").write_text(json.dumps(list(faces(records))))
    # Isolate the small renderer from the game's Bevy build and keep the checkout intact.
    paths = [str(CRATE), "assets/fonts", "assets/ui_tokens.json", "Cargo.lock"]
    if (CRATE / "src/grid/print.rs").exists():
        for path in map(Path, paths):
            (tmp / path).parent.mkdir(parents=True, exist_ok=True)
            (shutil.copytree if path.is_dir() else shutil.copyfile)(path, tmp / path)
    else:
        archive = subprocess.check_output(["git", "archive", BLACKLETTER, *paths])
        subprocess.run(["tar", "-xf", "-", "-C", tmp], input=archive, check=True)
        example = CRATE / "examples/portrait_gallery.rs"
        (tmp / example).parent.mkdir(exist_ok=True)
        shutil.copyfile(example, tmp / example)
    shutil.copyfile(tmp / "Cargo.lock", tmp / CRATE / "Cargo.lock")
    subprocess.run(["cargo", "run", "--release", "--manifest-path", tmp / CRATE / "Cargo.toml",
                    "--example", "portrait_gallery", "--", tmp], check=True)


def contact(records, tmp, out):
    # Two rows of five per color so the ink can be judged at 152 px, even on a laptop.
    ink = ["#f1bd76", "#fb7d75", "#d497f4", "#81e399", "#8dbfff"]
    image = Image.new("RGB", (840, 2200), "#0e1016")
    draw = ImageDraw.Draw(image)
    font = ImageFont.truetype("assets/fonts/PTSerif-Bold.ttf", 22)
    for i, color in enumerate(RAMPS):
        draw.text((20, i * 440 + 7), color, font=font, fill=ink[i])
        group = [r for r in records[:50] if r["color"] == color]
        for j, r in enumerate(group):
            with Image.open(tmp / f"{r['id']}-base.png") as face:
                face.thumbnail((152, 190), Image.Resampling.LANCZOS)
                image.paste(face, (20 + j % 5 * 162, i * 440 + 44 + j // 5 * 196), face)
    image.save(out / "contact.jpg", quality=94, subsampling=0)


def jpeg(image):
    buf = io.BytesIO()
    image.save(buf, "JPEG", quality=84, optimize=True)
    return "data:image/jpeg;base64," + base64.b64encode(buf.getvalue()).decode()


def export(records, tmp, out):
    contact(records, tmp, out)
    for r in records:
        key = r["id"]
        images = {}
        for variant in ("base", "golden"):
            if variant not in r:
                continue
            with Image.open(tmp / f"{key}-{variant}.png") as face:
                bg = Image.new("RGB", face.size, "#0e1016")
                bg.paste(face, mask=face.getchannel("A"))
                bg.thumbnail((390, 486), Image.Resampling.LANCZOS)
                images[variant] = jpeg(bg)
        with Image.open(f"assets/plates/{key}.png") as plate:
            images["plate"] = jpeg(plate.getchannel("R"))
        if "url" in r:
            scan = Path(f"art/refs/roster/{key}.jpg").read_bytes()
            images["scan"] = "data:image/jpeg;base64," + base64.b64encode(scan).decode()
        r["images"] = images
    backs = {}
    for color in RAMPS:
        with Image.open(tmp / f"{color.lower()}-back.png") as face:
            backs[color] = jpeg(face.convert("RGB"))
    data = json.dumps(dict(records=records, backs=backs), ensure_ascii=False).replace("<", r"\u003c")
    html = Path(__file__).with_suffix(".html").read_text()
    html = html.replace("/*DATA*/", data)
    (out / "arena-portraits.html").write_text(html)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as work:
        cards = roster()
        render(cards, Path(work))
        export(cards, Path(work), args.output)
        print("Verified 50 unique scenes, 50 Golden pairs, Skeleton and 5 backs.")
        print(args.output / "arena-portraits.html")
