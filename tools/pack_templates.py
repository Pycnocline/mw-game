"""Index templates for composed textures. Red channel is the ramp tone 0..4
(dark to light), alpha is the mask. Drawn procedurally; nothing is traced."""
from PIL import Image

from pack_palette import TILE, h


def blank():
    return Image.new("RGBA", (TILE, TILE), (0, 0, 0, 0))


def put(img, x, y, tone):
    img.putpixel((x, y), (tone, 0, 0, 255))


def ingot():
    img = blank()
    for y in range(6, 12):
        for x in range(2 + (11 - y) // 2, 14 - (y - 6) // 2):
            put(img, x, y, 4 if y == 6 else 3 if y < 9 else 2)
    for x in range(3, 13):
        put(img, x, 12, 0)
    return img


def plate():
    img = blank()
    for y in range(5, 12):
        for x in range(3, 13):
            edge = x in (3, 12) or y in (5, 11)
            put(img, x, y, 4 if y == 5 else 0 if edge else 2)
    return img


def dust():
    img = blank()
    for y in range(7, 13):
        half = 1 + (y - 7) * 6 // 5
        for x in range(8 - half, 8 + half):
            put(img, x, y, 4 if y == 7 or (x + y) % 5 == 0 else 3 if y < 10 else 2)
    for p in ((7, 5), (9, 6), (6, 6)):
        put(img, *p, 4)
    return img


def gear():
    img = blank()
    for y in range(TILE):
        for x in range(TILE):
            d = ((x - 7.5) ** 2 + (y - 7.5) ** 2) ** 0.5
            if 2.2 <= d <= 5.5 or ((x + y) % 4 < 2 and 5.5 <= d <= 7.3):
                put(img, x, y, 3 if y < 8 else 1)
    return img


def rod():
    img = blank()
    for i in range(2, 14):
        put(img, i, 15 - i, 4)
        put(img, i + 1, 15 - i, 2)
        put(img, i, 16 - i, 0) if 16 - i < TILE else None
    return img


def tube():
    """A hollow pipe on the diagonal: a lit upper wall, a shaded lower wall and a dark bore at the open end."""
    img = blank()
    for i in range(3, 13):
        put(img, i, 14 - i, 4)
        put(img, i + 1, 14 - i, 3)
        put(img, i + 1, 15 - i, 2)
        put(img, i + 2, 15 - i, 1)
    for x, y in ((12, 3), (13, 3), (12, 4), (13, 4)):
        put(img, x, y, 0 if (x, y) != (12, 3) else 4)
    return img


def nugget():
    img = blank()
    for y in range(6, 11):
        for x in range(5, 11):
            if (x - 7.5) ** 2 / 9 + (y - 8) ** 2 / 6 < 1:
                put(img, x, y, 4 if y < 8 else 2 if y < 10 else 0)
    return img


def ore_overlay():
    """Veins over a stone tile: blobs of tone 1 to 4 on a transparent layer."""
    img = blank()
    for cy in range(2, TILE, 5):
        for cx in range(2, TILE, 5):
            if h(cx, cy, 401) < 0.62:
                ox, oy = int(h(cx, cy, 403) * 3), int(h(cx, cy, 404) * 3)
                for dy in range(2):
                    for dx in range(2):
                        put(img, (cx + ox + dx) % TILE, (cy + oy + dy) % TILE,
                            4 if (dx, dy) == (0, 0) else 3 if dx + dy == 1 else 2)
    return img


def templates():
    return {"ingot": ingot(), "plate": plate(), "dust": dust(), "gear": gear(),
            "rod": rod(), "tube": tube(), "nugget": nugget(), "ore_overlay": ore_overlay()}
