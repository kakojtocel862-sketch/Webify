#!/usr/bin/env python3
"""Generate Android launcher icons for Webify App Themes.

Each theme gets its own legacy + round + adaptive foreground/monochrome
mipmaps named ``ic_launcher_<id>*`` plus an adaptive-icon XML in
``mipmap-anydpi-v26``. Every theme icon is drawn procedurally so the
whole set can be regenerated offline without external artwork.

It also writes plain raster previews to ``drawable-xxhdpi/theme_preview_<id>.png``.
They deliberately have no adaptive-icon XML counterpart: Compose
``painterResource`` can only decode bitmaps and vector drawables, and on
API 26+ resolving ``@mipmap/ic_launcher`` yields an ``<adaptive-icon>`` XML
which crashes the Themes tab.
"""

from __future__ import annotations

import argparse
import math
import random
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
DENSITIES = {"mdpi": 1.0, "hdpi": 1.5, "xhdpi": 2.0, "xxhdpi": 3.0, "xxxhdpi": 4.0}

THEME_BACKGROUNDS = {
    "fox": "#000000",
    "synthwave": "#160A2E",
    "nordic": "#07182B",
    "solar": "#241207",
}


def round_crop(img: Image.Image) -> Image.Image:
    size = img.size[0]
    factor = 4
    mask = Image.new("L", (size * factor, size * factor), 0)
    ImageDraw.Draw(mask).ellipse((0, 0, size * factor - 1, size * factor - 1), fill=255)
    mask = mask.resize((size, size), Image.Resampling.LANCZOS)
    out = img.convert("RGBA")
    out.putalpha(mask)
    return out


def adaptive_layer(layer: Image.Image, canvas_px: int, scale: float = 0.72) -> Image.Image:
    canvas = Image.new("RGBA", (canvas_px, canvas_px), (0, 0, 0, 0))
    inner = max(1, int(round(canvas_px * scale)))
    layer = layer.resize((inner, inner), Image.Resampling.LANCZOS)
    offset = (canvas_px - inner) // 2
    canvas.alpha_composite(layer, (offset, offset))
    return canvas


def _brush_stroke(draw: ImageDraw.ImageDraw, points: list[tuple[float, float]],
                  width: float, color: tuple[int, int, int, int],
                  rng: random.Random, taper: float = 0.35) -> None:
    """Draw a dry-brush stroke as densely packed ellipses with pressure noise."""
    if len(points) < 2:
        return
    dists = [0.0]
    for (x0, y0), (x1, y1) in zip(points, points[1:]):
        dists.append(dists[-1] + math.hypot(x1 - x0, y1 - y0))
    total = dists[-1]
    if total <= 0:
        return
    step = 2.5
    n = max(2, int(total / step))
    seg = 0
    for i in range(n + 1):
        d = total * i / n
        while seg < len(dists) - 2 and d > dists[seg + 1]:
            seg += 1
        seg_len = dists[seg + 1] - dists[seg]
        t = 0.0 if seg_len == 0 else (d - dists[seg]) / seg_len
        (x0, y0), (x1, y1) = points[seg], points[seg + 1]
        x = x0 + (x1 - x0) * t
        y = y0 + (y1 - y0) * t
        progress = d / total
        edge = min(progress, 1.0 - progress)
        pressure = 1.0
        if taper > 0:
            pressure *= min(1.0, 0.35 + edge / taper)
        pressure *= 0.88 + 0.12 * math.sin(progress * math.pi * 7 + rng.random() * 0.4)
        pressure *= 0.9 + 0.2 * rng.random()
        r = max(1.0, width * pressure * 0.5)
        jx = x + rng.uniform(-1.5, 1.5)
        jy = y + rng.uniform(-1.5, 1.5)
        draw.ellipse((jx - r, jy - r, jx + r, jy + r), fill=color)


