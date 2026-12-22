"""Surface kinds of natural ground: rock, soil, sand and snow. Same contract as `pack_surface_kinds`.

The classic drawings of these are color noise and the modern ones are plain fields, so neither gives
heights directly: noise would come out as single specks and a plain field as a blank wall. The relief
here is made of broad steps that tile, and a few pixels glint, at places that differ between tiles."""
import math

from pack_palette import h as hash01
from pack_palette import vnoise_f
from pack_surface_kinds import FACE, Art, patches


def _glint(art, count):
    """Test for the `count` pixels that glint: mica, ice crystals, quartz grains. Never at the tile's border,
    where a glint would repeat along the edge of every block."""
    seed, k = art.seed(), max(1, art.w // 16)
    inside = sorted((hash01(x, y, seed), x, y) for x in range(1, 15) for y in range(1, 15))
    spots = {(x, y) for _, x, y in inside[:count]}
    return lambda x, y: (x // k, y // k) in spots


def _crumb(art, seed):
    """Fine roughness in three steps, 0 to 1, in clumps of a few pixels."""
    k = 16 / art.w
    return lambda x, y: round(2 * max(0, min(1, vnoise_f(x * k, y * k, seed, 1 if art.w > 16 else 2) * 1.4 - 0.2))) / 2


def rock(depth, smooth, glint=4):
    """Worn rock. At 16 px the color noise is averaged and cut into broad terraces, darker ones lower.
    A larger tile is drawn with cracks: they sink a little, and the faces between them are rough."""
    def kind(tile):
        art = Art(tile)
        w, h, shiny = art.w, art.h, _glint(art, glint)
        if w > 16:
            edge, crumb = art.sorted[0] + (art.sorted[-1] - art.sorted[0]) * 0.3, _crumb(art, 931)

            def fine(x, y):
                if art.light[y][x] <= edge:
                    return smooth * 0.6, 0, 0, FACE - depth * 0.55
                return 200 if shiny(x, y) else smooth + 34 * (1 - crumb(x, y)), 0, 0, FACE - depth * 0.13 * crumb(x, y)
            return art.paint(fine)
        flat = [[art.low if v is None else v for v in row] for row in art.light]
        soft = {(x, y): sum(flat[(y + k // 3 - 1) % h][(x + k % 3 - 1) % w] for k in range(9)) for y in range(h) for x in range(w)}
        order, level = sorted(soft.values()), dict.fromkeys(soft, 0)
        for share in (0.5, 0.33, 0.17):
            cells = [at for at, v in soft.items() if v < order[int(len(order) * share)]]
            for group in patches(cells, w, h):
                if len(group) >= 4:
                    for at in group:
                        level[at] += 1 / 3

        def pixel(x, y):
            down = level[x, y]
            return 200 if down < 0.4 and shiny(x, y) else smooth + 44 * (1 - down), 0, 0, FACE - depth * down
        return art.paint(pixel)
    return kind


def soil(depth, smooth, wet=0.0):
    """Earth: crumbs, and the drawn pits and roots a step deeper. The lowest `wet` share of it is wet.
    A tile finer than 16 px is a plain field with a few pebbles, so its crumbs change only the polish."""
    def kind(tile):
        art = Art(tile)
        rank, crumb = art.rank(3), _crumb(art, 937)
        puddle = art.sorted[int(len(art.sorted) * wet)] if wet else -1

        def pixel(x, y):
            if art.light[y][x] < puddle:
                return 215, 0, 0, FACE - depth
            c = crumb(x, y)
            return smooth + 24 * (1 - c), 0, 0, FACE - depth * (0.6 * c * (art.w <= 16) + 0.4 * (rank[y][x] == 0))
        return art.paint(pixel)
    return kind


def ripples(depth, smooth, glint=6):
    """Wind ripples of sand, two to a block, bent so that they do not look ruled. The slope is spread over
    many tiny steps: the renderer draws the wall of every step, and a tall one would show as a line."""
    def kind(tile):
        art, k = Art(tile), 16 / tile.width
        shiny = _glint(art, glint)

        def pixel(x, y):
            bend = 5 * vnoise_f(x * k, y * k, 941, 8) + 2 * vnoise_f(x * k, y * k, 942, 4)
            crest = 0.5 + 0.5 * math.sin((y * k + bend) * math.tau / 8)
            return 200 if shiny(x, y) else smooth + 20 * crest, 0, 0, FACE - depth * (1 - crest)
        return art.paint(pixel)
    return kind


def drifts(depth, smooth, glint=9):
    """Soft mounds of snow, or the uneven cast of concrete."""
    def kind(tile):
        art, k = Art(tile), 16 / tile.width
        shiny = _glint(art, glint)

        def pixel(x, y):
            v = 0.75 * vnoise_f(x * k, y * k, 947, 4) + 0.25 * vnoise_f(x * k, y * k, 948, 2)
            up = max(0, min(1, v * 1.6 - 0.3))
            return 220 if shiny(x, y) else smooth + 24 * up, 0, 0, FACE - depth * (1 - up)
        return art.paint(pixel)
    return kind


def studded(host, shine=205):
    """Rock with crystals or metal grains drawn into it: strong colors and the lightest pixels shine."""
    def kind(tile):
        base, art = host(tile).load(), Art(tile)
        light = art.sorted[int(len(art.sorted) * 0.88)]

        def pixel(x, y):
            p = art.px[x, y][:3]
            gem = art.light[y][x] > max(light, 70) or max(p) > 110 and max(p) - min(p) > 0.45 * max(p)
            return (shine, 0, 0, FACE) if gem else base[x, y]
        return art.paint(pixel)
    return kind
