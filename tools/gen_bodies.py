"""Which cells each machine takes, worked out from its shape: `gen_bodies.py [--check]`.

A cell is taken when the still body fills enough of it, or when it carries a floor to walk on; most
machines of a few blocks simply take their whole box. Each `pack_rigs_<topic>.py` says which (see
`pack_rig_topics`). The game reads the result from `crates/mw-machine/data/bodies/<topic>.txt`: per rig
a heading with the blocks that wear it and its size, then one drawing per layer from the ground up,
north at the top.

Beside it goes `crates/mw-machine/data/shapes/<topic>.txt`: the still parts themselves (see `rig_shapes`), which
the game cuts into the boxes people bump into, stand on and climb."""
import math
import sys
from pathlib import Path

from pack_rig_topics import topics, write_topics
from rig_shapes import entered, written as shape_rows

DATA = Path(__file__).resolve().parent.parent / "crates/mw-machine/data"
OUT, SHAPES = DATA / "bodies", DATA / "shapes"
B = 16
FINE = 4  # samples along each side of a cell
STEP = 3  # `mw_world::body::REACH`
FULL = .16  # share of a cell the body must fill


def swung(turn, p, back=False):
    """Point `p` carried round the solid's own turn, or back again."""
    a = math.radians(-turn["deg"] if back else turn["deg"])
    i = "xyz".index(turn["axis"])
    j, k = (i + 1) % 3, (i + 2) % 3
    out, c = list(p), turn["pivot"]
    u, v = p[j] - c[j], p[k] - c[k]
    out[j], out[k] = c[j] + u * math.cos(a) - v * math.sin(a), c[k] + u * math.sin(a) + v * math.cos(a)
    return out


def holds(solid, x, y, z):
    if "turn" in solid:
        x, y, z = swung(solid["turn"], (x, y, z), back=True)
    if "box" in solid:
        a = solid["box"]
        return a[0] <= x < a[3] and a[1] <= y < a[4] and a[2] <= z < a[5]
    d, p = solid["drum"], (x, y, z)
    i = "xyz".index(d["axis"])
    if not d["span"][0] <= p[i] < d["span"][1]:
        return False
    return math.dist([p[k] for k in range(3) if k != i], [d["at"][k] for k in range(3) if k != i]) < d["radius"]


def extent(solid):
    if "turn" in solid:
        lo, hi = extent({k: v for k, v in solid.items() if k != "turn"})
        ends = [swung(solid["turn"], [(lo, hi)[n >> k & 1][k] for k in range(3)]) for n in range(8)]
        return [min(p[k] for p in ends) for k in range(3)], [max(p[k] for p in ends) for k in range(3)]
    if "box" in solid:
        return solid["box"][:3], solid["box"][3:]
    d = solid["drum"]
    i = "xyz".index(d["axis"])
    r = d["radius"]
    return [d["span"][0] if k == i else d["at"][k] - r for k in range(3)], [d["span"][1] if k == i else d["at"][k] + r for k in range(3)]


def reached(taken, home):
    """The cells the game can trace back to `home`: each step goes down or level, at most three cells a way."""
    seen, todo = {home}, [home]
    while todo:
        x, y, z = todo.pop()
        for at in ((x + i, y + j, z + k) for i in range(-STEP, STEP + 1) for j in range(STEP + 1) for k in range(-STEP, STEP + 1)):
            if at in taken and at not in seen:
                seen.add(at)
                todo.append(at)
    return seen


def joined(taken, home):
    """Adds the fewest cells it can, under the machine, so that every cell can be traced home."""
    taken = taken | {home}
    while left := taken - (seen := reached(taken, home)):
        gap, a, b = min((sum(abs(p - q) for p, q in zip(a, b)), a, b) for b in left for a in seen if a[1] <= b[1])
        n = max(abs(p - q) for p, q in zip(a, b))
        step = [max(-STEP, min(STEP, q - p)) if n > STEP else q - p for p, q in zip(a, b)]
        taken.add(tuple(p + d for p, d in zip(a, step)))
    return taken