def _fox_ink(size: int) -> Image.Image:
    """Original brush-ring fox monogram: angular F inside a rough circle."""
    rng = random.Random(0xF0F1)
    ink = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    draw = ImageDraw.Draw(ink)
    white = (255, 255, 255, 255)
    cx = cy = size / 2

    # Hand-painted ring with a small break at the upper right.
    radius = size * 0.375
    thickness = size * 0.052
    start_angle = -0.22
    end_angle = math.tau - 0.46
    ring_pts = []
    steps = 96
    for i in range(steps + 1):
        a = start_angle + (end_angle - start_angle) * i / steps
        wobble = math.sin(a * 3.0) * size * 0.006 + rng.uniform(-1, 1) * size * 0.002
        r = radius + wobble
        ring_pts.append((cx + math.cos(a) * r, cy + math.sin(a) * r))
    _brush_stroke(draw, ring_pts, thickness, white, rng, taper=0.18)
    # Dry-brush echo arcs.
    arc_pts = []
    for i in range(56):
        a = 0.55 + (math.tau - 0.95) * i / 55
        arc_pts.append((cx + math.cos(a) * (radius + size * 0.022),
                        cy + math.sin(a) * (radius + size * 0.022)))
    _brush_stroke(draw, arc_pts, thickness * 0.17, (255, 255, 255, 190), rng, taper=0.5)

    # Slanted angular F monogram.
    stem_top = (size * 0.475, size * 0.285)
    stem_bottom = (size * 0.365, size * 0.735)
    top_right = (size * 0.715, size * 0.285)
    mid_right = (size * 0.640, size * 0.505)
    mid_left = (size * 0.425, size * 0.505)
    stroke = size * 0.078
    _brush_stroke(draw, [stem_top, stem_bottom], stroke, white, rng, taper=0.12)
    _brush_stroke(draw, [stem_top, top_right], stroke, white, rng, taper=0.12)
    _brush_stroke(draw, [mid_left, mid_right], stroke * 0.94, white, rng, taper=0.12)

    # Small glitch cuts through the monogram and ring.
    bands = [
        (int(size * 0.350), int(size * 0.372), -int(size * 0.022)),
        (int(size * 0.560), int(size * 0.584), int(size * 0.020)),
        (int(size * 0.650), int(size * 0.666), -int(size * 0.016)),
    ]
    glitched = ink.copy()
    for y0, y1, dx in bands:
        strip = ink.crop((0, y0, size, y1))
        glitched.paste((0, 0, 0, 0), (0, y0, size, y1))
        # Wrap the displaced strip so the logo stays inside the canvas.
        if dx >= 0:
            shifted = Image.new("RGBA", (size, y1 - y0), (0, 0, 0, 0))
            shifted.alpha_composite(strip.crop((0, 0, size - dx, y1 - y0)), (dx, 0))
            shifted.alpha_composite(strip.crop((size - dx, 0, size, y1 - y0)), (0, 0))
        else:
            dx = -dx
            shifted = Image.new("RGBA", (size, y1 - y0), (0, 0, 0, 0))
            shifted.alpha_composite(strip.crop((dx, 0, size, y1 - y0)), (0, 0))
            shifted.alpha_composite(strip.crop((0, 0, dx, y1 - y0)), (size - dx, 0))
        glitched.alpha_composite(shifted, (0, y0))
    return glitched


def fox_assets() -> tuple[Image.Image, Image.Image, Image.Image]:
    size = 1024
    ink = _fox_ink(size)
    bg = Image.new("RGB", (size, size), "#000000")
    master = bg.convert("RGBA")

    def tinted(dx: int, dy: int, color: tuple[int, int, int]) -> Image.Image:
        layer = Image.new("RGBA", (size, size), (0, 0, 0, 0))
        rgb = Image.new("RGB", (size, size), color)
        layer.paste(rgb, (0, 0))
        layer.putalpha(ink.getchannel("A"))
        out = Image.new("RGBA", (size, size), (0, 0, 0, 0))
        out.alpha_composite(layer, (dx, dy))
        return out

    master.alpha_composite(tinted(-12, 5, (25, 227, 255)))
    master.alpha_composite(tinted(12, -5, (255, 43, 62)))
    master.alpha_composite(ink)
    fg = ink
    mono = ink
    return master, fg, mono


