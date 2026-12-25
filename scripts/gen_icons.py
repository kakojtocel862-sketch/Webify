#!/usr/bin/env python3
"""
Webify icon generator.

Rasterizes assets/webify-icon.svg (and the transparent symbol / monochrome
variants) into every icon format used by Webify:

  * PNG set           (16 .. 1024)
  * Windows .ico      (16 .. 256, PNG-compressed entries)
  * macOS .icns       (icp4..ic14 chunks)
  * Android mipmaps   (legacy, round, adaptive foreground, monochrome)

Only Python + Pillow + a SVG rasterizer (CairoSVG, rsvg-convert or Inkscape)
are required. If CairoSVG is missing on a headless runner, install librsvg2-bin
and this script automatically falls back to `rsvg-convert`.
"""

from __future__ import annotations

import argparse
import io
import shutil
import struct
import subprocess
import sys
from pathlib import Path

try:
    from PIL import Image, ImageDraw
except ImportError:  # pragma: no cover
    sys.stderr.write("Pillow is required: pip install pillow\n")
    raise

ROOT = Path(__file__).resolve().parent.parent

ANDROID_DENSITIES = {
    "mdpi": 1.0,
    "hdpi": 1.5,
    "xhdpi": 2.0,
    "xxhdpi": 3.0,
    "xxxhdpi": 4.0,
}

ICO_SIZES = [16, 24, 32, 48, 64, 128, 256]
PNG_SIZES = [16, 24, 32, 48, 64, 128, 256, 512, 1024]

# (OSType, pixel size) — every chunk stores PNG data.
ICNS_CHUNKS = [
    ("icp4", 16),
    ("icp5", 32),
    ("icp6", 64),
    ("ic07", 128),
    ("ic08", 256),
    ("ic09", 512),
    ("ic10", 1024),
    ("ic11", 32),
    ("ic12", 64),
    ("ic13", 256),
    ("ic14", 512),
]


# --------------------------------------------------------------------------
# SVG → RGBA raster
# --------------------------------------------------------------------------
def rasterize_svg(svg_path: Path, size: int = 1024) -> Image.Image:
    """Rasterize an SVG file to a square RGBA Pillow image."""
    svg_path = svg_path.resolve()
    if not svg_path.exists():
        raise FileNotFoundError(f"Svg not found: {svg_path}")

    # 1) CairoSVG (pip install cairosvg)
    try:
        import cairosvg  # type: ignore

        png = cairosvg.svg2png(
            url=str(svg_path), output_width=size, output_height=size
        )
        return Image.open(io.BytesIO(png)).convert("RGBA")
    except Exception:
        pass

    # 2) rsvg-convert (apt install librsvg2-bin / brew install librsvg)
    rsvg = shutil.which("rsvg-convert")
    if rsvg:
        proc = subprocess.run(
            [rsvg, "-w", str(size), "-h", str(size), str(svg_path)],
            check=True,
            stdout=subprocess.PIPE,
        )
        return Image.open(io.BytesIO(proc.stdout)).convert("RGBA")

    # 3) Inkscape CLI
    inkscape = shutil.which("inkscape")
    if inkscape:
        tmp = svg_path.with_suffix(".tmp.png")
        subprocess.run(
            [
                inkscape,
                str(svg_path),
                "--export-type=png",
                f"--export-filename={tmp}",
                f"--export-width={size}",
                f"--export-height={size}",
            ],
            check=True,
        )
        img = Image.open(tmp).convert("RGBA")
        tmp.unlink(missing_ok=True)
        return img

    # 4) Pre-rendered fallback committed next to the SVG (webify-icon.png)
    fallback = ROOT / "assets" / "webify-icon.png"
    if fallback.exists():
        img = Image.open(fallback).convert("RGBA")
        if img.size != (size, size):
            img = img.resize((size, size), Image.Resampling.LANCZOS)
        return img

    raise RuntimeError(
        "Не найден SVG-растеризатор. Установите cairosvg (pip install cairosvg) "
        "или librsvg2-bin (rsvg-convert)."
    )


def resize(img: Image.Image, size: int) -> Image.Image:
    return img.resize((size, size), Image.Resampling.LANCZOS)


def png_bytes(img: Image.Image) -> bytes:
    buf = io.BytesIO()
    img.save(buf, format="PNG", optimize=True)
    return buf.getvalue()


# --------------------------------------------------------------------------
# ICO / ICNS writers
# --------------------------------------------------------------------------
def build_ico(master: Image.Image, sizes: list[int]) -> bytes:
    entries = []
    for size in sizes:
        entries.append((size, png_bytes(resize(master, size))))

    header = struct.pack("<HHH", 0, 1, len(entries))
    offset = 6 + 16 * len(entries)
    directory = bytearray()
    payload = bytearray()
    for size, data in entries:
        w = 0 if size >= 256 else size
        h = 0 if size >= 256 else size
        # width, height, palette, reserved, planes, bpp, bytes, offset
        directory += struct.pack("<BBBBHHII", w, h, 0, 0, 1, 32, len(data), offset)
        payload += data
        offset += len(data)
    return header + bytes(directory) + bytes(payload)


def build_icns(master: Image.Image) -> bytes:
    chunks = bytearray()
    for os_type, size in ICNS_CHUNKS:
        data = png_bytes(resize(master, size))
        chunk = os_type.encode("ascii") + struct.pack(">I", 8 + len(data)) + data
        chunks += chunk
    total = 8 + len(chunks)
    return b"icns" + struct.pack(">I", total) + bytes(chunks)


