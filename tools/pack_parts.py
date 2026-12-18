"""Three-dimensional part lists for cables, pipes and machines.

A part list is data only: boxes in 1/16 block units (scaled by the tile size at
load time), each naming the textures of its faces. Conduit arms are authored along
+X and rotated by the renderer; machines are authored facing north. Importing
nothing keeps this module free to replace without touching drawing code."""

CORE_LIMIT, ARM_LIMIT, MACHINE_LIMIT = 8, 8, 32
RADIUS = {"cable": 3, "pipe": 4, "fluid_pipe": 4}
MACHINES = ("generator", "press", "assembler", "warehouse", "crusher", "battery")


def box(lo, hi, faces):
    """One axis-aligned box. `faces` is a texture name (all faces) or a face table."""
    return {"from": list(lo), "to": list(hi), "faces": {"all": faces} if isinstance(faces, str) else faces}


def conduit_parts(kind, tier):
    """A core cube; four corner rails and a glowing inner line along the arm; and
    one or two collar rings by tier, so tiers read in silhouette."""
    r = RADIUS[kind]
    lo, hi = 8 - r, 8 + r
    name = f"{kind}_t{tier}"
    rail, core = name + "_arm", name + "_core"
    t = 1.5  # rail thickness
    core_boxes = [box((lo, lo, lo), (hi, hi, hi), core)]
    arm = [box((hi, y, z), (16, y + t, z + t), rail)
           for y in (lo, hi - t) for z in (lo, hi - t)]
    arm.append(box((hi, 7, 7), (16, 9, 9), core))
    for i in range(1 + tier // 4):  # collar rings: wider than the rails, thin along the arm
        x = hi + 1 + 2 * i
        arm.append(box((x, lo - 0.5, lo - 0.5), (x + 1, hi + 0.5, hi + 0.5), rail))
    return {"core": core_boxes, "arm": arm}


def machine_parts(name):
    """Plinth, body, lid, side vents, a recessed front panel and corner posts."""
    side, top, front = name + "_side", name + "_top", name + "_front"
    body = {"side": side, "up": top, "down": top, "front": front}
    boxes = [
        box((0, 0, 0), (16, 2, 16), {"all": side, "up": top}),
        box((1, 2, 1), (15, 13, 15), body),
        box((0, 13, 0), (16, 15, 16), {"all": side, "up": top}),
        box((2, 15, 2), (14, 16, 14), top),
        box((3, 4, 0.5), (13, 11, 1), {"all": side, "north": front}),
    ]
    for x in (0, 15):  # corner posts
        for z in (0, 15):
            boxes.append(box((x, 2, z), (x + 1, 13, z + 1), side))
    for y in (4, 6, 8):  # side vents on both flanks
        boxes.append(box((0.5, y, 4), (1, y + 1, 12), side))
        boxes.append(box((15, y, 4), (15.5, y + 1, 12), side))
    return {"boxes": boxes}
