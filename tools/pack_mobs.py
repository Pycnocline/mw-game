"""Hostile mob skins: a uniformed walker (dark-blue coat, peaked cap with an
amber badge, sage-green face) and a bone archer in patched rags. Kept clean on
purpose: no blood, wounds or torn flesh; kinds are told apart by silhouette,
color and clothing. Each body part is its own tile so the humanoid model in the
client can paint head, cap, torso, arm and leg separately. Drawn in design units
on a Canvas, so any tile size works. The figures are original to this pack."""
from pack_canvas import Canvas
from pack_palette import RAMPS, h, ramp

COAT = ramp("#141c33", "#1f2b4a", "#2a3a60", "#384c78", "#4b6291")
SKIN = ramp("#4f6249", "#6a8060", "#829a74", "#9bb28a", "#b4c8a2")
BONE = ramp("#6b6458", "#948b7b", "#bdb3a0", "#d8cfbb", "#ece5d3")
RAG = ramp("#2e2a22", "#453e30", "#5c523e", "#73674d", "#8b7d5f")
TROUSER = ramp("#171b26", "#222838", "#2d3448", "#3a435a", "#49536c")
BOOT = RAMPS["hull"]
AMBER = RAMPS["amber"]
EYE = (28, 32, 30, 255)
GLINT = (244, 240, 214, 255)


def _flat(c, colors, seed, step=2, x0=0, y0=0, x1=16, y1=16):
    """A calm surface: one base color with a few soft 2x2 patches one step
    lighter or darker."""
    c.rect(x0, y0, x1, y1, colors[step])
    for y in range(y0, y1, 2):
        for x in range(x0, x1, 2):
            v = h(x, y, seed)
            if v < 0.10 or v > 0.90:
                c.rect(x, y, min(x + 2, x1), min(y + 2, y1), colors[step - 1 if v < 0.5 else step + 1])


def _cap_front(size):
    c = Canvas(size)
    _flat(c, COAT, 11)
    c.rect(0, 0, 16, 1, COAT[3])
    c.rect(0, 12, 16, 14, AMBER[2])  # band above the brim
    c.rect(0, 14, 16, 16, COAT[0])
    c.rect(6, 4, 10, 9, AMBER[2])  # badge
    c.rect(7, 5, 9, 8, AMBER[4])
    return c.image()


def _cap_side(size):
    c = Canvas(size)
    _flat(c, COAT, 12)
    c.rect(0, 0, 16, 1, COAT[3])
    c.rect(0, 12, 16, 14, AMBER[1])
    c.rect(0, 14, 16, 16, COAT[0])
    return c.image()


def _cap_top(size):
    c = Canvas(size)
    _flat(c, COAT, 14)
    c.rect(0, 0, 16, 1, COAT[1])
    c.rect(0, 15, 16, 16, COAT[1])
    return c.image()


def _walker_face(size):
    c = Canvas(size)
    _flat(c, SKIN, 21)
    c.rect(0, 0, 16, 3, SKIN[1])  # shade under the cap
    for x in (3, 10):  # calm square eyes with a glint
        c.rect(x, 6, x + 3, 9, EYE)
        c.pixel(x + 2, 6, GLINT)
    c.rect(7, 9, 9, 11, SKIN[1])  # nose
    c.rect(5, 13, 11, 14, SKIN[0])  # flat mouth
    return c.image()


def _walker_head_side(size):
    c = Canvas(size)
    _flat(c, SKIN, 23)
    c.rect(0, 0, 16, 5, COAT[1])
    c.rect(0, 5, 16, 6, SKIN[1])
    c.rect(7, 8, 9, 11, SKIN[1])  # ear
    return c.image()


def _walker_head_back(size):
    c = Canvas(size)
    _flat(c, SKIN, 26)
    c.rect(0, 0, 16, 7, COAT[1])
    return c.image()


def _walker_head_bottom(size):
    c = Canvas(size)
    _flat(c, SKIN, 29, step=1)
    return c.image()


def _coat(c, seed):
    _flat(c, COAT, seed)
    c.rect(0, 13, 16, 15, BOOT[1])  # belt
    c.rect(0, 15, 16, 16, COAT[1])


