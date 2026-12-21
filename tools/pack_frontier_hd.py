"""Off-world ground blocks for sizes above 16 px: regolith, slag, glassy rock, dust,
clump rock, reef blocks, the six realm grounds, seal stone and gate parts. Palettes,
seeds and motifs match `pack_frontier`; pixels sample continuous noise."""
from pack_frontier import ASH, ASHPALE, CLUMP, DUSK, GREY, OCHRE, REALM_RAMPS
from pack_palette import RAMPS, pick, ramp, vnoise_f
from pack_terrain_hd import Grid


def _base(size, colors, seed, bias=0.0, contrast=1.0):
    g = Grid(size, seed)
    for x, y, xd, yd in g.each():
        g.img.putpixel((x, y), pick(colors, (g.fbm(x, y, xd, yd) - 0.5) * contrast + 0.5 + bias))
    return g


def _fleck(g, salt, colors, chance, scale=2):
    for x, y, xd, yd in g.each():
        if g.cell(xd, yd, scale, salt) > 1 - chance:
            g.img.putpixel((x, y), colors[int(g.cell(xd, yd, scale, salt + 1) * len(colors))])


def grounds(size):
    t = {}
    for name, colors, seed, chance in (("regolith_t1", GREY, 801, 0.07), ("regolith_t2", OCHRE, 803, 0.08),
                                      ("regolith_t3", DUSK, 805, 0.08)):
        g = _base(size, colors, seed, 0, 0.9 if seed == 801 else 1.0)
        _fleck(g, seed + 1, (colors[0], colors[4]), chance)
        t[name] = g.img
    slag = _base(size, ASH, 807, 0, 1.2)
    for x, y, xd, yd in slag.each():
        if slag.fbm(x, y, xd, yd, 808) < 0.17:  # ember veins
            slag.img.putpixel((x, y), RAMPS["copper"][3 + int(xd + yd) % 2])
    t["slag_rock"] = slag.img
    gl = _base(size, ramp("#12161e", "#1c2230", "#2a3446", "#3c4a62", "#546482"), 809)
    for x, y, xd, yd in gl.each():
        if (xd - yd + 16) % 5 < 0.8:  # glassy film streaks
            gl.img.putpixel((x, y), RAMPS["glass"][3 if int(yd) % 4 else 4])
    t["glassy_rock"] = gl.img
    vd = _base(size, ASHPALE, 810, 0.1, 0.6)
    _fleck(vd, 811, (ASHPALE[0], ASHPALE[4]), 0.05)
    t["vacuum_dust"] = vd.img
    cr = _base(size, CLUMP, 812, 0, 1.3)
    for x, y, xd, yd in cr.each():
        if vnoise_f(xd, yd, 813, 4) > 0.62:  # lumpy highlights
            cr.img.putpixel((x, y), CLUMP[4])
    t["clump_rock"] = cr.img
    cc = _base(size, CLUMP, 814, 0.15, 0.8)
    for x, y, xd, yd in cc.each():
        if abs(yd - 8 - (vnoise_f(xd, 0, 815, 4) * 3 - 1.5)) < 0.5:  # thin brittle seams
            cc.img.putpixel((x, y), CLUMP[0])
    t["clump_crust"] = cc.img
    return t


def reef(size):
    cry = _base(size, RAMPS["violet"], 821, 0, 1.1)
    for x, y, xd, yd in cry.each():
        for cx in (4, 11):
            if cx <= xd < cx + 1 + (1 if int(yd) % 2 else 0) * 0 and 2 <= yd < 14 and int(yd) % 2 == 0:
                cry.img.putpixel((x, y), RAMPS["violet"][4])
    sl = _base(size, ramp("#2a1010", "#441818", "#6a2420", "#8c3a2c", "#b0583c"), 822, 0, 1.2)
    _fleck(sl, 823, (RAMPS["amber"][3],), 0.04)
    tu = _base(size, ramp("#2c3e44", "#44585c", "#62767a", "#8aa0a2", "#c4d4d4"), 824)
    _fleck(tu, 825, (RAMPS["snow"][4], RAMPS["frost"][3]), 0.1, 1)
    pl = Grid(size, 826)
    for x, y, xd, yd in pl.each():
        board = int(yd // 4)
        c = RAMPS["steel"][0] if yd % 4 >= 3 else pick(RAMPS["wood"], 0.55 + vnoise_f(xd + board * 5, yd, 826, 8) * 0.3)
        if 7 <= xd < 8:
            c = RAMPS["steel"][3]
        elif 8 <= xd < 9:
            c = RAMPS["steel"][2]
        pl.img.putpixel((x, y), c)
    return {"reef_crystal_rock": cry.img, "reef_slag_rock": sl.img, "reef_tundra_soil": tu.img,
            "reef_bridge_plank": pl.img}


def _motif(i, xd, yd):
    if i == 1:
        return int(xd) % 4 == 1 and int(yd) % 4 == 1
    if i == 2:
        return 2 <= yd % 5 < 3
    if i == 3:
        return (xd + yd) % 6 < 0.8
    if i == 4:
        return (abs(xd - 8) + abs(yd - 8)) % 5 < 0.7
    if i == 5:
        return int(xd + yd // 2) % 4 == 0 and int(yd) % 2 == 1
    return 3 <= xd % 6 < 4


def realm(size):
    t = {}
    for i, r in enumerate(REALM_RAMPS, 1):
        g = _base(size, r, 830 + i, -0.1, 0.9)
        for x, y, xd, yd in g.each():
            if _motif(i, xd, yd):
                g.img.putpixel((x, y), r[4])
        t[f"realm_ground_{i}"] = g.img
    st = _base(size, ramp("#1c1a2e", "#2a2842", "#3c3a5c", "#504e78", "#68669a"), 840)
    core = _base(size, RAMPS["violet"], 842, 0.1, 0.6)
    fr = _base(size, RAMPS["pearl"], 841, 0.1, 0.5)
    for x, y, xd, yd in st.each():
        d = ((xd - 8) ** 2 + (yd - 8) ** 2) ** 0.5
        if 3.6 < d < 4.8 or (abs(xd - 8) < 0.8 and 1 < yd < 15):
            st.img.putpixel((x, y), RAMPS["violet"][3])
        if d < 3:
            core.img.putpixel((x, y), RAMPS["violet"][4])
        elif d < 5 and int(d * 2) % 2:
            core.img.putpixel((x, y), RAMPS["violet"][3])
        edge = min(xd, yd, 16 - xd, 16 - yd)
        if edge < 3:
            fr.img.putpixel((x, y), RAMPS["steel"][1 + int(edge) % 2])
    t["realm_seal_stone"], t["realm_gate_core"], t["realm_gate_frame"] = st.img, core.img, fr.img
    return t


def frontier_tiles_hd(size):
    return {**grounds(size), **reef(size), **realm(size)}
