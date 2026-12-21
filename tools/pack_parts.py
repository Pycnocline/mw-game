"""Template-driven 3D parts for cables, pipes and machines.

Geometry is written once per template in `models/templates.json`; a block only
names a template and its parameters, so thousands of tiers cost one table row
each. Boxes are in 1/16 block units (scaled by the tile size at load time).
Conduit arms are authored along +X and rotated by the renderer; machines face
north. A value is a literal, {"param": p}, or {"param": p, "add": n}.
Importing nothing keeps this module replaceable without touching drawing code."""

RADIUS = {"cable": 3, "pipe": 4, "fluid_pipe": 4}
MACHINES = ("generator", "press", "assembler", "warehouse", "crusher", "battery",
            "lathe_t1", "wire_drawer_t1", "former_t1", "water_pump_t1", "electrolyzer_t1", "still_t1",
            "fractionator_t2", "fractionator_t3", "cooling_rack", "cooler_t2", "smelting_furnace_t1")
BAR = (1, 1.5, 2, 3, 3.5, 4.5, 5, 6)  # gauge length by tier; every coordinate is a multiple of 0.5
CONDUIT_PARAMS = ["lo", "hi", "lot", "hit", "c0", "c1", "bar", "rail", "core", "glow", "ring"]


def p(name, add=None):
    return {"param": name} if add is None else {"param": name, "add": add}


def box(lo, hi, faces):
    """`faces` is one texture (a name or a param ref) for all faces, or a face table."""
    table = faces if isinstance(faces, dict) and "param" not in faces else {"all": faces}
    return {"from": list(lo), "to": list(hi), "faces": table}


def _conduit(collars):
    """Core cube; four corner rails and a glowing inner line along the arm; then
    `collars` thin rings wider than the rails. Params: lo, hi (cube extent), lot,
    hit (inner edges of the rails, so thickness varies by tier), c0, c1 (inner
    line extent), bar (end of the tier gauge on top of the core), rail, core, ring
    (texture names), glow (inner line texture). The core also wears eight corner caps in the ring texture and
    a gauge bar whose length grows with the tier, so a tier reads on a straight run."""
    lo, hi, lot, hit = p("lo"), p("hi"), p("lot"), p("hit")
    arm = [box((hi, y, z), (16, ya, za), p("rail"))
           for y, ya in ((lo, lot), (hit, hi)) for z, za in ((lo, lot), (hit, hi))]
    arm.append(box((hi, p("c0"), p("c0")), (16, p("c1"), p("c1")), p("glow")))
    for i in range(collars):
        x = 0.5 + 1.5 * i
        arm.append(box((p("hi", x), p("lo", -0.5), p("lo", -0.5)), (p("hi", x + 0.5), p("hi", 0.5), p("hi", 0.5)), p("ring")))
    core_boxes = [box((lo, lo, lo), (hi, hi, hi), p("core"))]
    for x0, x1 in ((p("lo", -0.5), p("lo", 1)), (p("hi", -1), p("hi", 0.5))):
        for y0, y1 in ((p("lo", -0.5), p("lo", 1)), (p("hi", -1), p("hi", 0.5))):
            for z0, z1 in ((p("lo", -0.5), p("lo", 1)), (p("hi", -1), p("hi", 0.5))):
                core_boxes.append(box((x0, y0, z0), (x1, y1, z1), p("ring")))
    core_boxes.append(box((lo, p("hi", 0.5), 7), (p("bar"), p("hi", 1.5), 9), p("ring")))
    return {"core": core_boxes, "arm": arm}


def _machine():
    """Plinth, body, lid, lid cap, front panel, corner posts and side vents.
    Params: side, top, front (texture names)."""
    side, top, front = p("side"), p("top"), p("front")
    boxes = [
        box((0, 0, 0), (16, 2, 16), {"all": side, "up": top}),
        box((1, 2, 1), (15, 13, 15), {"side": side, "up": top, "down": top, "front": front}),
        box((0, 13, 0), (16, 15, 16), {"all": side, "up": top}),
        box((2, 15, 2), (14, 16, 14), top),
        box((3, 4, 0.5), (13, 11, 1), {"all": side, "north": front}),
    ]
    for x in (0, 15):
        for z in (0, 15):
            boxes.append(box((x, 2, z), (x + 1, 13, z + 1), side))
    for y in (4, 6, 8):
        boxes.append(box((0.5, y, 4), (1, y + 1, 12), side))
        boxes.append(box((15, y, 4), (15.5, y + 1, 12), side))
    return {"boxes": boxes}


def _tag_plate():
    """Two 8 x 8 label plates on the core's north and south faces. `icon` is reserved:
    the renderer substitutes the instance's tag icon texture and tints it.
    Params: lo, hi (core extent along the face normal), edge (texture name)."""
    lo, hi, icon, edge = p("lo"), p("hi"), p("icon"), p("edge")
    return {"core": [
        box((4, 4, hi), (12, 12, p("hi", 0.5)), {"all": edge, "south": icon}),
        box((4, 4, p("lo", -0.5)), (12, 12, lo), {"all": edge, "north": icon}),
    ]}


def _slab():
    """A thin slab (3/16 high) for panels: top texture on the lid, side texture elsewhere.
    Params: top, side (texture names)."""
    return {"boxes": [box((0, 0, 0), (16, 3, 16), {"all": p("side"), "up": p("top")})]}


def templates():
    return {"format": 1, "templates": {
        **{f"conduit_{n}": {"params": CONDUIT_PARAMS, **_conduit(n)} for n in (1, 2, 3)},
        "machine": {"params": ["side", "top", "front"], **_machine()},
        "slab": {"params": ["top", "side"], **_slab()},
        "tag_plate": {"params": ["lo", "hi", "icon", "edge"], "reserved": ["icon"], **_tag_plate()},
    }}


def conduit_parts(kind, tier, name=None):
    """Tiers differ three ways: rail thickness, inner-line size and collar count
    (shape), and the ring texture, tinted by tier with binary notches (readout)."""
    r = RADIUS[kind]
    lo, hi = 8 - r, 8 + r
    th = (1.0, 1.0, 1.5, 1.5, 1.5, 2.0, 2.0, 2.0)[tier]
    w = (1.0, 1.0, 1.0, 1.5, 1.5, 1.5, 2.0, 2.0)[tier]
    name = name or f"{kind}_t{tier}"
    return {"template": f"conduit_{1 + tier // 3}",
            "params": {"lo": lo, "hi": hi, "lot": lo + th, "hit": hi - th, "c0": 8 - w, "c1": 8 + w, "bar": lo + BAR[tier],
                       "rail": name + "_rail", "core": name + "_cube", "glow": name + "_glow", "ring": f"tube_ring_t{tier}"}}


# Storage network lines reuse the conduit look: (shape kind, tier) per block key.

VAULT_LINES = {"vault_line_light": ("cable", 1), "vault_line_trunk": ("pipe", 6)}


def vault_line_parts(key):
    kind, tier = VAULT_LINES["_".join(key.split("_")[:3])]  # dyed lines keep the shape
    return conduit_parts(kind, tier, name=key)


def tag_overlay(kind):
    r = RADIUS[kind]
    return {"template": "tag_plate", "params": {"lo": 8 - r, "hi": 8 + r, "edge": "tag_plate_edge"}}


def machine_parts(name):
    return {"template": "machine", "params": {"side": name + "_side", "top": name + "_top", "front": name + "_front"}}


def slab_parts(top, side):
    return {"template": "slab", "params": {"top": top, "side": side}}
