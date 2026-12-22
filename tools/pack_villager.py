"""村民皮肤和邀请函图标：草编宽檐帽、圆脸、米色衬衣配青绿围裙。形象是本包原创。"""
from pack_canvas import Canvas
from pack_palette import RAMPS, h, new_tile, ramp

STRAW = ramp("#6e5522", "#96752e", "#bd9640", "#dbb654", "#f0d578")
FACE = ramp("#8a5a40", "#b47a58", "#d29a72", "#e8b98e", "#f6d3ac")
SHIRT = ramp("#8a7e66", "#b0a488", "#cfc4a8", "#e4dbc2", "#f4eedb")
APRON = ramp("#163c38", "#1f5650", "#2b7269", "#3b8f82", "#57ab9a")
EYE = (40, 30, 26, 255)
BLUSH = (216, 128, 108, 255)


def _weave(c, colors, seed, y0=0, y1=16):
    c.rect(0, y0, 16, y1, colors[2])
    for y in range(y0, y1, 2):
        for x in range(0, 16, 2):
            v = h(x, y, seed)
            if (x + y) % 4 == 0 or v > 0.9:
                c.rect(x, y, x + 2, min(y + 2, y1), colors[3 if v < 0.5 else 1])


def _hat(band):
    def draw(size):
        c = Canvas(size)
        _weave(c, STRAW, 71)
        if band:
            c.rect(0, 11, 16, 13, APRON[2])
            c.rect(0, 14, 16, 16, STRAW[1])
        return c.image()
    return draw


def _face(size):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, FACE[3])
    c.rect(0, 0, 16, 3, FACE[2])
    for x in (3, 11):
        c.rect(x, 6, x + 2, 9, EYE)
    for x in (2, 12):
        c.rect(x, 10, x + 2, 11, BLUSH)
    c.rect(6, 12, 10, 13, FACE[1])
    c.pixel(5, 11, FACE[1])
    c.pixel(10, 11, FACE[1])
    return c.image()


def _head(size):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, FACE[2])
    c.rect(0, 0, 16, 9, RAMPS["bark"][2])
    return c.image()


def _torso(apron):
    def draw(size):
        c = Canvas(size)
        c.rect(0, 0, 16, 16, SHIRT[2])
        c.rect(0, 0, 16, 2, SHIRT[3])
        if apron:
            c.rect(4, 1, 6, 6, APRON[1])
            c.rect(10, 1, 12, 6, APRON[1])
            c.rect(3, 6, 13, 16, APRON[2])
            c.rect(5, 9, 11, 12, APRON[3])
        else:
            c.rect(0, 9, 16, 11, APRON[1])
        return c.image()
    return draw


def _arm(size):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, SHIRT[2])
    c.rect(0, 10, 16, 12, SHIRT[1])
    c.rect(0, 12, 16, 16, FACE[2])
    return c.image()


def _leg(size):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, RAMPS["bark"][2])
    c.rect(0, 12, 16, 16, RAMPS["bark"][0])
    return c.image()


_PARTS = {
    "mob_villager_face": _face, "mob_villager_head": _head,
    "mob_villager_torso_front": _torso(True), "mob_villager_torso_side": _torso(False),
    "mob_villager_arm": _arm, "mob_villager_leg": _leg,
    "mob_villager_hat_front": _hat(True), "mob_villager_hat_top": _hat(False),
}


def villager_tiles(size):
    """村民各部位的贴图，按 `size` 原生绘制。"""
    return {name: draw(size) for name, draw in _PARTS.items()}


def invite_icon():
    """村民邀请函：一张折起的信纸，封口处一点青绿蜡印。"""
    img = new_tile()
    for y in range(4, 13):
        for x in range(2, 14):
            edge = x in (2, 13) or y in (4, 12)
            fold = y - 4 == min(x - 2, 13 - x)
            img.putpixel((x, y), SHIRT[0] if edge or fold else SHIRT[3])
    for x in (7, 8):
        for y in (9, 10):
            img.putpixel((x, y), APRON[2])
    return img
