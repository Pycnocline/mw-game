"""Isometric cube icons composed from a block's own tiles. The icon is as wide as
the tiles are (a 16 px tile gives a 16 px icon, a 64 px tile a 64 px icon), and
above 16 px it is drawn at twice the size and averaged down so the diamond edge
is smooth."""
from PIL import Image

from pack_palette import TILE

SHADE = {"left": 0.82, "right": 0.62}


def shade(px, k):
    return (int(px[0] * k), int(px[1] * k), int(min(255, px[2] * k + 8)), px[3])


def _render(top, left, right, size):
    """One pass at `size` pixels, with the same geometry at every size."""
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    k = TILE / size
    tw = top.width
    for y in range(size):
        for x in range(size):
            xd, yd = (x + 0.5) * k - 0.5, (y + 0.5) * k - 0.5  # design coordinates, equal to x, y at 16
            a, b = (xd - 7.5) / 8, (yd - 4) / 4
            if abs(a) + abs(b) <= 1:
                u = min(tw - 1, int(((a + b) / 2 + 0.5) * (tw - 0.01)))
                v = min(tw - 1, int(((b - a) / 2 + 0.5) * (tw - 0.01)))
                img.putpixel((x, y), top.getpixel((u, v)))
                continue
            y0 = 8 - 4 * abs(a)
            if y0 <= yd < y0 + 8 and yd > 3.5:
                side, kind = (left, "left") if xd < 8 else (right, "right")
                sw = side.width
                u = int((xd % 8) / 8 * sw) % sw
                v = int((yd - y0) / 8 * sw) % sw
                px = side.getpixel((u, v))
                if px[3]:
                    img.putpixel((x, y), shade(px, SHADE[kind]))
    return img


def iso_cube(top, left, right=None):
    right = right or left
    size = top.width
    if size <= TILE:
        return _render(top, left, right, size)
    return _render(top, left, right, size * 2).resize((size, size), Image.BOX)
