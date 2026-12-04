#!/usr/bin/env python3
"""Convert a stark chiaroscuro concept image on a dark background into a
Portrait Forge v2 2.5D relief plate PNG (`assets/plates/<card>.png`).

Channel contract (decoded by `arena_card_render::forge::ForgeReliefPlate`):
  Cutout mode (`--mode cutout`, `scene_plate: false`):
    R = surface normal X  (0..255 -> -1..+1)
    G = surface normal Y  (0..255 -> -1..+1)
    B = relief depth      (0..255 ->  0..1)
    A = silhouette mask & cavity AO (< 12 = background, >= 12 = subject)
  Full-scene mode (`--mode scene`, `scene_plate: true`):
    R = scene luminance   (0..255 ->  0..1)
    G = relief normal X   (0..255 -> -1..+1)
    B = relief normal Y   (0..255 -> -1..+1)
    A = 2.5D parallax depth (0 = far sky/void, 255 = near foreground figure)

Usage:
  python3 scripts/img_to_plate.py concept.jpg assets/plates/knight.png --mode scene
  python3 scripts/img_to_plate.py concept.jpg assets/plates/knight.png --mode scene --sat-dip 0.45
  python3 scripts/img_to_plate.py concept.jpg assets/plates/bust.png --mode cutout
"""

import argparse
from collections import deque
from pathlib import Path
import numpy as np
from PIL import Image, ImageFilter


def box_blur(arr: np.ndarray, radius: int) -> np.ndarray:
    """Fast separable Gaussian-like blur via Pillow on float [0,1] arrays."""
    if radius <= 0:
        return arr
    im = Image.fromarray(np.clip(arr * 255.0, 0, 255).astype(np.uint8), mode="L")
    im = im.filter(ImageFilter.GaussianBlur(radius=radius))
    return np.asarray(im, dtype=np.float32) / 255.0


def border_flood_background(lum: np.ndarray, thresh: float) -> np.ndarray:
    """Flood-fill dark pixels connected to image borders."""
    h, w = lum.shape
    dark = lum < thresh
    bg = np.zeros((h, w), dtype=bool)
    q: deque[tuple[int, int]] = deque()

    for x in range(w):
        if dark[0, x] and not bg[0, x]:
            bg[0, x] = True
            q.append((0, x))
        if dark[h - 1, x] and not bg[h - 1, x]:
            bg[h - 1, x] = True
            q.append((h - 1, x))
    for y in range(h):
        if dark[y, 0] and not bg[y, 0]:
            bg[y, 0] = True
            q.append((y, 0))
        if dark[y, w - 1] and not bg[y, w - 1]:
            bg[y, w - 1] = True
            q.append((y, w - 1))

    while q:
        y, x = q.popleft()
        if y > 0 and dark[y - 1, x] and not bg[y - 1, x]:
            bg[y - 1, x] = True
            q.append((y - 1, x))
        if y + 1 < h and dark[y + 1, x] and not bg[y + 1, x]:
            bg[y + 1, x] = True
            q.append((y + 1, x))
        if x > 0 and dark[y, x - 1] and not bg[y, x - 1]:
            bg[y, x - 1] = True
            q.append((y, x - 1))
        if x + 1 < w and dark[y, x + 1] and not bg[y, x + 1]:
            bg[y, x + 1] = True
            q.append((y, x + 1))

    return ~bg


def seal_silhouette(lum: np.ndarray, thresh: float, close_radius: int = 11) -> np.ndarray:
    """Build a solid subject silhouette mask from chiaroscuro art on pitch black.
    Uses a tight black threshold + morphological close before border flood-fill so
    deep interior shadows (neck, armpits, dark torso folds) stay solid foreground
    and don't let the Forge World backdrop bleed through the figure."""
    lit = (lum >= thresh).astype(np.uint8) * 255
    im = Image.fromarray(lit, mode="L")
    # Morphological close: dilate to bridge dark interior crevices, then erode back
    k = close_radius * 2 + 1
    closed = im.filter(ImageFilter.MaxFilter(k)).filter(ImageFilter.MinFilter(k))
    closed_arr = np.asarray(closed, dtype=np.float32) / 255.0
    # Flood-fill outside the closed silhouette so enclosed interior cavities stay solid
    fg = border_flood_background(closed_arr, 0.5)
    # Always include any pixel above threshold in case erosion trimmed a thin spire/blade
    fg = fg | (lum >= thresh)
    return fg


