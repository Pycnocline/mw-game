"""Workbench, furnace, torch and ladders: tiles and box models of the everyday props.

Boxes are in 1/16 units, multiples of 0.5, drawn facing north. A box face shows the
part of its tile the box covers, so tiles are painted with the model in mind. The flat
`faces` stay as the look where models are off. Tiles are 16-native pixel art."""
from pack_chests import mix, rim
from pack_palette import RAMPS, TILE, centered, h, new_tile, pick, ramp
from pack_terrain import plank_color

WOOD, STEEL, SLATE, AMBER = RAMPS["wood"], RAMPS["steel"], RAMPS["slate"], RAMPS["amber"]
LEG = ramp("#33211f", "#4a2f27", "#5f3e30", "#76503b", "#8e6549")
SOOT = ramp("#17151c", "#211e27", "#2d2933")
FIRE = ramp("#1d1518", "#5a1f12", "#b5501a", "#f0962c", "#ffd873")
MODEL_ICONS = ("workbench", "furnace")  # item icons that show the model
FLAT_ICONS = ("ladder_wood", "rope_ladder")  # thin things read better from the front
FIRE_LIGHT = {"level": 14, "color": "#ffb25a"}


def _tile(color):
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            img.putpixel((x, y), color(x, y))
    return img


def _bench_top(x, y):
    c = pick(WOOD, 0.62 + centered(h(x // 4, y, 81), 0.25)) if y % 5 else pick(WOOD, 0.3)
    return rim(c, x, y, 0, 0, 16, 16)


def _bench_edge(x, y):
    return rim(pick(WOOD, 0.55 + centered(h(x // 3, y, 82), 0.3)), x, y, 0, 0, 16, 3)


def _bench_leg(x, y):
    return pick(LEG, 0.55 + (0.2 if x in (1, 12) else -0.15 if x in (3, 14) else 0) + centered(h(x, y // 3, 83), 0.2))


def _bench_drawer(x, y):
    if y == 5 and x in (7, 8):
        return pick(STEEL, 0.8)  # the pull
    return rim(pick(WOOD, 0.42 + centered(h(x // 3, y, 84), 0.2)), x, y, 3, 3, 13, 8)


def _bench_side(x, y):
    """The whole bench seen flat: top edge, drawer and the two legs."""
    if y < 3:
        return _bench_edge(x, y)
    if x in (1, 2, 3, 12, 13, 14):
        return _bench_leg(x, y)
    return _bench_drawer(x, y) if y < 8 else pick(SOOT, h(x, y, 85))


def _masonry(x, y):
    """Dressed stone in a running bond, lit along the top of each course."""
    row = y // 4
    along = x + row % 2 * 4
    if y % 4 == 3 or along % 8 == 7:
        return pick(SLATE, 0.12)
    v = 0.5 + centered(h(along % TILE // 8, row, 95), 0.3) + (0.18 if y % 4 == 0 else 0)
    return pick(SLATE, v + centered(h(x, y, 96), 0.2))


def _embers(x, y):
    return pick(FIRE, max(0.0, (y - 5) / 8 + centered(h(x, y // 2, 98), 0.6)))


def _furnace_front(x, y):
    if 4 <= x < 12 and 7 <= y < 13:
        return pick(STEEL, 0.6) if x in (5, 10) and y >= 9 else _embers(x, y)
    return _masonry(x, y)


def _stick(x, y):
    return pick(WOOD, 0.45 + (0.2 if x % 2 else -0.1) + centered(h(x, y, 99), 0.3))


def _flame(x, y):
    return pick(AMBER, 0.62 + centered(h(x, y, 100), 0.5) + (6 - y) * 0.05)


def _rung(x, y):
    return pick(WOOD, 0.55 + centered(h(x // 2, y, 101), 0.4))


def _rope(x, y):
    straw = RAMPS["sand"]
    return pick(straw, 0.35 + (0.35 if (x + y) % 3 == 0 else 0) + centered(h(x, y, 102), 0.2))


def _ladder_flat(rail, rung):
    """A clear tile with two rails and four rungs, the ladder seen from the front."""
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            if x in (2, 3, 12, 13):
                img.putpixel((x, y), rail(x, y))
            elif y % 4 == 1 and 1 <= x < 15:
                img.putpixel((x, y), rung(x, y))
            elif y % 4 == 2 and 1 <= x < 15:
                img.putpixel((x, y), mix(rung(x, y), (20, 16, 34), 0.35))
    return img


def prop_tiles():
    return {"workbench_top": _tile(_bench_top), "workbench_side": _tile(_bench_side),
            "workbench_edge": _tile(_bench_edge), "workbench_leg": _tile(_bench_leg),
            "workbench_drawer": _tile(_bench_drawer), "bench_board": _tile(lambda x, y: plank_color(WOOD, x, y, 63)),
            "furnace_side": _tile(_masonry), "furnace_front": _tile(_furnace_front), "furnace_fire": _tile(_embers),
            "soot": _tile(lambda x, y: pick(SOOT, h(x, y, 97))),
            "iron_bar": _tile(lambda x, y: pick(STEEL, 0.62 + centered(h(x, y, 85), 0.3))),
            "torch_stick": _tile(_stick), "torch_flame": _tile(_flame),
            "ladder_wood": _ladder_flat(_rung, _rung), "ladder_rail": _tile(_rung),
            "rope_ladder": _ladder_flat(_rope, _rung), "rope": _tile(_rope)}


def _box(lo, hi, faces):
    return {"from": lo, "to": hi, "faces": {"all": faces} if isinstance(faces, str) else faces}


def _workbench():
    drawer = {"all": "bench_board", "front": "workbench_drawer", "south": "workbench_drawer"}
    legs = [_box([x, 0, z], [x + 3, 13, z + 3], "workbench_leg") for x in (1, 12) for z in (1, 12)]
    return [_box([0, 13, 0], [16, 16, 16], {"all": "workbench_edge", "up": "workbench_top", "down": "bench_board"}),
            *legs, _box([3, 8, 1.5], [13, 13, 14.5], drawer), _box([2, 2, 2], [14, 3.5, 14], "bench_board")]


def _furnace():
    stone = "furnace_side"
    return [_box([0, 0, 0], [16, 3, 16], stone),
            _box([1, 3, 1], [4, 9, 15], stone), _box([12, 3, 1], [15, 9, 15], stone),
            _box([4, 3, 6], [12, 9, 15], {"all": stone, "front": "furnace_fire"}),
            _box([1, 9, 1], [15, 13, 15], stone), _box([0, 13, 0], [16, 14.5, 16], stone),
            _box([4, 14.5, 4], [12, 16, 12], {"all": stone, "up": "soot"}),
            _tongue([4.5, 3, 4.5], [7.5, 6.5, 5.5]), _tongue([8, 3, 4.5], [11, 6, 5.5]),
            *[_box([x, 3, 2], [x + 1, 7, 3], "iron_bar") for x in (5.5, 9.5)]]


def _tongue(lo, hi, faces="torch_flame"):
    return {**_box(lo, hi, faces), "flame": True}


def _torch(leaning):
    boxes = [_box([7, 0, 7], [9, 9, 9], "torch_stick"), _box([6.5, 8, 6.5], [9.5, 9, 9.5], "iron_bar"),
             _tongue([6.5, 9, 6.5], [9.5, 12, 9.5]), _tongue([7.5, 12, 7.5], [8.5, 13.5, 8.5])]
    for box in boxes if leaning else ():  # out of the north wall
        box["tilt"] = {"dir": "south", "deg": 25, "pivot": [8, 0, 8], "shift": [0, 3, -5.5]}
    return boxes


def _ladder(rail, width):
    rails = [_box([x, 0, 14], [x + width, 16, 14 + width], rail) for x in (2, 14 - width)]
    return rails + [_box([1, y, 13], [15, y + 1.5, 14], "ladder_rail") for y in (1.5, 5.5, 9.5, 13.5)]


def prop_blocks():
    b = {"workbench": {"model": "faces", "faces": {"up": "workbench_top", "down": "bench_board", "side": "workbench_side"},
                       "parts": {"boxes": _workbench()}},
         "furnace": {"model": "faces", "faces": {"front": "furnace_front", "side": "furnace_side", "up": "furnace_side",
                                                 "down": "furnace_side"}, "parts": {"boxes": _furnace()}}}
    # The torch is a five-variant family: north, east, south, west wall and floor.
    # Wall variants are authored on the north wall and turned.
    for turns, label in enumerate(("north", "east", "south", "west", "floor")):
        parts = {"boxes": _torch(label != "floor")}
        if 0 < turns < 4:
            parts["rotate_y"] = turns
        b["torch_" + label] = {"model": "faces", "render": "cutout", "faces": {"all": "torch"},
                               "light": dict(FIRE_LIGHT), "parts": parts}
    # The wooden ladder turns with the player, so the game owns its shape (mw-sandbox `construction`).
    b["rope_ladder"] = {"feature": "factory", "model": "faces", "render": "cutout", "faces": {"all": "rope_ladder"},
                        "parts": {"boxes": _ladder("rope", 1)}}
    return b