def turns_in_place(group):
    """Whether the group only spins, and is there while the machine stands still too."""
    return all("spin" in op for op in group.get("ops", [])) and "idle" in group.get("when", ["idle"])


def cells(rig, turning=False):
    """The taken cells, joined into one body with the home cell at the front, bottom, middle.
    With `turning`, drums that spin in place take their cells as well, so nobody walks through them."""
    size = rig["size"]
    share, floor = {}, {}
    solids = [s for g in rig["groups"] if not g.get("ops") and "when" not in g for s in g["solids"]]
    if turning:
        solids += [s for g in rig["groups"] if g.get("ops") and turns_in_place(g) for s in g["solids"] if "drum" in s]
    for s in solids:
        lo, hi = extent(s)
        for x in range(max(0, int(lo[0] // B)), min(size[0], math.ceil(hi[0] / B))):
            for y in range(max(0, int(lo[1] // B)), min(size[1], math.ceil(hi[1] / B))):
                for z in range(max(0, int(lo[2] // B)), min(size[2], math.ceil(hi[2] / B))):
                    at = (x, y, z)
                    for n in range(FINE ** 3):
                        p = [(c + (n // FINE ** k % FINE + .5) / FINE) * B for k, c in enumerate(at)]
                        if holds(s, *p):
                            share.setdefault(at, set()).add(n)
                    if "box" in s and "turn" not in s and s["box"][4] == (y + 1) * B:
                        a = s["box"]
                        floor[at] = floor.get(at, 0) + max(0, min(a[3], x * B + B) - max(a[0], x * B)) * max(0, min(a[5], z * B + B) - max(a[2], z * B))
    out = {at for at, n in share.items() if len(n) >= FULL * FINE ** 3} | {at for at, n in floor.items() if n >= B * B / 2}
    return joined(out | entered(rig), (size[0] // 2, 0, 0))


def body(module, name):
    """The size and the taken cells of the module's rig `name`."""
    rig, way = module.RIGS[name](), getattr(module, "CELLS", "box")
    w, h, d = rig["size"]
    if way == "box":
        gaps = getattr(module, "GAPS", {}).get(name, ())
        return rig["size"], {(x, y, z) for x in range(w) for y in range(h) for z in range(d)} - {*gaps}
    return rig["size"], cells(rig, way == "spun")


def draw(module, name):
    (w, h, d), taken = body(module, name)
    rows = [f"{' '.join(block for block, rig in module.BLOCKS.items() if rig == name)} {w} {h} {d}"]
    for y in range(h):
        rows += ["".join("#" if (x, y, z) in taken else "." for x in range(w)) for z in range(d)] + [""]
    return rows


def placed():
    """The topics whose machines take cells by their shape."""
    return {topic: module for topic, module in topics().items() if hasattr(module, "BLOCKS") and getattr(module, "CELLS", "box")}


def texts():
    return {topic: "\n".join(row for name in dict.fromkeys(module.BLOCKS.values()) for row in draw(module, name)) for topic, module in placed().items()}


def shapes(module):
    """The parts of every machine of more than one cell. A machine of one cell stays a plain full block."""
    out = []
    for name in dict.fromkeys(module.BLOCKS.values()):
        rig = module.RIGS[name]()
        if rig["size"] != [1, 1, 1]:
            out.append("\n".join([" ".join(block for block, worn in module.BLOCKS.items() if worn == name), *shape_rows(rig)]))
    return "\n\n".join(out) + "\n\n" if out else ""


def shape_texts():
    return {topic: text for topic, module in placed().items() if (text := shapes(module))}


def written(folder=OUT):
    return {path.stem: path.read_text(encoding="utf-8") for path in folder.glob("*.txt")}


if __name__ == "__main__":
    made, cut = texts(), shape_texts()
    if "--check" in sys.argv:
        sys.exit(0 if (written(), written(SHAPES)) == (made, cut) else f"{DATA} is out of date")
    write_topics(OUT, ".txt", made)
    write_topics(SHAPES, ".txt", cut)