def approx_inside_distance(mask: np.ndarray, steps: int = 28) -> np.ndarray:
    """Smooth normalized distance-from-edge pillow inside the silhouette."""
    m = mask.astype(np.float32)
    acc = np.zeros_like(m)
    cur = m
    for r in (2, 5, 10, 18, steps):
        cur = box_blur(cur, r) * m
        acc += cur
    mx = float(acc.max())
    if mx > 1e-5:
        acc /= mx
    return np.power(np.clip(acc, 0.0, 1.0), 0.65)


def image_to_plate(
    in_path: Path,
    out_path: Path,
    width: int = 516,
    height: int = 332,
    bg_thresh: float = 6.0,
    relief: float = 2.6,
) -> None:
    src = Image.open(in_path).convert("RGBA")
    # Letterbox/fit onto pure black 516x332 canvas preserving aspect ratio
    canvas = Image.new("RGBA", (width, height), (0, 0, 0, 255))
    scale = min(width / src.width, height / src.height)
    nw = max(1, int(round(src.width * scale)))
    nh = max(1, int(round(src.height * scale)))
    resized = src.resize((nw, nh), Image.Resampling.LANCZOS)
    ox = (width - nw) // 2
    oy = (height - nh) // 2
    canvas.paste(resized, (ox, oy), resized)

    arr = np.asarray(canvas, dtype=np.float32) / 255.0
    rgb = arr[:, :, :3]
    alpha_in = arr[:, :, 3]
    lum = (0.299 * rgb[:, :, 0] + 0.587 * rgb[:, :, 1] + 0.114 * rgb[:, :, 2]) * alpha_in

    # If the source already has real transparency, honor it; otherwise seal & flood-fill black
    if float(alpha_in.min()) < 0.25:
        fg = alpha_in > 0.15
    else:
        fg = seal_silhouette(lum, bg_thresh / 255.0)

    # Multi-scale sculptural heightfield: silhouette pillow + smoothed form relief + micro detail
    pillow = approx_inside_distance(fg)
    macro = box_blur(lum, 9)
    mid = box_blur(lum, 3)
    fine = box_blur(lum, 1)

    height_f = fg.astype(np.float32) * (
        0.46 * pillow + 0.24 * macro + 0.18 * mid + 0.12 * fine
    )
    h_max = float(height_f.max())
    if h_max > 1e-5:
        height_f /= h_max

    # Compute smooth normals from relief heightfield gradient
    dy, dx = np.gradient(height_f)
    nx = -dx * relief * 18.0
    ny = dy * relief * 18.0  # Forge Y-up normal convention
    nz = np.ones_like(nx)
    nlen = np.sqrt(nx * nx + ny * ny + nz * nz) + 1e-6
    nx /= nlen
    ny /= nlen
    nz /= nlen

    # Cavity AO packed into alpha channel: preserves dark carvings while lighting responds cleanly
    ao = np.clip(0.32 + 0.68 * (0.58 * np.power(np.clip(lum, 0.0, 1.0), 0.70) + 0.42 * pillow), 0.08, 1.0)
    a_chan = np.where(fg, np.clip(ao * 255.0, 16.0, 255.0), 0.0)

    out = np.zeros((height, width, 4), dtype=np.uint8)
    out[:, :, 0] = np.clip((nx * 0.5 + 0.5) * 255.0, 0, 255).astype(np.uint8)
    out[:, :, 1] = np.clip((ny * 0.5 + 0.5) * 255.0, 0, 255).astype(np.uint8)
    out[:, :, 2] = np.clip(height_f * 255.0, 0, 255).astype(np.uint8)
    out[:, :, 3] = a_chan.astype(np.uint8)

    out_path.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray(out, mode="RGBA").save(out_path)
    fg_pct = 100.0 * float(fg.mean())
    print(f"Wrote {out_path} ({width}x{height}, subject coverage {fg_pct:.1f}%)")


