#!/usr/bin/env python3
"""Draws web/border.png, the IIT Kanpur campus around the game on the website: the Faculty
Building, the library, its tower and sculpture, a peacock and a cycle. Needs Pillow. Run it
again after changing the art.

The scene is drawn at twice its final size, then shrunk, speckled and held to the colours
of the main menu's backdrop, so the two look alike."""

import math
import random
from pathlib import Path

from PIL import Image, ImageDraw

OUT = Path(__file__).resolve().parent.parent / "web" / "border.png"

# The size drawn at. The game covers GAME columns in the middle, which has its shape, so
# the pillars meet the canvas at any window height.
H, MARGIN, GAME = 270, 150, 372
W = GAME + 2 * MARGIN
# The column `d` pixels out from the left or right edge of the game.
LEFT = lambda d: MARGIN - 1 - d
RIGHT = lambda d: MARGIN + GAME + d

# The colours of the menu backdrop, and the navy the game dims it with.
PALETTE = [
    (31, 14, 28), (62, 33, 55), (88, 69, 99), (138, 51, 87), (154, 99, 72),
    (215, 155, 125), (210, 100, 113), (228, 148, 58), (245, 237, 186), (192, 199, 65),
    (100, 125, 52), (23, 67, 75), (52, 133, 157), (126, 196, 193), (140, 143, 174),
]
INK, DIM, SKY = (15, 23, 42), 0.30, (245, 237, 186)

BRICK, BRICK_DARK, BRICK_LIGHT = (172, 82, 72), (134, 60, 62), (200, 108, 86)
STONE, STONE_DARK, GLASS = (214, 196, 178), (166, 148, 144), (66, 62, 92)
LEAVES = ((40, 78, 66), (62, 112, 72), (128, 164, 80))
HAZE = ((112, 128, 140), (130, 148, 148), (156, 170, 154))

rnd = random.Random(7)
img = Image.new("RGB", (W, H), SKY)


def layer():
    drawing = Image.new("RGBA", (W, H))
    return drawing, ImageDraw.Draw(drawing)


def stamp(drawing):
    """Puts a layer on the picture, with no half-transparent edges."""
    solid = drawing.getchannel("A").point(lambda v: 255 if v > 127 else 0)
    img.paste(drawing.convert("RGB"), (0, 0), solid)


def box(d, x0, y0, x1, y1, colour):
    d.rectangle([min(x0, x1), y0, max(x0, x1), y1], fill=colour)


def foliage(cx, cy, rx, ry, colours):
    """A clump of leaves: dark underneath, lit from above."""
    dark, mid, light = colours
    drawing, d = layer()
    blobs = [
        (cx + rnd.uniform(-rx, rx) * 0.75, cy + rnd.uniform(-ry, ry) * 0.7, rnd.uniform(5, 9))
        for _ in range(int(rx * ry / 14) + 6)
    ]
    blobs.append((cx, cy, min(rx, ry) * 0.8))
    for x, y, r in blobs:
        d.ellipse([x - r, y - r, x + r, y + r], fill=dark)
    for x, y, r in sorted(blobs, key=lambda b: b[1]):
        d.ellipse([x - r * 0.8, y - r * 0.9, x + r * 0.55, y + r * 0.35], fill=mid)
    for x, y, r in blobs:
        if y < cy + ry * 0.2:
            for _ in range(int(r)):
                u, v = x + rnd.uniform(-r * 0.7, r * 0.2), y + rnd.uniform(-r * 0.8, -r * 0.1)
                box(d, u, v, u + 1, v, light)
    stamp(drawing)


def tower(x0, x1, top):
    """One block of the Faculty Building: brick, banded with concrete."""
    drawing, d = layer()
    box(d, x0, top, x1, 205, BRICK)
    box(d, x0, top, x0 + 2, 205, BRICK_LIGHT)
    box(d, x1 - 2, top, x1, 205, BRICK_DARK)
    box(d, x0 - 1, top - 3, x1 + 1, top, STONE)
    box(d, x0 + 4, top - 7, x1 - 4, top - 4, BRICK_DARK)
    for y in range(top + 12, 200, 15):
        box(d, x0 - 1, y, x1 + 1, y + 2, STONE)
        box(d, x0, y + 3, x1, y + 3, BRICK_DARK)
        for x in range(x0 + 4, x1 - 3, 6):
            box(d, x, y - 8, x + 2, y - 2, GLASS)
            box(d, x, y - 8, x + 2, y - 8, (130, 124, 160))
    stamp(drawing)


