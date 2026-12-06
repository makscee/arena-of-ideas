#!/usr/bin/env python3
"""Reusable tactile cut-paper & woodcut zine collage primitives for Arena of Ideas.

Designed for Stage 2 (Crude Zine / Caricature & Faithful Cutout collages) in
`art/PORTRAIT_WORKFLOW.md`. Works directly on float32 grayscale arrays in [0, 1]
at native portrait resolution (516x332) or 2x (1032x664).

Dependencies: numpy, pillow, scipy.
"""

from __future__ import annotations

from pathlib import Path
from typing import Iterable, Sequence

import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage as ndi

W, H = 516, 332


def load_gray(path: str | Path, box: tuple[int, int, int, int] | None = None) -> np.ndarray:
    """Load an image as float32 grayscale in [0, 1], with optional (l, t, r, b) crop."""
    im = Image.open(path).convert("L")
    if box is not None:
        im = im.crop(box)
    return np.asarray(im, dtype=np.float32) / 255.0


def levels(a: np.ndarray, lo: float, hi: float, gamma: float = 1.0) -> np.ndarray:
    """Remap [lo, hi] -> [0, 1] with gamma curve (great for crisp woodcut ink/paper)."""
    return np.power(np.clip((a - lo) / max(hi - lo, 1e-6), 0.0, 1.0), gamma)


def resize(a: np.ndarray, w: int, h: int) -> np.ndarray:
    im = Image.fromarray((np.clip(a, 0.0, 1.0) * 255.0).astype(np.uint8), mode="L")
    return np.asarray(im.resize((w, h), Image.Resampling.LANCZOS), dtype=np.float32) / 255.0


def blur(a: np.ndarray, r: float) -> np.ndarray:
    return ndi.gaussian_filter(a, r) if r > 0 else a