def image_to_scene_plate(
    in_path: Path,
    out_path: Path,
    width: int = 516,
    height: int = 332,
    relief: float = 2.2,
    sat_dip: float = 0.0,
    depth_map: Path | None = None,
) -> None:
    """Convert a full atmospheric dark-fantasy composition into a full-scene 2.5D plate
    (R=scene_lum, G=nx, B=ny, A=parallax_depth) for Portrait Forge v2 (`scene_plate: true`).
    Pass `--depth-map <png>` (e.g. from Depth Anything V2) for true semantic 3D diorama parallax."""
    src = Image.open(in_path).convert("RGB")
    # Center-crop to exact target aspect ratio so full-bleed compositions never letterbox
    tar = width / float(height)
    sar = src.width / float(src.height)
    if sar > tar:
        nw = max(1, int(round(src.height * tar)))
        left = (src.width - nw) // 2
        src = src.crop((left, 0, left + nw, src.height))
    else:
        nh = max(1, int(round(src.width / tar)))
        top = (src.height - nh) // 2
        src = src.crop((0, top, src.width, top + nh))
    resized = src.resize((width, height), Image.Resampling.LANCZOS)

    arr = np.asarray(resized, dtype=np.float32) / 255.0
    lum = 0.299 * arr[:, :, 0] + 0.587 * arr[:, :, 1] + 0.114 * arr[:, :, 2]
    if sat_dip > 0.0:
        sat = np.max(arr, axis=2) - np.min(arr, axis=2)
        lum = np.clip(lum - np.clip((sat - 0.14) * sat_dip, 0.0, 0.16), 0.0, 1.0)

    macro = box_blur(lum, 8)
    mid = box_blur(lum, 3)
    fine = box_blur(lum, 1)
    lum_relief = 0.45 * macro + 0.35 * mid + 0.20 * fine

    if depth_map is not None and depth_map.is_file():
        d_src = Image.open(depth_map).convert("L").resize((width, height), Image.Resampling.LANCZOS)
        depth = np.asarray(d_src, dtype=np.float32) / 255.0
        # Slight smoothing preserves sharp figure silhouettes while avoiding jagged 1px stairsteps
        depth_n = box_blur(depth, 2)
        relief_h = 0.68 * depth_n + 0.32 * lum_relief
    else:
        dy0, dx0 = np.gradient(lum_relief)
        yy, xx = np.mgrid[0:height, 0:width].astype(np.float32)
        y_grad = yy / max(height - 1, 1)
        center_w = np.exp(-(((xx / width - 0.5) / 0.34) ** 2 + ((yy / height - 0.56) / 0.42) ** 2))
        edge_density = box_blur(np.clip(np.hypot(dx0, dy0) * 10.0, 0.0, 1.0), 14)
        depth = box_blur(
            np.clip(0.18 + 0.42 * y_grad + 0.26 * center_w + 0.24 * edge_density, 0.05, 1.0), 10
        )
        relief_h = lum_relief

    # Smooth multi-scale relief normals for interactive Lamp Orb + tilt specular sweep
    dy, dx = np.gradient(relief_h)
    nx = -dx * relief * 18.0
    ny = dy * relief * 18.0
    nz = np.ones_like(nx)
    nlen = np.sqrt(nx * nx + ny * ny + nz * nz) + 1e-6
    nx /= nlen
    ny /= nlen

    out = np.zeros((height, width, 4), dtype=np.uint8)
    out[:, :, 0] = np.clip(lum * 255.0, 0, 255).astype(np.uint8)
    out[:, :, 1] = np.clip((nx * 0.5 + 0.5) * 255.0, 0, 255).astype(np.uint8)
    out[:, :, 2] = np.clip((ny * 0.5 + 0.5) * 255.0, 0, 255).astype(np.uint8)
    out[:, :, 3] = np.clip(depth * 255.0, 1, 255).astype(np.uint8)

    out_path.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray(out, mode="RGBA").save(out_path, optimize=True)
    src_tag = "neural depth" if depth_map else "heuristic depth"
    print(f"Wrote scene plate {out_path} ({width}x{height}, {src_tag}, mean lum {float(lum.mean()):.2f})")


