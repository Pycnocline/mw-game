"""The still body of a rig as plain geometry the game can bump into.

`parts` turns the solids of a rig into prisms: a box or a disc pulled along one axis. `pieces` cuts one of them
into boxes cell by cell, by the same rule as `crates/mw-machine/src/machine_shapes.rs`; here it only tells which cells
a part really enters. What a solid is for is said in the rig itself, with `"use"`:

- nothing: solid, as big as it looks;
- `"climb"`: solid, and a player pressed against it climbs;
- `"trim"`: only there to be seen.

Parts that travel or shake never block anybody, but the crosshair still finds them where they rest."""
import math

B = 16
STRIP = 2
HUG = 1  # a part this close to the wall of a cell does not claim it


def spun_drums(rig):
    """The drums that only turn about their own axis, and are there while the machine stands still too."""
    for g in rig["groups"]:
        ops = g.get("ops", [])
        if ops and all("spin" in op for op in ops) and "idle" in g.get("when", ["idle"]):
            spin = ops[0]["spin"]
            for s in g["solids"]:
                if "drum" in s and "turn" not in s and s["drum"]["axis"] == spin["axis"]:
                    across = [k for k in range(3) if k != "xyz".index(spin["axis"])]
                    if all(abs(s["drum"]["at"][k] - spin["pivot"][k]) < .1 for k in across):
                        yield s


def still(rig):
    return [s for g in rig["groups"] if not g.get("ops") and "when" not in g for s in g["solids"]]


def moving(rig):
    """What travels, shakes or swings while also being there when the machine stands still, where it rests."""
    drums = [id(s) for s in spun_drums(rig)]
    return [s for g in rig["groups"] if g.get("ops") and "idle" in g.get("when", ["idle"]) for s in g["solids"] if id(s) not in drums]


def prism(solid):
    """`(kind, axis, start, end, cut)`; the cut is `("b", u, v, half u, half v, deg)` or `("d", u, v, radius, hollow)`."""
    kind, turn = "c" if solid.get("use") == "climb" else "s", solid.get("turn")
    if "drum" in solid:
        d = solid["drum"]
        a = "xyz".index(d["axis"])
        u, v = (a + 1) % 3, (a + 2) % 3
        if not turn or turn["axis"] == d["axis"]:
            at = list(d["at"])
            if turn:
                at = around(turn, at)
            return kind, a, *d["span"], ("d", at[u], at[v], d["radius"], d["hollow"])
        # A leaning drum: a box a little slimmer than the drum.
        lo, hi, r = [0, 0, 0], [0, 0, 0], d["radius"] * .9
        lo[a], hi[a] = d["span"]
        for k in (u, v):
            lo[k], hi[k] = d["at"][k] - r, d["at"][k] + r
    else:
        lo, hi = solid["box"][:3], solid["box"][3:]
    a = "xyz".index(turn["axis"]) if turn else 1
    u, v = (a + 1) % 3, (a + 2) % 3
    mid = [(p + q) / 2 for p, q in zip(lo, hi)]
    if turn:
        mid = around(turn, mid)
    return kind, a, lo[a], hi[a], ("b", mid[u], mid[v], (hi[u] - lo[u]) / 2, (hi[v] - lo[v]) / 2, turn["deg"] if turn else 0)


def around(turn, p):
    a, i = math.radians(turn["deg"]), "xyz".index(turn["axis"])
    j, k = (i + 1) % 3, (i + 2) % 3
    out, c = list(p), turn["pivot"]
    u, v = p[j] - c[j], p[k] - c[k]
    out[j], out[k] = c[j] + u * math.cos(a) - v * math.sin(a), c[k] + u * math.sin(a) + v * math.cos(a)
    return out


def parts(rig):
    return [prism(s) for s in [*still(rig), *spun_drums(rig)] if s.get("use") != "trim"]


def chords(cut, v):
    """Where the line at `v` runs inside the cut."""
    if cut[0] == "d":
        _, mu, mv, radius, hollow = cut
        far, near = (math.sqrt(max(0, r * r - (v - mv) ** 2)) for r in (radius, hollow))
        return [(mu - far, mu + far)] if near == 0 else [(mu - far, mu - near), (mu + near, mu + far)]
    _, mu, mv, hu, hv, deg = cut
    s, c = math.sin(math.radians(deg)), math.cos(math.radians(deg))
    lo, hi, v = -math.inf, math.inf, v - mv
    for slope, at, half in ((c, v * s, hu), (-s, v * c, hv)):
        if abs(slope) < 1e-4:
            if abs(at) > half:
                return []
            continue
        a, b = sorted(((-half - at) / slope, (half - at) / slope))
        lo, hi = max(lo, a), min(hi, b)
    return [(mu + lo, mu + hi)] if lo < hi else []


def spread(lo, hi):
    return range(math.floor((lo + 1e-3) / B), math.ceil((hi - 1e-3) / B))


def pieces(part):
    """`(cell, low corner, high corner)` for every box of the part, corners counted inside the cell."""
    _, a, start, end, cut = part
    u, v = (a + 1) % 3, (a + 2) % 3
    if cut[0] == "b":
        s, c = math.sin(math.radians(cut[5])), math.cos(math.radians(cut[5]))
        half = cut[3] * abs(s) + cut[4] * abs(c)
    else:
        half = cut[3]
    step = B if cut[0] == "b" and cut[5] % 90 == 0 else STRIP
    at, high = cut[2] - half, cut[2] + half
    while at < high - 1e-3:
        to = min(high, (math.floor((at + 1e-3) / step) + 1) * step)
        for near, far in chords(cut, (at + to) / 2):
            for i in spread(start, end):
                for j in spread(near, far):
                    cell, lo, hi = [0] * 3, [0] * 3, [0] * 3
                    for axis, n, p, q in ((a, i, start, end), (u, j, near, far), (v, math.floor((at + to) / 2 / B), at, to)):
                        cell[axis], lo[axis], hi[axis] = n, max(0, p - n * B), min(B, q - n * B)
                    yield tuple(cell), lo, hi
        at = to


def entered(rig):
    """The cells some part really reaches into, not just brushes along the wall of."""
    w, h, d = rig["size"]
    out = set()
    for part in parts(rig):
        for (x, y, z), lo, hi in pieces(part):
            if 0 <= x < w and 0 <= y < h and 0 <= z < d and all(q > HUG and p < B - HUG for p, q in zip(lo, hi)):
                out.add((x, y, z))
    return out


def number(n):
    return f"{round(n, 2):g}"


def written(rig):
    """The parts one a line, as `data/shapes/` keeps them; a part said twice is kept once."""
    loose = [("m", *prism(s)[1:]) for s in moving(rig) if s.get("use") != "trim"]
    rows = [f"{kind} {'xyz'[a]} {cut[0]} {' '.join(map(number, (start, end, *cut[1:])))}" for kind, a, start, end, cut in [*parts(rig), *loose]]
    return list(dict.fromkeys(rows))
