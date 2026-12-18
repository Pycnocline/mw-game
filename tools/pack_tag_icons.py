"""Thirty-two tag icons for the conduit tag plate: white shapes on a dark plate,
drawn in design units inside the 8 x 8 square from 4 to 12 so any tile size works.
The renderer tints the white by the tag's color. Shapes are data: ("r", x0, y0, x1, y1)
for a rectangle, ("p", [points]) for a polygon, and the same with a leading "k" for a
dark cut-out; rotations of one arrow shape give the four directions."""
from math import cos, pi, sin

from pack_canvas import Canvas
from pack_palette import RAMPS

HULL = RAMPS["hull"]
WHITE = (255, 255, 255, 255)


def _rot(points, quarter):
    out = []
    for x, y in points:
        dx, dy = x - 8, y - 8
        for _ in range(quarter):
            dx, dy = -dy, dx
        out.append((8 + dx, 8 + dy))
    return out


def _ngon(n, r, start=-pi / 2, cx=8, cy=8):
    return [(cx + r * cos(start + 2 * pi * i / n), cy + r * sin(start + 2 * pi * i / n)) for i in range(n)]


def _star():
    pts = []
    for i in range(10):
        r = 3.8 if i % 2 == 0 else 1.7
        a = -pi / 2 + pi * i / 5
        pts.append((8 + r * cos(a), 8 + r * sin(a)))
    return pts


ARROW = [(4.5, 7), (8.5, 7), (8.5, 5), (11.5, 8), (8.5, 11), (8.5, 9), (4.5, 9)]
R = "r"
P = "p"
ICONS = [
    (P, _ngon(8, 2.9)), (R, 5, 7, 11, 9), (P, [(8, 5), (11, 11), (5, 11)]), (P, [(8, 4.5), (11.5, 8), (8, 11.5), (4.5, 8)]),
    (P, [(8.5, 4), (5.5, 8.5), (7.5, 8.5), (7, 12), (10.5, 7), (8.5, 7)]),                     # bolt
    (P, [(8, 4.5), (10.5, 8), (10.5, 9.5), (9, 11.5), (7, 11.5), (5.5, 9.5), (5.5, 8)]),       # drop
    (R, 5, 5, 11, 11, "k", 6, 6, 10, 10, R, 7.5, 5, 8.5, 11),                                  # box
    (R, 5.5, 5.5, 10.5, 10.5, R, 7, 4.5, 9, 5.5, R, 7, 10.5, 9, 11.5, R, 4.5, 7, 5.5, 9, R, 10.5, 7, 11.5, 9, "k", 7, 7, 9, 9),  # gear
    (P, [(8, 4), (10, 7), (10.5, 9.5), (9, 11.5), (7, 11.5), (5.5, 9.5), (6.5, 7.5), (7.5, 8.5)]),  # flame
    (R, 7.5, 4.5, 8.5, 11.5, R, 4.5, 7.5, 11.5, 8.5, P, [(5, 5.8), (5.8, 5), (11, 10.2), (10.2, 11)], P, [(10.2, 5), (11, 5.8), (5.8, 11), (5, 10.2)]),  # snow
    (R, 5, 5, 11, 11, "k", 6.5, 6.5, 9.5, 9.5, R, 4, 6, 5, 7, R, 4, 9, 5, 10, R, 11, 6, 12, 7, R, 11, 9, 12, 10),  # chip
    (R, 5.5, 5, 10.5, 11, "k", 5.5, 7, 10.5, 7.5, "k", 5.5, 9, 10.5, 9.5),                    # tank
    (P, ARROW), (P, _rot(ARROW, 3)), (P, _rot(ARROW, 2)), (P, _rot(ARROW, 1)),
    (R, 7, 4.5, 9, 11.5, R, 4.5, 7, 11.5, 9), (R, 4.5, 6, 11.5, 7.5, R, 4.5, 8.5, 11.5, 10), (P, _star()),
    (P, _ngon(12, 3.9), "k", _ngon(12, 2)), (R, 5, 5, 11, 11), (P, _ngon(6, 3.9, 0)),
    (P, [(5, 5.8), (5.8, 5), (11, 10.2), (10.2, 11)], P, [(10.2, 5), (11, 5.8), (5.8, 11), (5, 10.2)]),
    (P, [(4.5, 9), (6, 6), (8, 9), (10, 6), (11.5, 9), (11.5, 10.2), (10, 7.4), (8, 10.2), (6, 7.4), (4.5, 10.2)]),
    (R, 4.5, 7, 11.5, 9, R, 4.5, 6, 5.5, 10, R, 10.5, 6, 11.5, 10),                            # pipe
    (P, [(4.5, 8), (8, 5.5), (11.5, 8), (8, 10.5)], "k", [(7, 7.2), (9, 7.2), (9, 8.8), (7, 8.8)]),  # eye
    (P, [(5, 11), (5.5, 7), (9, 4.5), (11, 5), (10.5, 9), (7, 11.5)]),                         # leaf
    (R, 4.5, 4.5, 11.5, 7, R, 7.3, 7, 8.7, 11.5),                                              # hammer
    (R, 5, 8, 11, 11.5, P, [(6, 8), (6, 6.5), (7, 5), (9, 5), (10, 6.5), (10, 8), (9, 8), (9, 6.8), (8.5, 6), (7.5, 6), (7, 6.8), (7, 8)]),
    (R, 4.5, 6, 10.5, 10, R, 10.5, 7, 11.5, 9),                                                # battery
    (P, _ngon(12, 3.9), "k", _ngon(12, 3.0), R, 7.5, 4.5, 8.5, 11.5, R, 4.5, 7.5, 11.5, 8.5),   # wheel
    (R, 5, 4.5, 6, 11.5, P, [(6, 5), (11, 6.5), (6, 8)]),                                      # flag
]


def _paint(c, shape):
    """Read the flat shape list: "r" and "p" start a white rectangle or polygon, "k" a dark one."""
    i = 0
    while i < len(shape):
        tok = shape[i]
        color = HULL[1] if tok == "k" else WHITE
        if tok == "k":
            i += 1
            tok = "p" if isinstance(shape[i], list) else "r"
            i -= 1  # dark shapes omit their own marker; step back so the cursor sits before the args
        if tok == "r":
            c.rect(*shape[i + 1:i + 5], color)
            i += 5
        else:
            points = shape[i + 1]
            c.poly(points, color)
            # At native size both corners of a narrow diagonal cap may truncate
            # to one grid point. The polygon rasterizer's corner join then varies
            # with floating-point contraction. Include the rounded cap explicitly.
            a, b = points[:2]
            if not c.hd and a != b and tuple(map(int, a)) == tuple(map(int, b)):
                c.line(a, tuple(map(round, b)), 1, color)
            i += 2


def tag_icon(size, index):
    """A dark plate with icon `index` in white."""
    c = Canvas(size)
    c.rect(3, 3, 13, 13, HULL[0])
    c.rect(4, 4, 12, 12, HULL[1])
    _paint(c, ICONS[index])
    return c.image()
