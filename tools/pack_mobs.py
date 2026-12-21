"""Hostile mob skins: a uniformed walker (dark-blue coat, peaked cap with an
amber badge, blood-streaked pale face, red eyes) and a bone-and-rags archer.
Each body part is its own tile so the humanoid model in the client can paint
head, cap, torso, arm and leg separately. Drawn in design units on a Canvas, so
any tile size works. Style only: the figures are original to this pack."""
from pack_canvas import Canvas
from pack_palette import RAMPS, h, ramp

COAT = ramp("#0e1424", "#161f36", "#202c4a", "#2c3b60", "#3d4f7c")
SKIN = ramp("#2f3328", "#454b39", "#5b624b", "#737b5e", "#8c9474")
BONE = ramp("#3a342e", "#5e564b", "#8a8070", "#b5ab98", "#d9d0bd")
BLOOD = ramp("#24040a", "#46080f", "#74101a", "#a01a24", "#c82a30")
RAG = ramp("#16120f", "#241d18", "#352b23", "#4a3d31", "#5f4f40")
TROUSER = ramp("#0a0d16", "#10141f", "#181e2c", "#222a3c", "#2e384e")
BOOT = RAMPS["hull"]
AMBER = RAMPS["amber"]
EYE = (255, 40, 36, 255)


def _fill(c, x0, y0, x1, y1, colors, seed, bias=0.0):
    """Noisy fill: every design pixel takes a ramp step from hashed noise."""
    for y in range(y0, y1):
        for x in range(x0, x1):
            v = h(x, y, seed) * 0.7 + bias
            c.pixel(x, y, colors[max(0, min(len(colors) - 1, int(v * len(colors))))])


def _blood(c, x0, y0, x1, y1, seed, amount):
    for y in range(y0, y1):
        for x in range(x0, x1):
            r = h(x, y, seed)
            if r < amount:
                c.pixel(x, y, BLOOD[1 + int(r / amount * 3.99) % 4])


def _drip(c, x, y0, length, seed):
    for i in range(length):
        c.pixel(x, y0 + i, BLOOD[2 if i < length - 1 else 3])


def _finish(c):
    c.bloom(0.25, 235)
    return c.image()


def _cap_front(size):
    c = Canvas(size)
    _fill(c, 0, 0, 16, 16, COAT, 11, 0.05)
    c.rect(0, 0, 16, 1, COAT[0])
    c.rect(0, 13, 16, 16, COAT[0])  # band above the brim
    c.rect(6, 5, 10, 10, AMBER[1])  # badge
    c.rect(7, 6, 9, 9, AMBER[3])
    c.pixel(7, 6, AMBER[4])
    return _finish(c)


def _cap_side(size):
    c = Canvas(size)
    _fill(c, 0, 0, 16, 16, COAT, 12, 0.05)
    c.rect(0, 13, 16, 16, COAT[0])
    _blood(c, 0, 0, 16, 16, 13, 0.04)
    return _finish(c)


def _cap_top(size):
    c = Canvas(size)
    _fill(c, 0, 0, 16, 16, COAT, 14, 0.12)
    c.rect(0, 0, 16, 1, COAT[0])
    c.rect(0, 15, 16, 16, COAT[0])
    return _finish(c)


def _zombie_face(size):
    c = Canvas(size)
    _fill(c, 0, 0, 16, 16, SKIN, 21, 0.1)
    c.rect(0, 0, 16, 3, COAT[0])  # shadow under the cap brim
    c.rect(2, 6, 6, 9, SKIN[0])  # sunken eye sockets
    c.rect(10, 6, 14, 9, SKIN[0])
    c.rect(3, 7, 5, 9, EYE)
    c.rect(11, 7, 13, 9, EYE)
    c.rect(6, 10, 10, 11, SKIN[1])  # nose
    c.rect(4, 12, 12, 14, SKIN[0])  # mouth
    for x in (5, 7, 9, 11):
        c.rect(x, 12, x + 1, 13, BONE[3])
    _blood(c, 0, 4, 16, 16, 22, 0.14)
    _drip(c, 3, 9, 5, 0)
    _drip(c, 8, 13, 3, 0)
    _drip(c, 12, 9, 6, 0)
    return _finish(c)


def _zombie_head_side(size):
    c = Canvas(size)
    _fill(c, 0, 0, 16, 16, SKIN, 23, 0.05)
    c.rect(0, 0, 16, 5, COAT[0])
    _fill(c, 0, 0, 16, 5, COAT, 24, 0.0)
    c.rect(0, 5, 16, 7, SKIN[0])
    _blood(c, 0, 5, 16, 16, 25, 0.10)
    return _finish(c)


def _zombie_head_back(size):
    c = Canvas(size)
    _fill(c, 0, 0, 16, 16, SKIN, 26, 0.0)
    _fill(c, 0, 0, 16, 5, COAT, 27, 0.0)
    _blood(c, 0, 5, 16, 16, 28, 0.06)
    return _finish(c)


def _zombie_head_bottom(size):
    c = Canvas(size)
    _fill(c, 0, 0, 16, 16, SKIN, 29, -0.1)
    return _finish(c)


def _coat(c, seed):
    _fill(c, 0, 0, 16, 16, COAT, seed, 0.0)
    c.rect(0, 14, 16, 16, TROUSER[1])  # belt line
    c.rect(0, 13, 16, 14, TROUSER[3])


