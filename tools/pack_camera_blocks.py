"""Look of the surveillance probe block.

Mirrors `mw_mod_camera::CAMERA_BLOCK`, a six-way facing block: the front carries a round lens, the
other faces a plain housing. The engine turns the faces with the block state, so the pack only lists
the base block. Final art is the art owner's.
"""
from pack_canvas import Canvas
from pack_palette import RAMPS

HULL = RAMPS["hull"]
STEEL = RAMPS["steel"]
LENS = [(10, 18, 44, 255), (28, 52, 112, 255), (122, 160, 214, 255)]


def camera_side(size):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, HULL[2])
    c.rect(0, 0, 16, 1, HULL[3])
    c.rect(0, 15, 16, 16, HULL[0])
    c.rect(2, 7, 14, 9, HULL[1])
    return c.image()


def camera_front(size):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, HULL[2])
    c.rect(0, 0, 16, 1, HULL[3])
    c.rect(0, 15, 16, 16, HULL[0])
    c.rect(3, 3, 13, 13, STEEL[0])
    c.rect(4, 4, 12, 12, STEEL[2])
    c.rect(5, 5, 11, 11, LENS[0])
    c.rect(6, 6, 10, 10, LENS[1])
    c.rect(6, 6, 8, 8, LENS[2])
    return c.image()


def camera_tiles(size=16):
    return {"camera_front": camera_front(size), "camera_side": camera_side(size)}


def camera_blocks():
    """Entries without the base: prefix."""
    faces = {"front": "camera_front", "side": "camera_side", "up": "camera_side", "down": "camera_side"}
    return {"camera_probe": {"feature": "factory", "model": "faces", "faces": faces}}