def image_to_fg_cutout_plate(
    in_path: Path,
    out_path: Path,
    width: int = 516,
    height: int = 332,
    relief: float = 2.6,
    sat_dip: float = 0.0,
    depth_map: Path | None = None,
) -> None:
    """Convert an RGBA foreground cutout into a 2-layer diorama foreground plate
    (R=fg_lum, G=nx, B=ny, A=smooth_alpha) for Portrait Forge v2 (`fg_cutout: true`)."""
    src = Image.open(in_path).convert("RGBA")
    if src.size != (width, height):
        tar = width / float(height)
        sar = src.width / float(src.height)
        if sar > tar:
            nw = max(1, int(round(src.height * tar)))
            left = (src.width - nw) // 2
            src = src.crop((left, 0, left + nw, src.height))
        else:
            nh = max(1, int(round(src.width / tar)))
            top = (src.height - nh) // 2
            src = src.crop((0, top, src.width, top + nh))
        src = src.resize((width, height), Image.Resampling.LANCZOS)

    arr = np.asarray(src, dtype=np.float32) / 255.0
    rgb = arr[:, :, :3]
    alpha = arr[:, :, 3]
    lum = 0.299 * rgb[:, :, 0] + 0.587 * rgb[:, :, 1] + 0.114 * rgb[:, :, 2]
    if sat_dip > 0.0:
        sat = np.max(rgb, axis=2) - np.min(rgb, axis=2)
        lum = np.clip(lum - np.clip((sat - 0.14) * sat_dip, 0.0, 0.16), 0.0, 1.0)

    fg_bool = alpha > 0.12
    pillow = approx_inside_distance(fg_bool)
    macro = box_blur(lum, 7)
    mid = box_blur(lum, 3)
    fine = box_blur(lum, 1)
    lum_relief = 0.45 * macro + 0.35 * mid + 0.20 * fine

    if depth_map is not None and depth_map.is_file():
        d_src = Image.open(depth_map).convert("L").resize((width, height), Image.Resampling.LANCZOS)
        depth = np.asarray(d_src, dtype=np.float32) / 255.0
        relief_h = fg_bool.astype(np.float32) * (0.42 * pillow + 0.36 * box_blur(depth, 2) + 0.22 * lum_relief)
    else:
        relief_h = fg_bool.astype(np.float32) * (0.48 * pillow + 0.52 * lum_relief)

    dy, dx = np.gradient(relief_h)
    nx = -dx * relief * 18.0
    ny = dy * relief * 18.0
    nz = np.ones_like(nx)
    nlen = np.sqrt(nx * nx + ny * ny + nz * nz) + 1e-6
    nx /= nlen
    ny /= nlen

    out = np.zeros((height, width, 4), dtype=np.uint8)
    out[:, :, 0] = np.clip(lum * 255.0, 0, 255).astype(np.uint8)
    out[:, :, 1] = np.clip((nx * 0.5 + 0.5) * 255.0, 0, 255).astype(np.uint8)
    out[:, :, 2] = np.clip((ny * 0.5 + 0.5) * 255.0, 0, 255).astype(np.uint8)
    out[:, :, 3] = np.clip(alpha * 255.0, 0, 255).astype(np.uint8)

    out_path.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray(out, mode="RGBA").save(out_path, optimize=True)
    print(f"Wrote fg cutout plate {out_path} ({width}x{height}, coverage {100.0*float(fg_bool.mean()):.1f}%)")


def main() -> None:
    ap = argparse.ArgumentParser(description="Convert concept art image into Forge 2.5D relief plate PNG")
    ap.add_argument("input", type=Path, help="Input concept image (PNG/JPG/WebP)")
    ap.add_argument("output", type=Path, help="Output plate PNG path (e.g. assets/plates/knight.png)")
    ap.add_argument("--mode", choices=("cutout", "scene", "fg"), default="cutout", help="Plate packing mode")
    ap.add_argument("--width", type=int, default=516)
    ap.add_argument("--height", type=int, default=332)
    ap.add_argument("--bg-thresh", type=float, default=6.0, help="Border flood-fill black threshold (cutout mode)")
    ap.add_argument("--relief", type=float, default=2.6, help="Normal relief strength")
    ap.add_argument("--sat-dip", type=float, default=0.0, help="Dip saturated ochre/sun tones in scene/fg mode")
    ap.add_argument("--depth-map", type=Path, default=None, help="Optional grayscale depth map PNG (bright=near)")
    args = ap.parse_args()
    if args.mode == "scene":
        image_to_scene_plate(
            args.input, args.output, args.width, args.height, args.relief, args.sat_dip, args.depth_map
        )
    elif args.mode == "fg":
        image_to_fg_cutout_plate(
            args.input, args.output, args.width, args.height, args.relief, args.sat_dip, args.depth_map
        )
    else:
        image_to_plate(args.input, args.output, args.width, args.height, args.bg_thresh, args.relief)


if __name__ == "__main__":
    main()