def synthwave_assets() -> tuple[Image.Image, Image.Image, Image.Image]:
    size = 1024
    bg = Image.new("RGB", (size, size), "#160A2E")
    px = bg.load()
    for y in range(size):
        for x in range(size):
            t = y / size
            r = int(22 + 70 * t)
            g = int(8 + 18 * t)
            b = int(46 + 60 * t)
            px[x, y] = (r, g, b)
    draw = ImageDraw.Draw(bg)
    # Striped synthwave sun.
    cx, cy, rad = size // 2, int(size * 0.44), int(size * 0.25)
    for y in range(cy - rad, cy + rad):
        t = (y - (cy - rad)) / (rad * 2)
        color = (int(255), int(210 - 170 * t), int(70 + 90 * t)) if y < cy + rad * 0.55 else (255, 62, 120)
        cut = 0
        if y > cy + rad * 0.25:
            cut = int((y - (cy + rad * 0.25)) / (rad * 0.75) * 14) % 5
        if cut != 0:
            half = int(math.sqrt(max(0, rad * rad - (y - cy) ** 2)))
            draw.line((cx - half, y, cx + half, y), fill=color)
    # Horizon grid.
    for x in range(-size, size * 2, 128):
        draw.line((cx + (x - cx) * 0.1, int(size * 0.68), x, size), fill=(41, 227, 255), width=3)
    for k in range(5):
        y = int(size * (0.70 + k * 0.07))
        draw.line((0, y, size, y), fill=(41, 227, 255), width=2)
    # Neon W glyph in foreground only.
    fg = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(fg)
    pts = [(size * .25, size * .34), (size * .36, size * .64), (size * .50, size * .44),
           (size * .64, size * .64), (size * .75, size * .34)]
    d.line(pts, fill=(255, 255, 255, 255), width=54, joint="curve")
    d.line(pts, fill=(255, 62, 180, 255), width=22, joint="curve")
    master = bg.convert("RGBA")
    master.alpha_composite(fg)
    mono = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    md = ImageDraw.Draw(mono)
    md.line(pts, fill=(255, 255, 255, 255), width=54, joint="curve")
    return master, fg, mono


def nordic_assets() -> tuple[Image.Image, Image.Image, Image.Image]:
    size = 1024
    bg = Image.new("RGB", (size, size), "#07182B")
    draw = ImageDraw.Draw(bg)
    for y in range(size):
        t = y / size
        draw.line((0, y, size, y), fill=(int(7 + 13 * t), int(24 + 32 * t), int(43 + 48 * t)))
    # Mountains.
    draw.polygon([(120, 760), (400, 300), (660, 760)], fill=(24, 68, 101))
    draw.polygon([(390, 760), (690, 220), (960, 760)], fill=(38, 98, 139))
    draw.polygon([(610, 425), (690, 220), (760, 418), (700, 372), (660, 420)], fill=(222, 244, 255))
    fg = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(fg)
    d.polygon([(340, 690), (510, 350), (680, 690)], fill=(139, 211, 255, 255))
    d.polygon([(520, 690), (690, 290), (860, 690)], fill=(222, 244, 255, 255))
    d.polygon([(610, 470), (690, 290), (768, 466), (702, 420), (658, 474)], fill=(7, 24, 43, 255))
    master = bg.convert("RGBA")
    master.alpha_composite(fg)
    mono = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    md = ImageDraw.Draw(mono)
    md.polygon([(340, 690), (510, 350), (680, 690)], fill=(255, 255, 255, 255))
    md.polygon([(520, 690), (690, 290), (860, 690)], fill=(255, 255, 255, 255))
    return master, fg, mono


