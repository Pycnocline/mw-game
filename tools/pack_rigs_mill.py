"""The plate mill as the game builds it: four machines set down whole, side by side.

Each piece is made of the full-size parts in `pack_rigs_works`, moved two blocks south so there is a walkway
two people can pass on along the front. The strip is a rig of its own, one for each number of stands, drawn from the
west end of the whole line."""
from pack_rig_kit import box, group, rig
from pack_rigs_works import B, DECK, cooling, coiler, furnace, rail, rail_z, stand, strip, table

FURNACE, STAND, COOLING, COILER = 20, 6, 12, 18  # blocks along the line
HUB = 112  # where the coiler winds, from its west edge
BACK = 2 * B  # how far the machines stand behind the front edge
STANDS = (1, 2, 3)


def moved(g, by):
    """The same group standing `by` units further along."""
    def solid(s):
        s = dict(s)
        if "box" in s:
            s["box"] = [v + by[i % 3] for i, v in enumerate(s["box"])]
        else:
            d = s["drum"]
            i = "xyz".index(d["axis"])
            s["drum"] = {**d, "at": [v + b for v, b in zip(d["at"], by)], "span": [v + by[i] for v in d["span"]]}
        if "turn" in s:
            s["turn"] = {**s["turn"], "pivot": [v + b for v, b in zip(s["turn"]["pivot"], by)]}
        return s

    def op(o):
        return {k: {**v, "pivot": [p + b for p, b in zip(v["pivot"], by)]} if "pivot" in v else v for k, v in o.items()}

    out = {**g, "solids": [solid(s) for s in g["solids"]]}
    if "ops" in g:
        out["ops"] = [op(o) for o in g["ops"]]
    return out


def walkway(wide, deep, west=False, east=False):
    """The operator's side: a steel deck two blocks up over the whole length, on legs, with a rail."""
    L, home = wide * B, wide // 2 * B
    legs = [box(x, 0, z, x + 3, DECK - 2, z + 3, "gray") for x in range(3, L, 43) for z in (3, deep - 8)]
    ends = [r for shut, x in ((west, 1), (east, L - 1)) if shut for r in rail_z(2, deep, x, DECK)]
    return group([box(0, DECK - 2, 0, L, DECK, deep, "vent"), box(0, DECK - 5, 0, L, DECK - 2, 2, "gray"), box(0, DECK - 5, deep - 2, L, DECK - 2, deep, "gray"), *legs, *rail(0, L, 1.4, DECK), *ends,
                  # the cabinet under the deck where the machine is wired up
                  box(home + 1, 0, 1, home + 15, DECK - 5, 15, "white"), box(home + 3, 5, .4, home + 13, 13, 1, "vent_white"), box(home + 3, 16, .4, home + 13, 24, 1, "screen", glow=True)])


def pumps():
    """Water pumps along the back of the cooling section, up to the last row of cells it stands on."""
    return group([s for x in (32, 112) for s in (box(x, 0, 209, x + 48, 30, 223, "green_rivet"), box(x - 1, 30, 208.4, x + 49, 33, 223.6, "graphite"), box(x + 6, 8, 222.4, x + 42, 24, 223.8, "vent"))])


def piece(size, deck, *parts, back=()):
    """`parts` are pairs of a rig and how far east it stands; `back` is already in the piece's own coordinates."""
    groups = [moved(g, (x, 0, BACK)) for r, x in parts for g in r["groups"]]
    return rig(size, [deck], groups, *back)


def line(stands):
    """The strip of a line with so many stands."""
    first = FURNACE * B
    bites = [first + STAND * B * k + 48 for k in range(stands)]
    cool = first + STAND * B * stands
    thick = {1: (13, 2.6), 2: (13, 6, 2.6), 3: (13, 7.5, 4.4, 2.6)}[stands]
    marks = [192, *bites, cool + 72]
    glow = ["hot"] * stands + ["dull"]
    spans = [(a, b, h, tex) for a, b, h, tex in zip(marks, marks[1:], thick, glow)]
    last = cool + COOLING * B + HUB
    out = strip((*spans, (cool + 72, last, 2.6, "steel")))
    return rig((out["size"][0], 5, 10), [moved(g, (0, 0, BACK)) for g in out["groups"]])


RIGS = {
    "mill_furnace": lambda: piece((FURNACE, 9, 14), walkway(FURNACE, 64, west=True), (furnace(), 0), (table(), 14 * B)),
    "mill_stand": lambda: piece((STAND, 12, 23), walkway(STAND, 61), (stand(), 0)),
    "mill_cooling": lambda: piece((COOLING, 9, 14), walkway(COOLING, 66), (table(), 0), (table(), 6 * B), (cooling(), 0), back=[pumps()]),
    "mill_coiler": lambda: piece((COILER, 8, 16), walkway(COILER, 64, east=True), (coiler(), 0)),
    **{f"mill_strip_{n}": lambda n=n: line(n) for n in STANDS},
}
BLOCKS = {
    "press_t5": "mill_stand", "mill_stand": "mill_stand", "mill_furnace": "mill_furnace", "mill_cooling": "mill_cooling",
    "mill_coiler": "mill_coiler",
}
# the steel on a finished plate line; `client/play/src/rig_stands/lines.rs` picks by length
LOOSE = ("mill_strip_1", "mill_strip_2", "mill_strip_3")
CELLS = "shape"
