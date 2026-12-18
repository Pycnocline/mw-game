"""Isometric cube icons composed from a block's own tiles."""
from pack_palette import TILE, new_tile

SHADE = {"left": 0.82, "right": 0.62}


def shade(px, k):
    return (int(px[0] * k), int(px[1] * k), int(min(255, px[2] * k + 8)), px[3])


def iso_cube(top, left, right=None):
    right = right or left
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            a, b = (x - 7.5) / 8, (y - 4) / 4
            if abs(a) + abs(b) <= 1:
                px = top.getpixel((int(((a + b) / 2 + 0.5) * 15.99), int(((b - a) / 2 + 0.5) * 15.99)))
                img.putpixel((x, y), px)
                continue
            y0 = 8 - 4 * abs(a)
            if y0 <= y < y0 + 8 and y > 3.5:
                side, k = (left, "left") if x < 8 else (right, "right")
                u = int((x % 8 + (0 if x < 8 else 0)) * 2) % 16
                v = int((y - y0) * 2) % 16
                px = side.getpixel((u, v))
                if px[3]:
                    img.putpixel((x, y), shade(px, SHADE[k]))
    return img
