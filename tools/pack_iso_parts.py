"""Item icons of box models, seen from the same corner as the cube icons of `pack_iso`.

Each pixel follows one sight line through the boxes and takes the first solid texel,
so an icon shows the real shape of the block. Tilts and quarter turns are ignored:
models are authored facing north and shown that way."""
from PIL import Image

from pack_iso import SHADE, shade
from pack_palette import TILE

FACES = {"up": ("up", "all"), "front": ("front", "north", "side", "all"), "west": ("west", "side", "all")}
FAR = 64  # a start point well outside the block


def _hits(boxes, sx, sy):
    """(distance, box, face, point) for every box on the sight line through a pixel."""
    x, z = -FAR, 2 * (sx - TILE / 2) - FAR
    start = (x, (4 * (TILE - sy) - x - z) / 2, z)
    for box in boxes:
        lo, hi = box["from"], box["to"]
        # The line runs along (1, -1, 1): it enters through the west, top and north planes.
        enter = {"west": lo[0] - start[0], "up": start[1] - hi[1], "front": lo[2] - start[2]}
        leave = min(hi[0] - start[0], start[1] - lo[1], hi[2] - start[2])
        face = max(enter, key=enter.get)
        t = enter[face]
        if t < leave:
            yield t, box, face, (start[0] + t, start[1] - t, start[2] + t)


def _texel(tile, face, point):
    x, y, z = point
    u, v = {"up": (x, z), "front": (TILE - x, TILE - y), "west": (z, TILE - y)}[face]
    k = tile.width / TILE
    return tile.getpixel((min(tile.width - 1, max(0, int(u * k))), min(tile.width - 1, max(0, int(v * k)))))


def iso_parts(boxes, tile_of, size=TILE):
    """An icon `size` pixels wide; `tile_of(name)` returns a square tile image."""
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    k = TILE / size
    for py in range(size):
        for px in range(size):
            for _, box, face, point in sorted(_hits(boxes, (px + 0.5) * k, (py + 0.5) * k), key=lambda hit: hit[0]):
                name = next((box["faces"][f] for f in FACES[face] if f in box["faces"]), None)
                tile = tile_of(name) if name else None
                color = _texel(tile, face, point) if tile else (0, 0, 0, 0)
                if color[3]:
                    lit = {"up": 1.0, "front": SHADE["left"], "west": SHADE["right"]}[face]
                    img.putpixel((px, py), color if lit == 1.0 else shade(color, lit))
                    break
    return img
