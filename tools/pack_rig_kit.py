"""Building blocks for machine rigs: boxes, drums and the motions that drive them.

A rig is plain data read by `client/src/voxel/rig`. Units are 1/16 block, machines
face north (-z) and x runs east. A group without motion is part of the still body;
a group with motion is posed from game time alone, so every curve must close its loop."""
import math


def box(x0, y0, z0, x1, y1, z1, tex, turn=None, glow=False, **faces):
    s = {"box": [x0, y0, z0, x1, y1, z1], "tex": {"all": "rig_" + tex, **{k: "rig_" + v for k, v in faces.items()}}}
    if turn:
        axis, deg, pivot = turn
        s["turn"] = {"axis": axis, "deg": deg, "pivot": list(pivot)}
    if glow:
        s["glow"] = True
    return s


def drum(axis, at, radius, span, tex, cap=None, hollow=0, sides=12, turn=None, glow=False):
    s = {"drum": {"axis": axis, "at": list(at), "radius": radius, "hollow": hollow, "span": list(span), "sides": sides},
         "tex": {"all": "rig_" + tex, "cap": "rig_" + (cap or tex)}}
    if turn:
        a, deg, pivot = turn
        s["turn"] = {"axis": a, "deg": deg, "pivot": list(pivot)}
    if glow:
        s["glow"] = True
    return s


def group(solids, *ops, when=None, always=False):
    g = {"solids": solids}
    if ops:
        g["ops"] = list(ops)
    if when:
        g["when"] = when
    if always:
        g["always"] = True
    return g


def curve(period, keys, ease=False, phase=0):
    return {"period": period, "phase": phase, "keys": [list(k) for k in keys], "ease": ease}


def spin(axis, pivot, period, phase=0):
    return {"spin": {"axis": axis, "pivot": list(pivot), "period": period, "phase": phase}}


def swing(axis, pivot, c):
    return {"swing": {"axis": axis, "pivot": list(pivot), "curve": c}}


def slide(direction, c):
    return {"slide": {"dir": list(direction), "curve": c}}


def swell(pivot, c):
    return {"swell": {"pivot": list(pivot), "curve": c}}


def shown(pivot, period, start, end, phase=0):
    """Visible only between `start` and `end` of each loop."""
    e = 1e-3
    keys = [(0, 1 if start <= 0 else 0)]
    if start > 0:
        keys += [(start - e, 0), (start, 1)]
    if end < period:
        keys += [(end - e, 1), (end, 0)]
    keys.append((period, keys[-1][1]))
    return swell(pivot, curve(period, keys, phase=phase))