def palm(x, base, top, lean):
    drawing, d = layer()
    for i in range(base - top):
        cx = x + lean * (i / (base - top)) ** 2
        box(d, cx - 2, base - i, cx + 1, base - i, (150, 118, 100) if i % 5 else (108, 84, 80))
    cx, cy = x + lean, top
    fronds = ((-170, 24), (-135, 22), (-100, 16), (-60, 20), (-25, 24), (10, 22), (185, 22),
              (150, 16), (35, 16))
    for angle, length in fronds:
        a = math.radians(angle)
        for i in range(length):
            t = i / length
            u, v = cx + math.cos(a) * i, cy + math.sin(a) * i + t * t * 12
            box(d, u, v, u + 1, v + round((1 - t) * 3) + 1, (64, 112, 74))
            box(d, u, v, u + 1, v, (132, 168, 82))
    for dx, dy in ((-3, 2), (1, 3), (-1, 5)):
        d.ellipse([cx + dx - 2, cy + dy - 2, cx + dx + 1, cy + dy + 1], fill=(120, 80, 60))
    stamp(drawing)


def concrete_tower(c):
    """The stepped tower behind the library, with its angled crown."""
    drawing, d = layer()
    face, shade, light = (176, 150, 142), (128, 108, 116), (214, 190, 172)
    for half, y0, y1 in ((19, 98, 122), (15, 80, 97), (11, 66, 79)):
        box(d, c - half, y0, c + half, y1, face)
        box(d, c + 3, y0, c + half, y1, shade)
        box(d, c - half - 1, y0 - 1, c + half + 1, y0, light)
        for x in range(c - half + 3, c + half - 1, 5):
            box(d, x, y0 + 4, x + 1, y1 - 3, (86, 70, 90))
    d.polygon([(c - 10, 64), (c - 6, 48), (c - 1, 56), (c - 1, 64)], fill=light)
    d.polygon([(c + 1, 64), (c + 1, 52), (c + 8, 44), (c + 10, 64)], fill=shade)
    stamp(drawing)


def library(x0, x1):
    drawing, d = layer()
    box(d, x0, 118, x1, 190, (84, 62, 76))  # the shade behind the columns
    for x in range(x0 + 5, x1, 9):
        box(d, x, 156, x + 4, 188, (60, 44, 62))
    box(d, x0 - 2, 116, x1 + 2, 120, STONE)
    box(d, x0, 121, x1, 147, BRICK)
    box(d, x0, 121, x1, 122, BRICK_LIGHT)
    for x in range(x0 + 3, x1 - 6, 15):
        box(d, x, 126, x + 9, 143, BRICK_DARK)
        box(d, x + 2, 129, x + 7, 140, GLASS)
        box(d, x + 2, 129, x + 7, 129, (140, 132, 168))
    box(d, x0 - 4, 148, x1 + 4, 153, STONE)
    box(d, x0 - 4, 154, x1 + 4, 155, STONE_DARK)
    for x in range(x0 + 1, x1, 15):
        box(d, x, 112, x + 2, 190, STONE)
        box(d, x + 3, 121, x + 3, 190, STONE_DARK)
    box(d, x0 - 3, 189, x1 + 3, 193, STONE)
    stamp(drawing)


def sculpture(c):
    """The folded metal sculpture in front of the library."""
    drawing, d = layer()
    for points, colour in (
        ([(-17, 226), (19, 226), (14, 217), (-12, 217)], (236, 228, 214)),
        ([(-12, 217), (-18, 176), (-3, 140), (1, 217)], (150, 158, 188)),
        ([(-3, 140), (1, 217), (8, 182)], (98, 102, 142)),
        ([(1, 217), (8, 182), (18, 156), (13, 217)], (194, 200, 220)),
        ([(8, 182), (18, 156), (9, 164)], (116, 122, 162)),
        ([(-18, 176), (-8, 186), (-12, 217)], (206, 212, 230)),
    ):
        d.polygon([(c + x, y) for x, y in points], fill=colour)
    d.line([(c - 3, 141), (c - 17, 176)], fill=(228, 232, 244))
    stamp(drawing)