# --------------------------------------------------------------------------
# Android icon helpers
# --------------------------------------------------------------------------
def round_crop(img: Image.Image) -> Image.Image:
    """Circular crop with a supersampled anti-aliased mask."""
    size = img.size[0]
    factor = 4
    mask = Image.new("L", (size * factor, size * factor), 0)
    ImageDraw.Draw(mask).ellipse(
        (0, 0, size * factor - 1, size * factor - 1), fill=255
    )
    mask = mask.resize((size, size), Image.Resampling.LANCZOS)
    out = img.copy()
    out.putalpha(mask)
    return out


def adaptive_layer(layer: Image.Image, canvas_px: int, scale: float = 0.80) -> Image.Image:
    """
    Compose a rendered symbol SVG onto a transparent 108dp adaptive canvas.
    `scale` is the fraction of the canvas occupied by the rendered SVG.
    """
    canvas = Image.new("RGBA", (canvas_px, canvas_px), (0, 0, 0, 0))
    inner = max(1, int(round(canvas_px * scale)))
    layer = resize(layer, inner)
    offset = (canvas_px - inner) // 2
    canvas.alpha_composite(layer, (offset, offset))
    return canvas


def write_android_res(
    res_dir: Path,
    master: Image.Image,
    symbol: Image.Image,
    monochrome: Image.Image,
) -> None:
    """Write all mipmap-* icon PNGs into an Android res/ directory."""
    for density, factor in ANDROID_DENSITIES.items():
        out_dir = res_dir / f"mipmap-{density}"
        out_dir.mkdir(parents=True, exist_ok=True)

        legacy_px = int(round(48 * factor))
        foreground_px = int(round(108 * factor))

        legacy = resize(master, legacy_px)
        legacy.save(out_dir / "ic_launcher.png", format="PNG", optimize=True)
        round_crop(legacy).save(
            out_dir / "ic_launcher_round.png", format="PNG", optimize=True
        )

        adaptive_layer(symbol, foreground_px, 0.80).save(
            out_dir / "ic_launcher_foreground.png", format="PNG", optimize=True
        )
        adaptive_layer(monochrome, foreground_px, 0.80).save(
            out_dir / "ic_launcher_monochrome.png", format="PNG", optimize=True
        )
    print(f"  Android res  → {res_dir}")


# --------------------------------------------------------------------------
# Main
# --------------------------------------------------------------------------
def main() -> int:
    parser = argparse.ArgumentParser(description="Generate Webify icons from SVG")
    parser.add_argument(
        "--svg",
        default=str(ROOT / "assets" / "webify-icon.svg"),
        help="Path to the main SVG icon",
    )
    parser.add_argument(
        "--symbol",
        default=None,
        help="Transparent symbol SVG for adaptive foreground (default: sibling webify-symbol.svg)",
    )
    parser.add_argument(
        "--monochrome",
        default=None,
        help="Monochrome SVG for Android 13+ (default: sibling webify-monochrome.svg)",
    )
    parser.add_argument(
        "--out",
        default=str(ROOT / "assets" / "generated"),
        help="Output directory for generated icon files",
    )
    parser.add_argument(
        "--android-res",
        default=None,
        help="Optional Android res/ directory to fill with mipmap-* PNGs",
    )
    parser.add_argument(
        "--copy-png-to",
        default=None,
        help="Optional path to also save the 1024px main icon PNG (e.g. assets/webify-icon.png)",
    )
    args = parser.parse_args()

    svg_path = Path(args.svg)
    out_dir = Path(args.out)
    out_dir.mkdir(parents=True, exist_ok=True)

    symbol_path = Path(args.symbol) if args.symbol else svg_path.with_name("webify-symbol.svg")
    mono_path = Path(args.monochrome) if args.monochrome else svg_path.with_name("webify-monochrome.svg")
    if not symbol_path.exists():
        symbol_path = svg_path
    if not mono_path.exists():
        mono_path = symbol_path

    print(f"→ Рендер {svg_path.name} (CairoSVG / librsvg)")
    master = rasterize_svg(svg_path, 1024)
    symbol = rasterize_svg(symbol_path, 1024) if symbol_path != svg_path else master
    mono = rasterize_svg(mono_path, 1024) if mono_path != svg_path else symbol

    # PNG set
    png_dir = out_dir / "png"
    png_dir.mkdir(exist_ok=True)
    for size in PNG_SIZES:
        resize(master, size).save(png_dir / f"icon-{size}.png", format="PNG", optimize=True)
    resize(master, 1024).save(out_dir / "icon.png", format="PNG", optimize=True)

    if args.copy_png_to:
        copy_to = Path(args.copy_png_to)
        copy_to.parent.mkdir(parents=True, exist_ok=True)
        resize(master, 1024).save(copy_to, format="PNG", optimize=True)
        print(f"  Main PNG     → {copy_to}")

    # Windows ICO / macOS ICNS
    (out_dir / "icon.ico").write_bytes(build_ico(master, ICO_SIZES))
    (out_dir / "icon.icns").write_bytes(build_icns(master))
    print(f"  PNG set      → {png_dir}")
    print(f"  ICO          → {out_dir / 'icon.ico'}")
    print(f"  ICNS         → {out_dir / 'icon.icns'}")

    # Android mipmaps inside assets/generated/android
    write_android_res(out_dir / "android", master, symbol, mono)
    play_icon = resize(master, 512)
    play_icon.save(out_dir / "android" / "playstore-icon.png", format="PNG", optimize=True)

    if args.android_res:
        write_android_res(Path(args.android_res), master, symbol, mono)

    print("✓ Иконки Webify готовы")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
