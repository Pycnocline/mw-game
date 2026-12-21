"""Cutout plants and crystals of the off-world content, plus the shrub, drawn natively
at any size on the `pack_plants` cutout canvas (binary alpha, no dark fringe).
Names and palettes match `pack_frontier` and `pack_world`; behavior is unchanged."""
import math

from pack_frontier import ASH, ASHPALE, REALM_RAMPS
from pack_palette import RAMPS, ramp
from pack_plants import Cutout, bloom, ellipse, shroom

SPORE = ramp("#3a5a3a", "#58805a", "#80ac78", "#a8d090", "#d8f0b8")
SLAG = ramp("#3a1410", "#6a2418", "#9a3a24", "#c8583a", "#f08a5a")


def shard(c, x, top, r, width=2.4, lean=0.0, base=16):
    """A faceted crystal: lit left facet, shaded right facet, bright tip."""
    mid = (x + lean * 0.5, top + (base - top) * 0.28)
    tip = (x + lean, top)
    l, rr = (x - width / 2, base), (x + width / 2, base)
    c.poly([tip, rr, l], r[2])
    c.poly([tip, mid, (mid[0] + width * 0.25, base), l], r[3])
    c.poly([tip, (tip[0] + 0.35, mid[1]), (x - width * 0.1, mid[1] + 0.4)], r[4])
    c.poly([tip, rr, (x + width * 0.15, base)], r[1])


def cluster(size, r, heights, xs=(5, 8, 11), width=2.4):
    c = Cutout(size)
    for i, (x, top) in enumerate(sorted(zip(xs, heights), key=lambda p: p[1], reverse=True)):
        shard(c, x, top, r, width + 0.3 * (i == 2), lean=(-0.5, 0.0, 0.6)[i % 3])
    return c.image()


def cap(size):
    c = shroom(size, ASHPALE, RAMPS["quartz"])
    return c


def lichen(size):
    g = RAMPS["glow"]
    c = Cutout(size)
    for cx, cy, rx, ry in ((4.5, 14.2, 3.2, 1.6), (8.5, 13.4, 3.8, 2.2), (12, 14.4, 2.8, 1.5)):
        ellipse(c, cx, cy, rx, ry, g[2])
        ellipse(c, cx - 0.3, cy - 0.35, rx * 0.8, ry * 0.7, g[3])
    for cx, cy in ((6, 12.8), (9.6, 12.2), (3.8, 13.6), (12.4, 13.6)):
        ellipse(c, cx, cy, 0.6, 0.45, g[4])
    c.rect(2, 15.4, 14, 16, g[2])
    return c.image()


def shrub(size):
    leaf, c = RAMPS["leaf"], Cutout(size)
    c.rect(7.3, 13, 8.7, 16, RAMPS["bark"][2])
    for cx, cy, rx, ry, tone in ((5.4, 10.6, 3.6, 3.0, 2), (10.6, 10.4, 3.7, 3.1, 2), (8, 8.2, 4.4, 3.6, 3)):
        ellipse(c, cx, cy, rx, ry, leaf[tone - 1])
        ellipse(c, cx - 0.4, cy - 0.5, rx * 0.8, ry * 0.75, leaf[tone])
    ellipse(c, 6.6, 6.6, 2.2, 1.4, leaf[4])
    for bx, by in ((6, 9), (10.4, 10.2), (8.2, 11.6), (5.2, 11.4)):
        ellipse(c, bx, by, 0.75, 0.75, RAMPS["crystal"][2])
        ellipse(c, bx - 0.2, by - 0.2, 0.35, 0.35, RAMPS["crystal"][4])
    return c.image()


def specialty_tiles(size):
    t = {"shrub": shrub(size)}
    t["specialty_near_spore_bloom"] = bloom(size, SPORE, RAMPS["amber"][4], 541)
    t["specialty_near_rime_flower"] = bloom(size, RAMPS["frost"], RAMPS["snow"][4], 542)
    t["specialty_far_ash_cap"] = cap(size)
    t["specialty_far_slag_bloom"] = bloom(size, RAMPS["copper"], RAMPS["amber"][4], 543)
    t["specialty_deep_glow_lichen"] = lichen(size)
    t["specialty_reef_crystal"] = cluster(size, RAMPS["violet"], (3, 6, 4))
    t["specialty_reef_slag"] = cluster(size, SLAG, (5, 2, 6))
    t["specialty_reef_tundra"] = cluster(size, RAMPS["snow"], (4, 2, 5))
    for i, r in enumerate(REALM_RAMPS, 1):
        t[f"specialty_realm_{i}"] = (cluster(size, r, (3 + i % 3, 6, 4 - i % 2), width=2.4 + 0.5 * (i > 3)) if i % 2
                                     else bloom(size, r, r[4], 544 + i))
    return t