def _zombie_torso_front(size):
    c = Canvas(size)
    _coat(c, 31)
    c.rect(7, 0, 9, 13, COAT[0])  # placket
    for y in (3, 7, 11):
        c.pixel(7, y, AMBER[2])
        c.pixel(8, y, AMBER[3])
    c.rect(11, 3, 14, 6, AMBER[1])  # chest badge
    c.rect(11, 3, 12, 4, AMBER[4])
    c.rect(12, 4, 13, 5, AMBER[4])
    _blood(c, 1, 3, 12, 15, 32, 0.34)  # the big stain
    _blood(c, 4, 6, 9, 12, 33, 0.5)
    _drip(c, 5, 12, 4, 0)
    _drip(c, 9, 12, 3, 0)
    return _finish(c)


def _zombie_torso_back(size):
    c = Canvas(size)
    _coat(c, 34)
    c.rect(7, 0, 9, 13, COAT[1])
    _blood(c, 0, 0, 16, 16, 35, 0.06)
    return _finish(c)


def _zombie_torso_side(size):
    c = Canvas(size)
    _coat(c, 36)
    _blood(c, 0, 0, 16, 16, 37, 0.07)
    return _finish(c)


def _zombie_arm(size):
    """Sleeve down to the cuff, then bare hand with blood, top to bottom."""
    c = Canvas(size)
    _fill(c, 0, 0, 16, 16, COAT, 41, 0.0)
    c.rect(0, 9, 16, 10, COAT[0])  # cuff
    _fill(c, 0, 10, 16, 16, SKIN, 42, 0.1)
    _blood(c, 0, 8, 16, 16, 43, 0.38)
    _blood(c, 0, 0, 16, 8, 44, 0.06)
    return _finish(c)


def _zombie_leg(size):
    c = Canvas(size)
    _fill(c, 0, 0, 16, 16, TROUSER, 45, 0.0)
    _fill(c, 0, 12, 16, 16, BOOT, 46, 0.0)
    c.rect(0, 12, 16, 13, BOOT[3])
    _blood(c, 0, 4, 16, 16, 47, 0.07)
    return _finish(c)


def _skull_front(size):
    c = Canvas(size)
    _fill(c, 0, 0, 16, 16, BONE[2:4], 51, 0.1)
    c.rect(2, 5, 6, 9, BONE[0])
    c.rect(10, 5, 14, 9, BONE[0])
    c.rect(3, 6, 5, 8, EYE)
    c.rect(11, 6, 13, 8, EYE)
    c.rect(7, 9, 9, 11, BONE[1])  # nose hole
    c.rect(3, 12, 13, 15, BONE[1])  # jaw
    for x in range(4, 13, 2):
        c.rect(x, 12, x + 1, 15, BONE[4])
    _blood(c, 0, 8, 16, 16, 52, 0.05)
    return _finish(c)


def _skull_side(size):
    c = Canvas(size)
    _fill(c, 0, 0, 16, 16, BONE[2:4], 53, 0.1)
    c.rect(0, 0, 16, 2, BONE[2])
    c.rect(6, 6, 10, 8, BONE[1])  # ear hole
    return _finish(c)


def _ribs_front(size):
    c = Canvas(size)
    _fill(c, 0, 0, 16, 16, RAG, 54, 0.0)
    c.rect(7, 0, 9, 14, BONE[2])  # spine
    for y in (2, 5, 8, 11):  # ribs
        c.rect(2, y, 14, y + 2, BONE[3])
        c.rect(2, y + 1, 14, y + 2, BONE[1])
    _blood(c, 0, 0, 16, 16, 55, 0.05)
    c.rect(0, 14, 16, 16, TROUSER[2])
    return _finish(c)


def _rags_side(size):
    c = Canvas(size)
    _fill(c, 0, 0, 16, 16, RAG, 56, 0.0)
    c.rect(0, 14, 16, 16, TROUSER[2])
    return _finish(c)


def _bone_limb(size):
    c = Canvas(size)
    _fill(c, 0, 0, 16, 16, BONE[1:4], 57, 0.1)
    c.rect(0, 0, 16, 4, RAG[3])  # tattered sleeve at the shoulder
    c.rect(0, 7, 16, 8, BONE[1])  # joint
    return _finish(c)


def _bone_leg(size):
    c = Canvas(size)
    _fill(c, 0, 0, 16, 16, BONE[1:4], 58, 0.1)
    c.rect(0, 0, 16, 5, TROUSER[3])
    c.rect(0, 8, 16, 9, BONE[1])
    c.rect(0, 14, 16, 16, BOOT[2])
    return _finish(c)


_PARTS = {
    "mob_cap_front": _cap_front, "mob_cap_side": _cap_side, "mob_cap_top": _cap_top,
    "mob_walker_face": _zombie_face, "mob_walker_head_side": _zombie_head_side,
    "mob_walker_head_back": _zombie_head_back, "mob_walker_head_bottom": _zombie_head_bottom,
    "mob_walker_torso_front": _zombie_torso_front, "mob_walker_torso_back": _zombie_torso_back,
    "mob_walker_torso_side": _zombie_torso_side, "mob_walker_arm": _zombie_arm,
    "mob_walker_leg": _zombie_leg,
    "mob_archer_face": _skull_front, "mob_archer_head_side": _skull_side,
    "mob_archer_torso_front": _ribs_front, "mob_archer_torso_side": _rags_side,
    "mob_archer_arm": _bone_limb, "mob_archer_leg": _bone_leg,
}


def mob_tiles(size):
    """Every mob skin tile by name, drawn natively at `size`."""
    return {name: draw(size) for name, draw in _PARTS.items()}
