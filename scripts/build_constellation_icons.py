#!/usr/bin/env python3
"""Build clean SVGs, tight-cropped small-size variants, PNGs, raw alpha masks,
distribution CREDITS.md, and Rust asset bindings from local Game-icons.net SVGs."""
from __future__ import annotations

import json
import os
import re
import subprocess
import tempfile
from pathlib import Path
from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
ASSET_DIR = ROOT / "game/assets/icons/constellation"
RAW_DIR = ASSET_DIR / "raw"
SVG_DIR = ASSET_DIR / "svg"
SMALL_DIR = ASSET_DIR / "small"
PNG64_DIR = ASSET_DIR / "png/64"
PNG24_DIR = ASSET_DIR / "png/24"
PNG16_DIR = ASSET_DIR / "png/16"
ALPHA48_DIR = ASSET_DIR / "alpha/48"
ALPHA20_DIR = ASSET_DIR / "alpha/20"
CREDITS_JSON = ASSET_DIR / "credits.json"
CREDITS_MD = ASSET_DIR / "CREDITS.md"
RUST_DATA = ROOT / "game/src/constellation_icons_data.rs"


def strip_background_and_recolor(raw_svg: str, fill_value: str) -> str:
    """Remove Game-icons solid 512x512 canvas background and apply monochrome fill."""
    text = raw_svg.strip()
    # Strip the full-canvas background path or rect used by Game-icons.net
    text = re.sub(r'<path[^>]*\bd="M0 0h512v512H0z"[^>]*/?>', "", text)
    text = re.sub(
        r'<rect[^>]*\bwidth="512"[^>]*\bheight="512"[^>]*/?>', "", text
    )
    # Recolor white foreground paths to fill_value (keep fill="none" untouched)
    text = re.sub(r'fill="#(?:fff|ffffff|FFF|FFFFFF)"', f'fill="{fill_value}"', text)
    # If a path has no fill attribute at all (rare), ensure svg root sets fill
    text = re.sub(
        r"<svg\b",
        f'<svg fill="{fill_value}"',
        text,
        count=1,
    )
    return text


def render_svg_to_image(svg_text: str, size: int) -> Image.Image:
    with tempfile.NamedTemporaryFile(suffix=".svg", mode="w", encoding="utf-8", delete=False) as tf:
        tf.write(svg_text)
        svg_path = tf.name
    png_path = svg_path + ".png"
    try:
        subprocess.run(
            ["rsvg-convert", "-w", str(size), "-h", str(size), svg_path, "-o", png_path],
            check=True,
        )
        im = Image.open(png_path).convert("RGBA")
        im.load()
        return im
    finally:
        for p in (svg_path, png_path):
            if os.path.exists(p):
                os.unlink(p)


def make_small_variant_svg(clean_svg: str, small_stroke: float, fill_value: str) -> str:
    """Derive a tightly cropped small-size variant directly from the same source SVG."""
    probe_svg = clean_svg.replace("currentColor", "#ffffff")
    im = render_svg_to_image(probe_svg, 512)
    alpha = im.getchannel("A")
    bbox = alpha.getbbox()
    if bbox is None:
        raise RuntimeError("Icon rendered empty alpha channel")
    x0, y0, x1, y1 = bbox
    w = x1 - x0
    h = y1 - y0
    side = max(w, h)
    # 3% margin on each side + room for any stroke reinforcement
    pad = max(side * 0.035, small_stroke * 0.75 + 4.0)
    box = side + 2.0 * pad
    cx = (x0 + x1) * 0.5
    cy = (y0 + y1) * 0.5
    vx = cx - box * 0.5
    vy = cy - box * 0.5
    vb = f"{vx:.1f} {vy:.1f} {box:.1f} {box:.1f}"
    out = re.sub(r'viewBox="[^"]+"', f'viewBox="{vb}"', clean_svg, count=1)
    if small_stroke > 0:
        out = re.sub(
            r"<svg\b",
            f'<svg stroke="{fill_value}" stroke-width="{small_stroke:g}" stroke-linejoin="round" stroke-linecap="round" paint-order="stroke fill"',
            out,
            count=1,
        )
    return out


def save_white_png(im: Image.Image, dest: Path) -> None:
    """Normalize RGB to pure white while preserving antialiased alpha for clean tinting."""
    a = im.getchannel("A")
    white = Image.new("L", im.size, 255)
    out = Image.merge("RGBA", (white, white, white, a))
    out.save(dest, optimize=True)


def save_alpha_raw(im: Image.Image, dest: Path) -> None:
    a = im.getchannel("A")
    dest.write_bytes(a.tobytes())


