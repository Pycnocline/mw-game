"""Off-world content: regolith, slag and glassy rock, vacuum dust, ore clumps, reef
blocks, the six sealed-realm grounds and seal stone, and the plant and crystal
specialties. Names match `docs/design/world/content.md`. Deterministic 16 px art."""
from pack_palette import RAMPS, TILE, fbm, h, new_tile, noise_tile, pick, ramp

GREY = ramp("#2e2f38", "#464852", "#62646f", "#82848f", "#a6a8b2")
OCHRE = ramp("#4a3220", "#6e4a2c", "#946438", "#b88448", "#d8a860")
DUSK = ramp("#1e1c3c", "#2e2c5a", "#46447c", "#625f9c", "#8a86c0")
ASH = ramp("#1a1618", "#2c2628", "#443c3e", "#605658", "#82787a")
ASHPALE = ramp("#585860", "#74747e", "#92929c", "#b2b2bc", "#d6d6e0")
CLUMP = ramp("#2c2420", "#443832", "#625248", "#80705e", "#a08c76")
REALM_RAMPS = (RAMPS["teal"], RAMPS["amber"], RAMPS["violet"], RAMPS["crystal"], RAMPS["leaf"], RAMPS["frost"])


def _fleck(img, seed, colors, chance, step=1):
    for y in range(TILE):
        for x in range(TILE):
            if h(x // step, y // step, seed) > 1 - chance:
                img.putpixel((x, y), colors[int(h(y, x, seed + 1) * len(colors))])


def ground_tiles():
    t = {}
    r1 = noise_tile(GREY, 801, contrast=0.9)
    _fleck(r1, 802, (GREY[0], GREY[4]), 0.07)
    t["regolith_t1"] = r1
    r2 = noise_tile(OCHRE, 803, contrast=1.0)
    _fleck(r2, 804, (OCHRE[0], OCHRE[4]), 0.08)
    t["regolith_t2"] = r2
    r3 = noise_tile(DUSK, 805, contrast=1.0)
    _fleck(r3, 806, (DUSK[0], DUSK[4]), 0.08)
    t["regolith_t3"] = r3
    slag = noise_tile(ASH, 807, contrast=1.2)
    for y in range(TILE):
        for x in range(TILE):
            if fbm(x, y, 808) < 0.17:
                slag.putpixel((x, y), RAMPS["copper"][3 + (x + y) % 2])  # ember veins
    t["slag_rock"] = slag
    glassy = noise_tile(ramp("#12161e", "#1c2230", "#2a3446", "#3c4a62", "#546482"), 809, contrast=1.0)
    for i in range(-TILE, TILE, 5):  # glassy film streaks
        for k in range(TILE):
            x, y = i + k, k
            if 0 <= x < TILE:
                glassy.putpixel((x, y), RAMPS["glass"][3 if k % 4 else 4])
    t["glassy_rock"] = glassy
    t["vacuum_dust"] = noise_tile(ASHPALE, 810, bias=0.1, contrast=0.6)
    _fleck(t["vacuum_dust"], 811, (ASHPALE[0], ASHPALE[4]), 0.05)
    cr = noise_tile(CLUMP, 812, contrast=1.3)
    for y in range(TILE):
        for x in range(TILE):
            if fbm(x // 2 * 2, y // 2 * 2, 813) > 0.62:
                cr.putpixel((x, y), CLUMP[4])  # lumpy highlights
    t["clump_rock"] = cr
    crust = noise_tile(CLUMP, 814, bias=0.15, contrast=0.8)
    for x in range(TILE):
        crust.putpixel((x, int(h(x // 2, 0, 815) * 3) + 7), CLUMP[0])  # thin brittle seams
    t["clump_crust"] = crust
    return t


def reef_tiles():
    crystal = noise_tile(RAMPS["violet"], 821, contrast=1.1)
    for cx in (4, 11):
        for k in range(6):
            crystal.putpixel((cx + k % 2, 2 + k * 2), RAMPS["violet"][4])
    slag = noise_tile(ramp("#2a1010", "#441818", "#6a2420", "#8c3a2c", "#b0583c"), 822, contrast=1.2)
    _fleck(slag, 823, (RAMPS["amber"][3],), 0.04)
    tundra = noise_tile(ramp("#2c3e44", "#44585c", "#62767a", "#8aa0a2", "#c4d4d4"), 824, contrast=1.0)
    _fleck(tundra, 825, (RAMPS["snow"][4], RAMPS["frost"][3]), 0.1, 2)
    plank = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            board = y // 4
            plank.putpixel((x, y), RAMPS["steel"][0] if y % 4 == 3 else pick(RAMPS["wood"], 0.55 + h(x, board, 826) * 0.2))
    for y in range(TILE):  # a metal strap crossing the boards
        plank.putpixel((7, y), RAMPS["steel"][3])
        plank.putpixel((8, y), RAMPS["steel"][2])
    return {"reef_crystal_rock": crystal, "reef_slag_rock": slag, "reef_tundra_soil": tundra, "reef_bridge_plank": plank}


def realm_tiles():
    t = {}
    for i, r in enumerate(REALM_RAMPS, 1):
        img = noise_tile(r, 830 + i, bias=-0.1, contrast=0.9)
        for y in range(TILE):
            for x in range(TILE):
                motif = ((x % 4 == 1 and y % 4 == 1) if i == 1 else (y % 5 == 2) if i == 2 else
                         ((x + y) % 6 == 0) if i == 3 else (abs(x - 7.5) + abs(y - 7.5)) % 5 < 0.7 if i == 4 else
                         ((x + y // 2) % 4 == 0 and y % 2) if i == 5 else (x % 6 == 3))
                if motif:
                    img.putpixel((x, y), r[4])
        t[f"realm_ground_{i}"] = img
    stone = noise_tile(ramp("#1c1a2e", "#2a2842", "#3c3a5c", "#504e78", "#68669a"), 840, contrast=1.0)
    for y in range(TILE):
        for x in range(TILE):
            d = ((x - 7.5) ** 2 + (y - 7.5) ** 2) ** 0.5
            if 3.6 < d < 4.8 or (abs(x - 7.5) < 0.8 and 1 < y < 14):
                stone.putpixel((x, y), RAMPS["violet"][3])
    t["realm_seal_stone"] = stone
    frame = noise_tile(RAMPS["pearl"], 841, bias=0.1, contrast=0.5)
    for i in range(TILE):
        for k in (0, 1, 2):
            for p in ((i, k), (i, 15 - k), (k, i), (15 - k, i)):
                frame.putpixel(p, RAMPS["steel"][1 + k % 2])
    t["realm_gate_frame"] = frame
    core = noise_tile(RAMPS["violet"], 842, bias=0.1, contrast=0.6)
    for y in range(TILE):
        for x in range(TILE):
            d = ((x - 7.5) ** 2 + (y - 7.5) ** 2) ** 0.5
            if d < 3:
                core.putpixel((x, y), RAMPS["violet"][4])
            elif d < 5 and int(d * 2) % 2:
                core.putpixel((x, y), RAMPS["violet"][3])
    t["realm_gate_core"] = core
    return t


def _stem(img, x, top, ramp_=None):
    ramp_ = ramp_ or RAMPS["leaf"]
    for y in range(top, 16):
        img.putpixel((x, y), ramp_[2 if y % 3 else 1])


def _cluster(r, heights, xs=(5, 8, 11), width=2):
    img = new_tile()
    for x, top in zip(xs, heights):
        for y in range(top, 16):
            for k in range(width):
                shade = r[4] if k == 0 and y < top + 4 else r[3] if k == 0 else r[2] if y < top + 3 else r[1]
                if 0 <= x + k < TILE:
                    img.putpixel((x + k, y), shade)
        img.putpixel((x, top), r[4])
    return img


def _bloom(petal, center, top=4, stem=None):
    img = new_tile()
    _stem(img, 8, top + 3, stem)
    for dx, dy in ((-2, 1), (2, 1), (-1, 0), (1, 0), (0, -1), (-1, 2), (1, 2), (0, 2)):
        img.putpixel((8 + dx, top + 1 + dy), petal[3] if dy < 2 else petal[2])
    img.putpixel((8, top + 1), center)
    return img


def _cap(r, spots):
    img = new_tile()
    for y in range(9, 16):
        img.putpixel((7, y), RAMPS["quartz"][2])
        img.putpixel((8, y), RAMPS["quartz"][3])
    for y in range(5, 10):
        half = 2 + (y - 5)
        for x in range(8 - half, 8 + half):
            img.putpixel((x, y), r[4] if y == 5 else r[3] if y < 8 else r[2])
    for p in spots:
        img.putpixel(p, RAMPS["amber"][4])
    return img


def specialty_tiles():
    t = {}
    t["specialty_near_spore_bloom"] = _bloom(ramp("#3a5a3a", "#58805a", "#80ac78", "#a8d090", "#d8f0b8"), RAMPS["amber"][4])
    t["specialty_near_rime_flower"] = _bloom(RAMPS["frost"], RAMPS["snow"][4], 5, RAMPS["frost"])
    t["specialty_far_ash_cap"] = _cap(ASHPALE, ((6, 6), (9, 7), (7, 8)))
    t["specialty_far_slag_bloom"] = _bloom(RAMPS["copper"], RAMPS["amber"][4], 5, ASH)
    lichen = new_tile()
    for y in range(11, 16):
        for x in range(2, 14):
            if fbm(x, y, 851) > 0.3 + (15 - y) * 0.06:
                lichen.putpixel((x, y), RAMPS["glow"][4 if h(x, y, 852) > 0.85 else 3 if y < 13 else 2])
    t["specialty_deep_glow_lichen"] = lichen
    t["specialty_reef_crystal"] = _cluster(RAMPS["violet"], (3, 6, 4))
    t["specialty_reef_slag"] = _cluster(ramp("#3a1410", "#6a2418", "#9a3a24", "#c8583a", "#f08a5a"), (5, 2, 6))
    t["specialty_reef_tundra"] = _cluster(RAMPS["snow"], (4, 2, 5))
    for i, r in enumerate(REALM_RAMPS, 1):
        if i % 2:
            t[f"specialty_realm_{i}"] = _cluster(r, (3 + i % 3, 6, 4 - i % 2), width=2 + (i > 3))
        else:
            t[f"specialty_realm_{i}"] = _bloom(r, r[4], 3 + i % 3)
    return t


LIGHTS = {"slag_rock": (3, "#ff9a4a"), "realm_seal_stone": (2, "#a68cf4"), "realm_gate_core": (5, "#a68cf4"),
          "specialty_deep_glow_lichen": (4, "#7eeaf0"), "specialty_far_slag_bloom": (3, "#ff9a4a"),
          "specialty_reef_slag": (3, "#ff9a4a")}
SOLIDS = ("regolith_t1", "regolith_t2", "regolith_t3", "slag_rock", "glassy_rock", "vacuum_dust", "clump_rock",
          "clump_crust", "reef_crystal_rock", "reef_slag_rock", "reef_tundra_soil", "reef_bridge_plank",
          *(f"realm_ground_{i}" for i in range(1, 7)), "realm_seal_stone", "realm_gate_frame", "realm_gate_core")


def frontier_tiles():
    return {**ground_tiles(), **reef_tiles(), **realm_tiles(), **specialty_tiles()}


def frontier_blocks():
    b = {n: {"model": "faces", "faces": {"all": n}} for n in SOLIDS}
    for n in specialty_tiles():
        b[n] = {"model": "cross", "render": "cutout", "texture": n}
    for n, (level, color) in LIGHTS.items():
        b[n]["light"] = {"level": level, "color": color}
    return b
