"""Which cells each full-size machine takes, worked out from its shape: `gen_big_hulls.py [--check]`.

A cell is taken when the still body fills enough of it, or when it carries a floor to walk on. The game
reads the result from `crates/mw-machine/data/big_hulls.txt`: per piece a heading with its size, then
one drawing per layer from the ground up, north at the top."""
import math
import sys
from pathlib import Path

import pack_rigs_assembly
import pack_rigs_battery
import pack_rigs_chip
import pack_rigs_heavy
import pack_rigs_iron
import pack_rigs_mill
import pack_rigs_oil
import pack_rigs_package
import pack_rigs_refinery
import pack_rigs_sorting
import pack_rigs_steelworks

OUT = Path(__file__).resolve().parent.parent / "crates/mw-machine/data/big_hulls.txt"
RIGS = {**pack_rigs_mill.RIGS, **pack_rigs_iron.RIGS, **pack_rigs_steelworks.RIGS, **pack_rigs_chip.RIGS, **pack_rigs_package.RIGS, **pack_rigs_assembly.RIGS,
        **pack_rigs_battery.RIGS, **pack_rigs_heavy.RIGS, **pack_rigs_sorting.RIGS, **pack_rigs_refinery.RIGS, **pack_rigs_oil.RIGS}
PIECES = ("mill_furnace", "mill_stand", "mill_cooling", "mill_coiler", "works_blast_furnace", "works_hot_stoves", "works_converter", "works_slab_caster", "works_coke_ovens",
          *pack_rigs_chip.RIGS, *pack_rigs_package.RIGS, *pack_rigs_assembly.RIGS, *pack_rigs_battery.RIGS, *pack_rigs_heavy.RIGS, *pack_rigs_sorting.RIGS,
          *pack_rigs_refinery.RIGS, "refinery_rubber", "refinery_extractor", "refinery_paint", "pump_rig_3")
TURNING = {*pack_rigs_heavy.RIGS, *pack_rigs_sorting.RIGS}  # drums that spin in place take cells too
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
    return joined(out, (size[0] // 2, 0, 0))


def draw(name):
    rig = RIGS[name]()
    taken = cells(rig, name in TURNING)
    w, h, d = rig["size"]
    rows = [f"{name} {w} {h} {d}"]
    for y in range(h):
        rows += ["".join("#" if (x, y, z) in taken else "." for x in range(w)) for z in range(d)] + [""]
    return rows


def text():
    return "\n".join(r for name in PIECES for r in draw(name))


if __name__ == "__main__":
    made = text()
    if "--check" in sys.argv:
        sys.exit(0 if OUT.read_text(encoding="utf-8") == made else f"{OUT} is out of date")
    OUT.write_text(made, encoding="utf-8")