def solar_assets() -> tuple[Image.Image, Image.Image, Image.Image]:
    size = 1024
    bg = Image.new("RGB", (size, size), "#241207")
    draw = ImageDraw.Draw(bg)
    for y in range(size):
        t = y / size
        draw.line((0, y, size, y), fill=(int(36 + 45 * t), int(18 + 22 * t), int(7 + 10 * t)))
    cx = cy = size // 2
    # Sun disc and rays.
    rays = 12
    for i in range(rays):
        angle = i * math.tau / rays
        x1 = cx + math.cos(angle) * size * 0.26
        y1 = cy + math.sin(angle) * size * 0.26
        x2 = cx + math.cos(angle) * size * 0.34
        y2 = cy + math.sin(angle) * size * 0.34
        draw.line((x1, y1, x2, y2), fill=(255, 176, 32), width=28)
    draw.ellipse((cx - size * 0.19, cy - size * 0.19, cx + size * 0.19, cy + size * 0.19), fill=(255, 176, 32))
    draw.ellipse((cx - size * 0.11, cy - size * 0.11, cx + size * 0.11, cy + size * 0.11), fill=(255, 224, 150))
    fg = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(fg)
    for i in range(rays):
        angle = i * math.tau / rays
        x1 = cx + math.cos(angle) * size * 0.26
        y1 = cy + math.sin(angle) * size * 0.26
        x2 = cx + math.cos(angle) * size * 0.34
        y2 = cy + math.sin(angle) * size * 0.34
        d.line((x1, y1, x2, y2), fill=(255, 176, 32, 255), width=28)
    d.ellipse((cx - size * 0.19, cy - size * 0.19, cx + size * 0.19, cy + size * 0.19), fill=(255, 176, 32, 255))
    d.ellipse((cx - size * 0.11, cy - size * 0.11, cx + size * 0.11, cy + size * 0.11), fill=(255, 224, 150, 255))
    master = bg.convert("RGBA")
    master.alpha_composite(fg)
    mono = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    md = ImageDraw.Draw(mono)
    md.ellipse((cx - size * 0.19, cy - size * 0.19, cx + size * 0.19, cy + size * 0.19), fill=(255, 255, 255, 255))
    return master, fg, mono


ASSETS = {
    "fox": fox_assets,
    "synthwave": synthwave_assets,
    "nordic": nordic_assets,
    "solar": solar_assets,
}


def write_preview(res_dir: Path, theme_id: str, image: Image.Image, px: int = 168) -> None:
    """Raster-only preview for Compose Image(painterResource(...))."""
    out = res_dir / "drawable-xxhdpi"
    out.mkdir(parents=True, exist_ok=True)
    preview = image.convert("RGBA").resize((px, px), Image.Resampling.LANCZOS)
    preview.save(out / f"theme_preview_{theme_id}.png", format="PNG", optimize=True)


def write_res(res_dir: Path) -> None:
    anydpi = res_dir / "mipmap-anydpi-v26"
    anydpi.mkdir(parents=True, exist_ok=True)
    webify_icon = Image.open(ROOT / "assets" / "webify-icon.png").convert("RGBA")
    write_preview(res_dir, "webify", webify_icon)
    for theme_id, builder in ASSETS.items():
        master, fg, mono = builder()
        write_preview(res_dir, theme_id, master)
        name = f"ic_launcher_{theme_id}"
        xml = f'''<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@color/{name}_background" />
    <foreground android:drawable="@mipmap/{name}_foreground" />
    <monochrome android:drawable="@mipmap/{name}_monochrome" />
</adaptive-icon>
'''
        (anydpi / f"{name}.xml").write_text(xml, encoding="utf-8")
        for density, factor in DENSITIES.items():
            out = res_dir / f"mipmap-{density}"
            out.mkdir(parents=True, exist_ok=True)
            legacy_px = int(round(48 * factor))
            fg_px = int(round(108 * factor))
            legacy = master.resize((legacy_px, legacy_px), Image.Resampling.LANCZOS)
            legacy.save(out / f"{name}.png", format="PNG", optimize=True)
            round_crop(legacy).save(out / f"{name}_round.png", format="PNG", optimize=True)
            adaptive_layer(fg, fg_px).save(out / f"{name}_foreground.png", format="PNG", optimize=True)
            adaptive_layer(mono, fg_px).save(out / f"{name}_monochrome.png", format="PNG", optimize=True)
        print(f"  {theme_id}: {name}*")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--android-res",
        default=str(ROOT / "android-app" / "app" / "src" / "main" / "res"),
    )
    args = parser.parse_args()
    write_res(Path(args.android_res))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
