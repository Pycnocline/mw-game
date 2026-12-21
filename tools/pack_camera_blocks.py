"""Real shape of the surveillance probe block.

Mirrors `mw_mod_camera::CAMERA_BLOCK`. A small wall-mounted housing with a glass lens, drawn facing
north; the facing and range live in the site state (`mw-mod-camera`), not in the block id, so the
block itself does not rotate yet. Boxes are in 1/16 units, multiples of 0.5. Final art is the art owner's.
"""

METAL, GLASS = "plate", "glass"


def box(lo, hi, tex):
    return {"from": lo, "to": hi, "faces": {"all": tex}}


def camera_blocks():
    """Entries without the base: prefix."""
    body = [
        box([5, 0, 5], [11, 3, 11], METAL),  # foot
        box([7, 3, 7], [9, 8, 9], METAL),  # post
        box([3, 8, 3], [13, 13, 12], METAL),  # housing
        box([5, 9, 12], [11, 12, 13], GLASS),  # lens
    ]
    return {"camera_probe": {"feature": "factory", "model": "faces", "render": "cutout",
                             "faces": {"all": METAL}, "parts": {"boxes": body}}}