def noise(h: int, w: int, scale: int, seed: int = 0) -> np.ndarray:
    rng = np.random.default_rng(seed)
    gh, gw = max(2, h // scale + 2), max(2, w // scale + 2)
    n = rng.random((gh, gw), dtype=np.float32)
    im = Image.fromarray((n * 255.0).astype(np.uint8), mode="L")
    up = im.resize((gw * scale, gh * scale), Image.Resampling.BICUBIC)
    return np.asarray(up, dtype=np.float32)[:h, :w] / 255.0


def fbm(
    h: int,
    w: int,
    seed: int = 0,
    scales: Sequence[int] = (64, 24, 8, 3),
) -> np.ndarray:
    """Multi-octave value noise in [0, 1] for torn paper, ink grain, and gouge warps."""
    out = np.zeros((h, w), dtype=np.float32)
    amp = 1.0
    tot = 0.0
    for i, s in enumerate(scales):
        out += amp * noise(h, w, max(1, int(s)), seed + i)
        tot += amp
        amp *= 0.55
    return out / max(tot, 1e-6)


def poly_mask(h: int, w: int, pts: Iterable[tuple[float, float]]) -> np.ndarray:
    im = Image.new("L", (w, h), 0)
    ImageDraw.Draw(im).polygon([tuple(p) for p in pts], fill=255)
    return np.asarray(im, dtype=np.float32) / 255.0


def dilate(mask: np.ndarray, r: int) -> np.ndarray:
    return ndi.binary_dilation(mask > 0.5, iterations=max(1, r)).astype(np.float32)


def erode(mask: np.ndarray, r: int) -> np.ndarray:
    return ndi.binary_erosion(mask > 0.5, iterations=max(1, r)).astype(np.float32)


def tight_cut(gray: np.ndarray, close: int = 2, ink_thresh: float = 0.5) -> np.ndarray:
    """Lift a black-ink woodcut/engraving figure off white paper via border flood-fill."""
    ink = gray < ink_thresh
    ink_closed = ndi.binary_dilation(ink, iterations=close)
    labels, count = ndi.label(~ink_closed)
    border = set(
        np.unique(np.r_[labels[0], labels[-1], labels[:, 0], labels[:, -1]])
    ) - {0}
    fg = ~np.isin(labels, list(border))
    fg = ndi.binary_dilation(fg, iterations=close)
    labels, count = ndi.label(fg)
    if count:
        sizes = ndi.sum(fg, labels, range(1, count + 1))
        fg = labels == (1 + int(np.argmax(sizes)))
    return fg.astype(np.float32)


def scissor(mask: np.ndarray, seed: int = 1, amt: float = 2.0, jag: int = 3) -> np.ndarray:
    """Rough torn/scissor-cut paper edge: displace mask boundary with multi-scale noise."""
    h, w = mask.shape
    n = fbm(h, w, seed, (jag * 6, jag * 2, jag)) - 0.5
    sm = blur(mask, amt)
    return (sm + n * 0.55 > 0.5).astype(np.float32)


def contour_outline(mask: np.ndarray, width: int = 4, seed: int = 5) -> np.ndarray:
    """Hard scissor-cut black contour halo behind a cutout figure."""
    return scissor(dilate(mask, width), seed=seed, amt=1.0, jag=2)


def brush(
    h: int,
    w: int,
    path: Sequence[tuple[float, float]],
    width: float,
    seed: int = 3,
    dry: float = 0.35,
) -> np.ndarray:
    """Dry-bristle ink stroke along a polyline; returns binary coverage mask in {0, 1}."""
    im = Image.new("L", (w, h), 0)
    draw = ImageDraw.Draw(im)
    rng = np.random.default_rng(seed)
    pts = np.asarray(path, dtype=np.float32)
    for i in range(len(pts) - 1):
        a, b = pts[i], pts[i + 1]
        steps = int(np.hypot(*(b - a)) / 2.0) + 1
        for t in np.linspace(0.0, 1.0, steps):
            p = a + (b - a) * t
            ww = width * (0.75 + 0.5 * rng.random())
            draw.ellipse([p[0] - ww, p[1] - ww * 0.8, p[0] + ww, p[1] + ww * 0.8], fill=255)
    m = blur(np.asarray(im, dtype=np.float32) / 255.0, 1.5)
    edge = fbm(h, w, seed + 5, (20, 7, 2))
    out = (m + (edge - 0.5) * 0.9 > 0.55).astype(np.float32)
    # Dry-brush holes near edges
    holes = (fbm(h, w, seed + 11, (6, 2)) > (1.0 - dry * 0.8)) & (m < 0.85)
    out[holes] = 0.0
    return out


def spatter(
    h: int,
    w: int,
    cx: float,
    cy: float,
    sx: float = 110.0,
    sy: float = 30.0,
    count: int = 70,
    seed: int = 5,
    radius_scale: float = 1.3,
) -> np.ndarray:
    """Organic ink spatter droplet mask in [0, 1]."""
    rng = np.random.default_rng(seed)
    im = Image.new("L", (w, h), 0)
    draw = ImageDraw.Draw(im)
    for _ in range(count):
        x = float(rng.normal(cx, sx))
        y = float(rng.normal(cy, sy))
        r = float(rng.exponential(radius_scale))
        draw.ellipse([x - r, y - r, x + r, y + r], fill=255)
    return np.asarray(im, dtype=np.float32) / 255.0


def radial(h: int, w: int, cx: float, cy: float) -> np.ndarray:
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    return np.hypot(xx - cx, yy - cy)


def rays(h: int, w: int, cx: float, cy: float, n: int = 28, phase: float = 0.0) -> np.ndarray:
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    ang = np.arctan2(yy - cy, xx - cx)
    return (np.sin(ang * n + phase) > 0.0).astype(np.float32)


def hatched_sunburst(
    h: int,
    w: int,
    cx: float,
    cy: float,
    n: int = 28,
    inner_r: float = 120.0,
    falloff: float = 320.0,
    seed: int = 21,
) -> np.ndarray:
    """Woodcut sunburst with concentric engraved hatching and organic fbm ink breaks."""
    r = radial(h, w, cx, cy)
    burst = rays(h, w, cx, cy, n=n) * np.clip(1.0 - (r - inner_r) / falloff, 0.0, 1.0) * 0.55
    hatch = (np.sin(r * 0.9) > -0.2).astype(np.float32)
    breaks = (fbm(h, w, seed, (40, 12, 3)) > 0.22).astype(np.float32)
    return burst * hatch * breaks


def gouge_rays(
    h: int,
    w: int,
    cx: float,
    cy: float,
    n: int = 23,
    inner_r: float = 150.0,
    falloff: float = 160.0,
    seed: int = 61,
) -> np.ndarray:
    """Irregular hand-gouged woodcut rays warped by fbm (avoids sterile ruler-straight stripes)."""
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    r = np.hypot(xx - cx, yy - cy)
    ang = np.arctan2(yy - cy, xx - cx)
    warped = np.sin(ang * n + 3.0 * fbm(h, w, seed, (40, 12))) > 0.93
    mask = warped & (r > inner_r)
    return mask.astype(np.float32) * 0.5 * np.clip(1.0 - (r - inner_r) / falloff, 0.0, 1.0)


def pointed_arch(
    h: int,
    w: int,
    cx: float,
    half_width: float,
    spring_y: float,
    bottom_y: float | None = None,
) -> np.ndarray:
    """Equilateral Gothic pointed arch mask (combine outer - ring + inner for double-lined arch)."""
    bottom = (h + 10) if bottom_y is None else bottom_y
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    left, right = cx - half_width, cx + half_width
    in_a = np.hypot(xx - right, yy - spring_y) < 2.0 * half_width
    in_b = np.hypot(xx - left, yy - spring_y) < 2.0 * half_width
    body = (xx > left) & (xx < right) & (yy < bottom)
    top = (yy < spring_y) & in_a & in_b
    return ((top | ((yy >= spring_y) & body)) & (xx > left) & (xx < right)).astype(np.float32)


def paste(canvas: np.ndarray, layer: np.ndarray, mask: np.ndarray, x: int, y: int) -> None:
    """Alpha-composite 2D layer with mask at (x, y) onto canvas in place, clipping safely."""
    lh, lw = layer.shape
    ch, cw = canvas.shape
    x0, y0 = max(x, 0), max(y, 0)
    x1, y1 = min(x + lw, cw), min(y + lh, ch)
    if x1 <= x0 or y1 <= y0:
        return
    l_crop = layer[y0 - y : y1 - y, x0 - x : x1 - x]
    m_crop = mask[y0 - y : y1 - y, x0 - x : x1 - x]
    canvas[y0:y1, x0:x1] = canvas[y0:y1, x0:x1] * (1.0 - m_crop) + l_crop * m_crop


def place_mask(mask: np.ndarray, x: int, y: int, shape: tuple[int, int] = (H, W)) -> np.ndarray:
    out = np.zeros(shape, dtype=np.float32)
    paste(out, mask, mask, x, y)
    return out


def grain(a: np.ndarray, seed: int = 99, amt: float = 0.04) -> np.ndarray:
    n = np.random.default_rng(seed).random(a.shape, dtype=np.float32) - 0.5
    return np.clip(a + n * amt, 0.0, 1.0)


def save_gray(a: np.ndarray, path: str | Path) -> None:
    p = Path(path)
    p.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray((np.clip(a, 0.0, 1.0) * 255.0).astype(np.uint8), mode="L").save(p)
