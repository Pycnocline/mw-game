"""Building glass of the survival base: clear and eight dyes, each as a block and a thin pane,
with a line between neighbours (`glass`, `glass_pane`) or joined into one sheet (`sheet_glass`,
`sheet_glass_pane`). Both kinds share their tiles; `joins` in the block table tells them apart."""
from pack_groves import DYES, shades
from pack_iso import iso_cube
from pack_palette import RAMPS, TILE, new_tile

COLORS = ("white", "black", "red", "orange", "yellow", "green", "blue", "purple")
KINDS = {"glass": "line", "sheet_glass": "sheet"}
CLEAR = "#eaf6f2"  # display colour of white light after one block
TINTS = {"white": "#dcdce0", "black": "#4a4c58", "red": "#e0605c", "orange": "#f0a058", "yellow": "#f2dc70",
         "green": "#78c078", "blue": "#7088e0", "purple": "#a880e0"}
BODY = 88  # how solid the coloured body is where light is not traced through it


def _ramp(color):
    fixed = {"white": RAMPS["snow"], "black": RAMPS["coal"], "purple": shades(DYES["violet"])}
    return fixed.get(color) or shades(DYES[color])


def _glass(ramp):
    """A frame, two glints and a faint body in the colour of the dye."""
    img = new_tile()
    img.paste((*ramp[2][:3], BODY), (0, 0, TILE, TILE))
    for i in range(TILE):
        for p in ((i, 0), (i, 15), (0, i), (15, i)):
            img.putpixel(p, ramp[2])
    for k in range(3, 9):
        img.putpixel((k, k - 1), ramp[4])
    for k in range(10, 13):
        img.putpixel((k, k - 4), ramp[3])
    return img


def _edge(ramp):
    img = new_tile()
    img.paste(tuple(ramp[2]), (0, 0, TILE, TILE))
    return img


def glass_tiles():
    out = {"glass_edge": _edge(RAMPS["glass"])}
    for color in COLORS:
        ramp = _ramp(color)
        out[f"glass_{color}"], out[f"glass_edge_{color}"] = _glass(ramp), _edge(ramp)
    return out


def _pane(tile, edge):
    """Two pixels thick: a post that reaches out to its neighbours like a fence."""
    def box(lo, hi):
        sides = {side: tile for side in ("north", "south", "east", "west")}
        return {"from": lo, "to": hi, "faces": {**sides, "up": edge, "down": edge}}
    return {"core": [box([7, 0, 7], [9, 16, 9])], "arm": [box([9, 0, 7], [16, 16, 9])], "fence": True}


def glass_blocks():
    out = {}
    for kind, joins in KINDS.items():
        for color in ("", *COLORS):
            tail = "_" + color if color else ""
            look = {"model": "faces", "render": "translucent", "faces": {"all": "glass" + tail}, "joins": joins,
                    "inside": {"tint": TINTS.get(color, CLEAR)}}
            out[kind + tail] = look
            out[f"{kind}_pane{tail}"] = look | {"parts": _pane("glass" + tail, "glass_edge" + tail)}
    return out


def glass_icons(tile, color=""):
    """Framed glass shows a cross of bars, seamless glass only its outer edge."""
    barred = tile.copy()
    middle = tile.width // 2
    for i in range(tile.width):
        barred.putpixel((middle, i), tile.getpixel((0, i)))
        barred.putpixel((i, middle), tile.getpixel((i, 0)))
    return {"glass" + color: iso_cube(barred, barred), "sheet_glass" + color: iso_cube(tile, tile),
            "glass_pane" + color: barred, "sheet_glass_pane" + color: tile}