def generate_credits_md(manifest: dict) -> str:
    lines = [
        "# Constellation Icon Credits",
        "",
        manifest["license_notice"],
        "",
        "Each icon below is sourced individually from [Game-icons.net](https://game-icons.net/about.html).",
        "Original unmodified SVGs are stored in `raw/`; derived monochrome SVGs in `svg/`;",
        "small-size variants derived from the same sources in `small/`; and rasterized",
        "white-on-transparent PNGs / alpha masks in `png/` and `alpha/`.",
        "",
        "## Triggers and Abilities",
        "",
        "| Key | Kind | Name | Icon Title | Creator | License | Source | Changes |",
        "|---|---|---|---|---|---|---|---|",
    ]
    for icon in manifest["icons"]:
        src = f"[Game-icons.net]({icon['source_url']})"
        lic = f"[{icon['license']}]({icon['license_url']})"
        lines.append(
            f"| `{icon['key']}` | {icon['kind']} | {icon['name']} | "
            f"{icon['title']} | {icon['creator']} | {lic} | {src} | {icon['changes']} |"
        )
    lines.extend(
        [
            "",
            "## Attribution Summary (CC BY 3.0)",
            "",
        ]
    )
    for icon in manifest["icons"]:
        lines.append(
            f"- **{icon['name']}** (`{icon['key']}`): *{icon['title']}* by **{icon['creator']}** — "
            f"{icon['source_url']} — licensed under {icon['license']} ({icon['license_url']}). "
            f"Changes: {icon['changes']}"
        )
    lines.append("")
    return "\n".join(lines)


def generate_rust_data(manifest: dict) -> str:
    lines = [
        "// @generated by scripts/build_constellation_icons.py from game/assets/icons/constellation/credits.json",
        "// Do not edit by hand; rerun `python3 scripts/build_constellation_icons.py`.",
        "",
        "pub(crate) const CREDITS_JSON: &str =",
        '    include_str!("../assets/icons/constellation/credits.json");',
        "",
        "pub(crate) const LARGE_MASK_SIZE: usize = 48;",
        "pub(crate) const SMALL_MASK_SIZE: usize = 20;",
        "",
        "pub(crate) fn large_alpha_bytes(key: &str) -> Option<&'static [u8]> {",
        "    match key {",
    ]
    for icon in manifest["icons"]:
        k = icon["key"]
        lines.append(
            f'        "{k}" => Some(include_bytes!("../assets/icons/constellation/alpha/48/{k}.alpha")),'
        )
    lines.extend(
        [
            "        _ => None,",
            "    }",
            "}",
            "",
            "pub(crate) fn small_alpha_bytes(key: &str) -> Option<&'static [u8]> {",
            "    match key {",
        ]
    )
    for icon in manifest["icons"]:
        k = icon["key"]
        lines.append(
            f'        "{k}" => Some(include_bytes!("../assets/icons/constellation/alpha/20/{k}.alpha")),'
        )
    lines.extend(
        [
            "        _ => None,",
            "    }",
            "}",
            "",
        ]
    )
    return "\n".join(lines)


def main() -> None:
    for d in (SVG_DIR, SMALL_DIR, PNG64_DIR, PNG24_DIR, PNG16_DIR, ALPHA48_DIR, ALPHA20_DIR):
        d.mkdir(parents=True, exist_ok=True)

    manifest = json.loads(CREDITS_JSON.read_text(encoding="utf-8"))
    for icon in manifest["icons"]:
        k = icon["key"]
        raw_path = RAW_DIR / f"{k}.svg"
        if not raw_path.exists():
            raise FileNotFoundError(f"Missing raw SVG: {raw_path}")
        raw_svg = raw_path.read_text(encoding="utf-8")

        clean_svg = strip_background_and_recolor(raw_svg, "currentColor")
        (SVG_DIR / f"{k}.svg").write_text(clean_svg + "\n", encoding="utf-8")

        stroke = float(icon.get("small_stroke", 0))
        small_svg = make_small_variant_svg(clean_svg, stroke, "currentColor")
        (SMALL_DIR / f"{k}.svg").write_text(small_svg + "\n", encoding="utf-8")

        white_clean = clean_svg.replace("currentColor", "#ffffff")
        white_small = small_svg.replace("currentColor", "#ffffff")

        im64 = render_svg_to_image(white_clean, 64)
        im48 = render_svg_to_image(white_clean, 48)
        im24 = render_svg_to_image(white_small, 24)
        im20 = render_svg_to_image(white_small, 20)
        im16 = render_svg_to_image(white_small, 16)

        save_white_png(im64, PNG64_DIR / f"{k}.png")
        save_white_png(im24, PNG24_DIR / f"{k}.png")
        save_white_png(im16, PNG16_DIR / f"{k}.png")
        save_alpha_raw(im48, ALPHA48_DIR / f"{k}.alpha")
        save_alpha_raw(im20, ALPHA20_DIR / f"{k}.alpha")

        icon["assets"] = {
            "raw_svg": f"game/assets/icons/constellation/raw/{k}.svg",
            "svg": f"game/assets/icons/constellation/svg/{k}.svg",
            "small_svg": f"game/assets/icons/constellation/small/{k}.svg",
            "png_64": f"game/assets/icons/constellation/png/64/{k}.png",
            "png_24": f"game/assets/icons/constellation/png/24/{k}.png",
            "png_16": f"game/assets/icons/constellation/png/16/{k}.png",
            "alpha_48": f"game/assets/icons/constellation/alpha/48/{k}.alpha",
            "alpha_20": f"game/assets/icons/constellation/alpha/20/{k}.alpha",
        }

    CREDITS_JSON.write_text(
        json.dumps(manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    CREDITS_MD.write_text(generate_credits_md(manifest), encoding="utf-8")
    RUST_DATA.write_text(generate_rust_data(manifest), encoding="utf-8")
    print(f"Built {len(manifest['icons'])} constellation icons, credits, and Rust bindings.")


if __name__ == "__main__":
    main()
