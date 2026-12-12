"""Draw the Roll Dice icon and write it in every format the packages need.

    python3 packaging/make-icons.py

Needs Pillow. Writes roll-dice.png (512 px, also embedded in the window),
roll-dice.ico (Windows) and roll-dice.icns (macOS) next to this script.
The colours are the window's default Crimson tray and Ivory dice.
"""

import math
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

HERE = Path(__file__).resolve().parent
SIZE = 1024  # drawn large, then scaled down for smooth edges
TRAY = (0x9C, 0x1D, 0x22)
IVORY = (0xEF, 0xE6, 0xD8)
INK = (0x2A, 0x1A, 0x16)


def shade(color, factor):
    return tuple(max(0, min(255, round(c * factor))) for c in color) + (255,)


def draw():
    img = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)

    # Felt tile with a soft vignette.
    margin, radius = 56, 200
    d.rounded_rectangle(
        (margin, margin, SIZE - margin, SIZE - margin), radius, fill=shade(TRAY, 1.0)
    )
    glow = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    ImageDraw.Draw(glow).ellipse((210, 170, 814, 774), fill=shade(TRAY, 1.25))
    mask = Image.new("L", (SIZE, SIZE), 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        (margin, margin, SIZE - margin, SIZE - margin), radius, fill=255
    )
    glow = glow.filter(ImageFilter.GaussianBlur(120))
    img = Image.composite(Image.alpha_composite(img, glow), img, mask)
    d = ImageDraw.Draw(img)

    # Contact shadow under the die.
    shadow = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    ImageDraw.Draw(shadow).ellipse((250, 760, 790, 880), fill=(0, 0, 0, 120))
    shadow = shadow.filter(ImageFilter.GaussianBlur(28))
    img = Image.alpha_composite(img, shadow)
    d = ImageDraw.Draw(img)

    # d20 seen face-on: a hexagon outline split into ten facets around a
    # central triangle.
    cx, cy, r = SIZE / 2, SIZE / 2 - 10, 330
    hexagon = [
        (cx + r * math.sin(math.radians(a)), cy - r * math.cos(math.radians(a)))
        for a in range(0, 360, 60)
    ]
    h0, h1, h2, h3, h4, h5 = hexagon
    t = 0.62 * r
    ta = (cx, cy - t)
    tb = (cx + t * math.sin(math.radians(120)), cy - t * math.cos(math.radians(120)))
    tc = (cx + t * math.sin(math.radians(240)), cy - t * math.cos(math.radians(240)))
    facets = [
        ((ta, tb, tc), 1.00),
        ((h5, h0, ta), 0.93),
        ((h0, h1, ta), 0.86),
        ((h1, tb, ta), 0.90),
        ((h1, h2, tb), 0.74),
        ((h2, h3, tb), 0.64),
        ((h3, tc, tb), 0.78),
        ((h3, h4, tc), 0.70),
        ((h4, h5, tc), 0.82),
        ((h5, ta, tc), 0.95),
    ]
    edge = shade(IVORY, 0.55)
    for points, factor in facets:
        d.polygon(points, fill=shade(IVORY, factor))
    for points, _ in facets:
        d.line(points + (points[0],), fill=edge, width=7, joint="curve")

    font = None
    for name in ("DejaVuSans-Bold.ttf", "Arial Bold.ttf", "arialbd.ttf"):
        try:
            font = ImageFont.truetype(name, 140)
            break
        except OSError:
            continue
    if font is None:
        font = ImageFont.load_default(140)
    centre = (cx, (ta[1] + 2 * tb[1]) / 3 + 8)
    d.text(centre, "20", font=font, fill=INK + (255,), anchor="mm")
    return img


def main():
    big = draw()
    big.resize((512, 512), Image.LANCZOS).save(HERE / "roll-dice.png", optimize=True)
    big.save(
        HERE / "roll-dice.ico",
        sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
    )
    big.save(HERE / "roll-dice.icns")


if __name__ == "__main__":
    main()