def _walker_torso_front(size):
    c = Canvas(size)
    _coat(c, 31)
    c.poly([(4, 0), (8, 4), (12, 0)], SKIN[1])  # open collar
    c.line((4, 0), (8, 4), 1, COAT[4])
    c.line((12, 0), (8, 4), 1, COAT[4])
    c.rect(7, 4, 9, 13, COAT[1])  # placket
    for y in (5, 8, 11):
        c.rect(7, y, 9, y + 1, AMBER[3])
    c.rect(11, 5, 14, 7, AMBER[2])  # chest badge
    c.rect(2, 6, 5, 7, COAT[4])  # pocket flap
    c.rect(7, 13, 9, 15, AMBER[2])  # buckle
    return c.image()


def _walker_torso_back(size):
    c = Canvas(size)
    _coat(c, 34)
    c.rect(2, 3, 14, 4, COAT[1])  # yoke seam
    return c.image()


def _walker_torso_side(size):
    c = Canvas(size)
    _coat(c, 36)
    return c.image()


def _walker_arm(size):
    """Sleeve down to an amber-striped cuff, then a plain hand."""
    c = Canvas(size)
    _flat(c, COAT, 41)
    c.rect(0, 9, 16, 11, AMBER[2])
    c.rect(0, 11, 16, 12, COAT[1])
    _flat(c, SKIN, 42, y0=12)
    return c.image()


def _walker_leg(size):
    c = Canvas(size)
    _flat(c, TROUSER, 45)
    c.rect(7, 0, 9, 12, TROUSER[1])  # crease
    c.rect(0, 12, 16, 16, BOOT[1])
    c.rect(0, 12, 16, 13, BOOT[3])
    return c.image()


def _skull_front(size):
    c = Canvas(size)
    _flat(c, BONE, 51, step=3)
    for x in (3, 10):  # round-cornered eye holes
        c.rect(x, 6, x + 3, 10, BONE[0])
        c.pixel(x + 1, 7, GLINT)
    c.rect(7, 10, 9, 11, BONE[1])
    c.rect(4, 13, 12, 14, BONE[1])  # a single jaw line
    for x in (6, 8, 10):
        c.rect(x, 12, x + 1, 15, BONE[2])
    return c.image()


def _skull_side(size):
    c = Canvas(size)
    _flat(c, BONE, 53, step=3)
    c.rect(7, 8, 9, 10, BONE[1])  # ear hole
    return c.image()


def _ribs_front(size):
    c = Canvas(size)
    _flat(c, RAG, 54)
    c.rect(4, 2, 12, 11, RAG[0])  # open vest
    c.rect(7, 2, 9, 11, BONE[2])
    for y in (3, 6, 9):
        c.rect(5, y, 11, y + 1, BONE[3])
    c.rect(0, 12, 16, 14, AMBER[1])  # sash
    _flat(c, TROUSER, 55, y0=14)
    return c.image()


def _rags_side(size):
    c = Canvas(size)
    _flat(c, RAG, 56)
    c.rect(0, 12, 16, 14, AMBER[1])
    _flat(c, TROUSER, 58, y0=14)
    return c.image()


def _bone_limb(size):
    c = Canvas(size)
    _flat(c, BONE, 57, step=3)
    _flat(c, RAG, 59, y1=5)  # short sleeve
    c.rect(0, 10, 16, 11, BONE[1])  # wrist joint
    return c.image()


def _bone_leg(size):
    c = Canvas(size)
    _flat(c, BONE, 60, step=3)
    _flat(c, TROUSER, 61, y1=8)
    c.rect(0, 13, 16, 16, BOOT[2])
    return c.image()


_PARTS = {
    "mob_cap_front": _cap_front, "mob_cap_side": _cap_side, "mob_cap_top": _cap_top,
    "mob_walker_face": _walker_face, "mob_walker_head_side": _walker_head_side,
    "mob_walker_head_back": _walker_head_back, "mob_walker_head_bottom": _walker_head_bottom,
    "mob_walker_torso_front": _walker_torso_front, "mob_walker_torso_back": _walker_torso_back,
    "mob_walker_torso_side": _walker_torso_side, "mob_walker_arm": _walker_arm,
    "mob_walker_leg": _walker_leg,
    "mob_archer_face": _skull_front, "mob_archer_head_side": _skull_side,
    "mob_archer_torso_front": _ribs_front, "mob_archer_torso_side": _rags_side,
    "mob_archer_arm": _bone_limb, "mob_archer_leg": _bone_leg,
}


def mob_tiles(size):
    """Every mob skin tile by name, drawn natively at `size`."""
    return {name: draw(size) for name, draw in _PARTS.items()}