def ground():
    """Lawn, darker towards the viewer, dithered between its greens."""
    greens = [(128, 160, 76), (108, 144, 72), (88, 122, 68), (66, 98, 62)]
    bayer = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]
    top = 194
    px = img.load()
    for y in range(top, H):
        t = (y - top) / (H - top - 1) * (len(greens) - 1)
        i = min(int(t), len(greens) - 2)
        for x in range(W):
            px[x, y] = greens[i + (t - i > (bayer[y % 4][x % 4] + 0.5) / 16)]
    for _ in range(2600):
        x, y = rnd.randrange(W), rnd.randrange(196, H - 1)
        px[x, y] = rnd.choice([(150, 182, 84), (74, 108, 62), (166, 190, 90)])
        px[x, y + 1] = (84, 118, 66)


def pond():
    drawing, d = layer()
    box(d, RIGHT(5), 198, RIGHT(150), 222, (96, 138, 160))
    box(d, RIGHT(5), 196, RIGHT(150), 198, STONE)
    box(d, RIGHT(5), 223, RIGHT(150), 226, STONE)
    for x in range(RIGHT(9), W, 15):
        for y in range(200, 214, 3):
            box(d, x, y, x + 2 + (y // 3) % 2, y, (182, 184, 176))
    for _ in range(90):
        x, y = rnd.randrange(RIGHT(6), W - 8), rnd.randrange(202, 221)
        box(d, x, y, x + rnd.randrange(2, 8), y,
            rnd.choice([(148, 188, 196), (74, 112, 140), (236, 214, 188)]))
    stamp(drawing)


def wall():
    drawing, d = layer()
    box(d, 0, 192, LEFT(0), 227, BRICK)
    for row, y in enumerate(range(192, 228, 5)):
        box(d, 0, y, LEFT(0), y, BRICK_DARK)
        for x in range((row % 2) * 5, LEFT(0), 10):
            box(d, x, y, x, y + 4, BRICK_DARK)
    box(d, 0, 187, LEFT(0), 191, STONE)
    box(d, 0, 228, LEFT(0), 230, STONE_DARK)
    stamp(drawing)


def path():
    drawing, d = layer()
    box(d, 0, 228, W, 258, (228, 172, 138))
    d.rectangle([MARGIN, 0, MARGIN + GAME - 1, H], fill=(0, 0, 0, 0))
    stamp(drawing)


def bougainvillea(cx, cy, rx, ry):
    foliage(cx, cy, rx, ry, LEAVES)
    px = img.load()
    for _ in range(rx * 4):
        x, y = int(cx + rnd.gauss(0, rx * 0.45)), int(cy + rnd.gauss(-3, ry * 0.4))
        if 0 <= x < MARGIN - 8 and 0 <= y < H - 2:
            colour = rnd.choice([(232, 76, 148), (244, 126, 178), (190, 48, 128)])
            for a, b in ((0, 0), (1, 0), (0, 1)):
                px[x + a, y + b] = colour


def pillar(x):
    """A brick pillar between the campus and the game."""
    drawing, d = layer()
    box(d, x, 0, x + 7, H, BRICK)
    box(d, x, 0, x + 1, H, BRICK_LIGHT)
    box(d, x + 6, 0, x + 7, H, BRICK_DARK)
    for y in range(3, H, 6):
        box(d, x, y, x + 7, y, BRICK_DARK)
        joint = x + (3 if y % 12 == 3 else 5)
        box(d, joint, y, joint, y + 5, BRICK_DARK)
    for y in range(30, H, 70):
        box(d, x - 1, y, x + 8, y + 6, STONE)
        box(d, x - 1, y + 5, x + 8, y + 6, STONE_DARK)
    stamp(drawing)


def scene():
    """Back to front."""
    for x in range(-10, W, 13):
        foliage(x, 182 + rnd.randint(-6, 6), 12, 12, HAZE)

    tower(LEFT(148), LEFT(112), 128)
    tower(LEFT(108), LEFT(68), 108)
    tower(LEFT(30), LEFT(8), 76)
    tower(LEFT(58), LEFT(34), 98)
    palm(LEFT(62), 212, 82, -6)
    foliage(LEFT(92), 190, 26, 20, LEAVES)
    foliage(LEFT(136), 182, 24, 26, LEAVES)

    concrete_tower(RIGHT(36))
    library(RIGHT(5), RIGHT(138))
    foliage(RIGHT(140), 172, 24, 30, LEAVES)

    ground()
    pond()
    sculpture(RIGHT(30))
    wall()
    path()
    bougainvillea(LEFT(78), 242, 20, 18)
    bougainvillea(LEFT(114), 262, 26, 14)
    foliage(RIGHT(118), 258, 30, 16, LEAVES)
    pillar(MARGIN - 8)
    pillar(MARGIN + GAME)


def nearest(colour):
    """The palette colour that looks closest."""

    def distance(p):
        red = (colour[0] + p[0]) / 2
        dr, dg, db = (colour[i] - p[i] for i in range(3))
        return (2 + red / 256) * dr * dr + 4 * dg * dg + (2 + (255 - red) / 256) * db * db

    return min(PALETTE, key=distance)


def posterise():
    """Halves the picture and gives it the speckle of the backdrop, a posterised photo.
    The sky stays flat."""
    small = img.resize((W // 2, H // 2), Image.BOX)
    px = small.load()
    speckle = random.Random(3)
    for y in range(small.height):
        for x in range(small.width):
            colour = px[x, y]
            if colour != SKY:
                n = speckle.gauss(0, 14)
                colour = tuple(max(0, min(255, v + n)) for v in colour)
            px[x, y] = nearest(colour)
    return small


# The peacock and the cycle would blur if shrunk, so they are drawn at the final size.
PEACOCK = """
..L.L.L.................
...LLL..................
....BB..................
..YYBWBB................
....BBBB................
.....BB.................
.....BBB................
.....BBBB...............
....BBBBBBBTT...........
....BBBBBBBTTTTTT.......
.....BBBBBTTGTTYTTTT....
.......BBTTTTTTTTGTTTT..
........K.KTTTYTTTTTYTT.
........K.K....TTTGTTTTT
.......KK.KK.......TTTT.
""".split()
FEATHERS = {
    "B": (52, 133, 157), "L": (126, 196, 193), "T": (23, 67, 75), "G": (192, 199, 65),
    "Y": (228, 148, 58), "K": (31, 14, 28), "W": (245, 237, 186),
}


def peacock():
    bird = Image.new("RGBA", (len(PEACOCK[0]), len(PEACOCK)))
    for y, row in enumerate(PEACOCK):
        for x, key in enumerate(row):
            if key != ".":
                bird.putpixel((x, y), FEATHERS[key] + (255,))
    return bird


def cycle():
    bike = Image.new("RGBA", (26, 19))
    d = ImageDraw.Draw(bike)
    frame, tyre = (138, 51, 87, 255), (31, 14, 28, 255)
    for x in (6, 19):
        d.ellipse([x - 5, 8, x + 5, 18], outline=tyre)
    rear, crank, saddle, head, front = (6, 13), (12, 13), (9, 6), (17, 7), (19, 13)
    for tube in ((rear, crank), (crank, saddle), (rear, saddle), (crank, head), (saddle, head),
                 (head, front)):
        d.line(tube, fill=frame)
    d.line([head, (16, 3), (19, 2)], fill=tyre)
    d.line([(7, 5), (11, 5)], fill=tyre)
    return bike


def main():
    scene()
    small = posterise()
    for sprite, at in ((peacock(), (RIGHT(0) // 2 + 5, 109)), (cycle(), (LEFT(0) // 2 - 29, 108))):
        small.paste(sprite, at, sprite)
    dimmed = small.point([round(v + (tint - v) * DIM) for tint in INK for v in range(256)])
    dimmed.save(OUT, optimize=True)
    print(OUT, dimmed.size)


if __name__ == "__main__":
    main()