def wheel(axis, at, radius, span, rim, spoke, spokes=6, hub=1.6, thick=2, sides=16):
    """A spoked wheel: hollow rim, bars through the hub, a proud hub cap."""
    a, b = span
    mid = (a + b) / 2
    out = [drum(axis, at, radius, span, rim, hollow=radius - thick, sides=sides),
           drum(axis, at, hub, (a - 0.6, b + 0.6), spoke, sides=8)]
    i = "xyz".index(axis)
    across = [k for k in range(3) if k != i]
    for n in range(spokes // 2):
        lo, hi = [0, 0, 0], [0, 0, 0]
        lo[i], hi[i] = mid - 0.6, mid + 0.6
        lo[across[0]], hi[across[0]] = at[across[0]] - radius + thick / 2, at[across[0]] + radius - thick / 2
        lo[across[1]], hi[across[1]] = at[across[1]] - 0.7, at[across[1]] + 0.7
        out.append(box(*lo, *hi, spoke, turn=(axis, n * 360 / spokes, at)))
    return out


def gear(axis, at, radius, span, tex, teeth=8, tooth=1.2, cap=None):
    """A solid gear: a drum with square teeth around it."""
    out = [drum(axis, at, radius, span, tex, cap=cap, sides=12)]
    i = "xyz".index(axis)
    across = [k for k in range(3) if k != i]
    for n in range(teeth):
        lo, hi = [0, 0, 0], [0, 0, 0]
        lo[i], hi[i] = span[0] + 0.1, span[1] - 0.1
        lo[across[0]], hi[across[0]] = at[across[0]] + radius - 0.8, at[across[0]] + radius + tooth
        lo[across[1]], hi[across[1]] = at[across[1]] - 0.7, at[across[1]] + 0.7
        out.append(box(*lo, *hi, tex, turn=(axis, n * 360 / teeth, at)))
    return out


def puffs(at, rise, count, period, size, tex="puff", drift=(0, 0), when=("run",), always=False):
    """Blocky smoke: cubes that swell, climb and fade to a point, evenly spaced in time."""
    x, y, z = at
    out = []
    for n in range(count):
        r = size * (0.85 + 0.3 * ((n * 7) % 3) / 2)
        cube = box(x - r, y - r, z - r, x + r, y + r, z + r, tex, turn=("y", 25 * n, at))
        phase = period * n / count
        out.append(group([cube],
                         swell(at, curve(period, [(0, 0.25), (period * 0.35, 1), (period * 0.7, 0.85), (period, 0)], phase=phase)),
                         slide((drift[0] / rise, 1, drift[1] / rise), curve(period, [(0, 0), (period, rise)], phase=phase)),
                         when=list(when), always=always))
    return out


def sparks(at, period, hit, reach, tex="spark", count=6, life=0.35, up=2.5):
    """A burst of glowing specks thrown out once per loop at `hit`."""
    x, y, z = at
    out = []
    for n in range(count):
        a = math.tau * (n + 0.3) / count
        end = min(period, hit + life * (0.7 + 0.3 * (n % 2)))
        mid = (hit + end) / 2
        cube = box(x - .4, y - .4, z - .4, x + .4, y + .4, z + .4, tex, glow=True)
        far = reach * (0.7 + 0.3 * ((n * 3) % 4) / 3)
        out.append(group([cube],
                         swell(at, curve(period, [(0, 0), (hit, 0), (hit + 1e-3, 1), (end - 1e-3, 0.5), (end, 0), (period, 0)])),
                         slide((math.cos(a), 0, math.sin(a)), curve(period, [(0, 0), (hit, 0), (end, far), (period, far)])),
                         slide((0, 1, 0), curve(period, [(0, 0), (hit, 0), (mid, up), (end, 0), (period, 0)])),
                         when=["run"]))
    return out


def lamp(x, y, z):
    """Signal lamp on a stalk: green while running, amber when starved, red when broken."""
    stalk = group([box(x - .5, y, z - .5, x + .5, y + 1, z + .5, "graphite")])
    bulb = lambda t, when: group([box(x - 1, y + 1, z - 1, x + 1, y + 3, z + 1, t, glow=True)], when=[when])
    return [stalk, bulb("lamp_green", "run"), bulb("lamp_amber", "idle"), bulb("lamp_red", "fault")]


def rig(size, *groups):
    flat = []
    for g in groups:
        flat.extend(g if isinstance(g, list) else [g])
    return {"size": list(size), "groups": flat}


def _middle(s):
    """Where a solid sits along x."""
    if "box" in s:
        x = (s["box"][0] + s["box"][3]) / 2
    else:
        d = s["drum"]
        x = sum(d["span"]) / 2 if d["axis"] == "x" else d["at"][0]
    if "turn" in s and s["turn"]["axis"] != "x":
        t = s["turn"]
        y, z = ((s["box"][1] + s["box"][4]) / 2, (s["box"][2] + s["box"][5]) / 2) if "box" in s else (s["drum"]["at"][1], s["drum"]["at"][2])
        px, py, pz = t["pivot"]
        a = math.radians(t["deg"])
        x = px + (x - px) * math.cos(a) + ((z - pz) * math.sin(a) if t["axis"] == "y" else -(y - py) * math.sin(a))
    return x


def _clip(s, x0, x1):
    """The part of a solid between `x0` and `x1`; what cannot be cut goes whole to the side its middle is on."""
    plain = "turn" not in s or s["turn"]["axis"] == "x"
    if plain and "box" in s:
        a, b = max(s["box"][0], x0), min(s["box"][3], x1)
        return {**s, "box": [a, *s["box"][1:3], b, *s["box"][4:]]} if b - a > .05 else None
    if plain and s["drum"]["axis"] == "x":
        a, b = max(s["drum"]["span"][0], x0), min(s["drum"]["span"][1], x1)
        return {**s, "drum": {**s["drum"], "span": [a, b]}} if b - a > .05 else None
    return s if x0 <= _middle(s) < x1 else None


def _shift(s, dx):
    s = dict(s)
    if "box" in s:
        s["box"] = [v + dx * (i % 3 == 0) for i, v in enumerate(s["box"])]
    else:
        d = dict(s["drum"], at=[s["drum"]["at"][0] + dx, *s["drum"]["at"][1:]])
        if d["axis"] == "x":
            d["span"] = [v + dx for v in d["span"]]
        s["drum"] = d
    if "turn" in s:
        s["turn"] = dict(s["turn"], pivot=[s["turn"]["pivot"][0] + dx, *s["turn"]["pivot"][1:]])
    return s


def section(whole, x0, x1, *extra, high=None):
    """The stretch of a long line between `x0` and `x1` as a machine part of its own, plus `extra` groups
    given in the part's own coordinates. Still solids are cut at the ends; a moving group goes whole to the
    part its middle is in. `high` is the part's own height in cells where it is lower than the line."""
    out = []
    for g in whole["groups"]:
        if g.get("ops"):
            mid = sum(_middle(s) for s in g["solids"]) / len(g["solids"])
            solids = g["solids"] if x0 <= mid < x1 else []
        else:
            solids = [c for c in (_clip(s, x0, x1) for s in g["solids"]) if c]
        if not solids:
            continue
        ops = [{k: dict(v, pivot=[v["pivot"][0] - x0, *v["pivot"][1:]]) if "pivot" in v else v for k, v in op.items()} for op in g.get("ops", [])]
        out.append({**g, "solids": [_shift(s, -x0) for s in solids], **({"ops": ops} if ops else {})})
    _, tall, deep = whole["size"]
    return rig(((x1 - x0) // 16, high or tall, deep), out, *extra)
