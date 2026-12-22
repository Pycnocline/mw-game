"""Player figure skins: three original outfits (forge smith, ranger, field
suit). Each box of the client's player model takes one of these tiles; the
tile names follow `player_{outfit}_{part}`. Drawn in design units on a Canvas,
so any tile size works."""
from pack_canvas import Canvas
from pack_palette import h, ramp

SKIN = ramp("#8a543c", "#b47456", "#d29573", "#e6b08c", "#f2c9a8")
EYE_WHITE = (240, 236, 228, 255)

_OUTFITS = {
    "smith": {
        "hair": ramp("#2e1410", "#48201a", "#642c20", "#7e3a28", "#984c34"),
        "eye": (62, 92, 58, 255),
        "coat": ramp("#1f2026", "#2a2c33", "#373942", "#464954", "#585c69"),
        "sleeve": ramp("#1f2026", "#2a2c33", "#373942", "#464954", "#585c69"),
        "pants": ramp("#2a211c", "#3a2e26", "#4b3b30", "#5d4a3c", "#715c4b"),
        "boot": ramp("#1a1210", "#281c17", "#382720", "#4a352b", "#5e4538"),
        "glove": ramp("#3a2216", "#54321f", "#6e442a", "#885a38", "#a2734c"),
        "accent": ramp("#7a2e0c", "#a84412", "#d2601c", "#ee8430", "#fbaa52"),
        "metal": ramp("#4a3a20", "#75602e", "#a68a40", "#d0b35c", "#f0d890"),
        "pack": ramp("#3a2216", "#54321f", "#6e442a", "#885a38", "#a2734c"),
        "lens": ramp("#0e3238", "#155058", "#1e747c", "#40a4a4", "#a0e0d4"),
    },
    "ranger": {
        "hair": ramp("#0e0c10", "#17141a", "#221e26", "#302a34", "#433c48"),
        "eye": (82, 56, 36, 255),
        "coat": ramp("#4a3818", "#644c22", "#80632e", "#9c7c3c", "#b8974e"),
        "sleeve": ramp("#4a3818", "#644c22", "#80632e", "#9c7c3c", "#b8974e"),
        "pants": ramp("#1e2216", "#2b301f", "#3a402a", "#4a5136", "#5c6444"),
        "boot": ramp("#1c100c", "#2c1a12", "#3e261a", "#523424", "#684432"),
        "glove": ramp("#24140e", "#382016", "#4c2e20", "#603e2c", "#76503a"),
        "accent": ramp("#4e1410", "#701e16", "#942c20", "#b4402e", "#d05c44"),
        "metal": ramp("#3a3a3e", "#55565c", "#74767e", "#9699a2", "#c0c4cc"),
        "pack": ramp("#2c3020", "#3e442c", "#525a3a", "#68714a", "#808a5c"),
        "lens": ramp("#3a3a3e", "#55565c", "#74767e", "#9699a2", "#c0c4cc"),
    },
    "suit": {
        "hair": ramp("#14161c", "#1e212a", "#2a2e3a", "#383d4b", "#484e5f"),
        "eye": (40, 40, 48, 255),
        "coat": ramp("#8a8478", "#aca596", "#ccc5b4", "#e4ddcc", "#f6f1e2"),
        "sleeve": ramp("#14161c", "#1e212a", "#2a2e3a", "#383d4b", "#484e5f"),
        "pants": ramp("#14161c", "#1e212a", "#2a2e3a", "#383d4b", "#484e5f"),
        "boot": ramp("#3a3630", "#575248", "#767064", "#959082", "#b4afa0"),
        "glove": ramp("#101116", "#181a21", "#22252e", "#2e323e", "#3c4150"),
        "accent": ramp("#7a2e0c", "#a84412", "#d2601c", "#ee8430", "#fbaa52"),
        "metal": ramp("#22252e", "#2e323e", "#3c4150", "#4c5263", "#5e657a"),
        "pack": ramp("#3a3630", "#575248", "#767064", "#959082", "#b4afa0"),
        "lens": ramp("#8a3c04", "#c86408", "#f49414", "#ffbe3c", "#ffe89a"),
    },
}


def _cloth(c, colors, seed, step=2):
    """One base color with sparse 2x2 patches a step apart, and a darker hem."""
    c.rect(0, 0, 16, 16, colors[step])
    for y in range(0, 16, 2):
        for x in range(0, 16, 2):
            v = h(x, y, seed)
            if v < 0.09 or v > 0.91:
                c.rect(x, y, x + 2, y + 2, colors[step - 1 if v < 0.5 else step + 1])
    c.rect(0, 14, 16, 16, colors[step - 1])


def _plain(colors, seed):
    def draw(size):
        c = Canvas(size)
        _cloth(c, colors, seed)
        return c.image()
    return draw


def _face(o):
    def draw(size):
        c = Canvas(size)
        c.rect(0, 0, 16, 16, SKIN[3])
        c.rect(0, 0, 16, 3, o["hair"][2])
        c.rect(0, 3, 2, 6, o["hair"][2])
        c.rect(14, 3, 16, 6, o["hair"][2])
        c.rect(0, 14, 16, 16, SKIN[2])
        for x in (2, 10):
            c.rect(x, 6, x + 4, 7, o["hair"][1])  # brow
            c.rect(x, 8, x + 4, 10, EYE_WHITE)
        c.rect(4, 8, 6, 10, o["eye"])
        c.rect(10, 8, 12, 10, o["eye"])
        c.rect(7, 9, 9, 12, SKIN[2])  # nose
        c.rect(6, 13, 10, 14, SKIN[1])  # mouth
        return c.image()
    return draw


def _smith_front(o, back):
    def draw(size):
        c = Canvas(size)
        _cloth(c, o["coat"], 301)
        vest = o["accent"]
        if back:
            c.rect(2, 0, 14, 16, vest[2])
            c.rect(2, 10, 14, 12, o["metal"][3])  # reflective band
        else:
            c.rect(1, 0, 6, 16, vest[2])
            c.rect(10, 0, 15, 16, vest[2])
            c.rect(5, 0, 6, 16, vest[1])
            c.rect(10, 0, 11, 16, vest[1])
            c.rect(2, 8, 5, 12, vest[1])  # pocket
            c.rect(11, 8, 14, 12, vest[1])
            c.rect(7, 2, 9, 3, o["metal"][3])
            c.rect(7, 7, 9, 8, o["metal"][3])
        return c.image()
    return draw


def _ranger_front(o, back):
    def draw(size):
        c = Canvas(size)
        _cloth(c, o["coat"], 311)
        if not back:
            c.rect(6, 0, 10, 16, o["pants"][3])  # shirt under the open coat
            c.rect(5, 0, 6, 16, o["coat"][1])
            c.rect(10, 0, 11, 16, o["coat"][1])
            for y in (3, 8, 13):
                c.rect(7, y, 9, y + 1, o["metal"][3])
        return c.image()
    return draw


def _suit_front(o, back):
    def draw(size):
        c = Canvas(size)
        _cloth(c, o["sleeve"], 321)
        c.rect(1, 0, 15, 9, o["coat"][2])
        c.rect(1, 9, 15, 10, o["accent"][2])
        for x in ((4, 10) if back else (3, 11)):
            c.rect(x, 11, x + 2, 15, o["coat"][1])
        return c.image()
    return draw


def _visor(o):
    def draw(size):
        c = Canvas(size)
        lens = o["lens"]
        c.rect(0, 0, 16, 16, lens[2])
        c.rect(0, 0, 16, 3, lens[1])
        c.rect(0, 13, 16, 16, lens[1])
        c.poly([(3, 3), (7, 3), (4, 13), (1, 13)], lens[3])
        c.rect(12, 4, 14, 6, lens[4])
        return c.image()
    return draw


_FRONTS = {"smith": _smith_front, "ranger": _ranger_front, "suit": _suit_front}


def player_tiles(size):
    """Every player skin tile by name, drawn natively at `size`."""
    out = {}
    for n, (outfit, o) in enumerate(_OUTFITS.items()):
        parts = {
            "face": _face(o),
            "skin": _plain(SKIN, 330),
            "coat_front": _FRONTS[outfit](o, False),
            "coat_back": _FRONTS[outfit](o, True),
            "lens": _visor(o),
        }
        plain = ("hair", "coat", "sleeve", "pants", "boot", "glove", "accent", "metal", "pack")
        for k, name in enumerate(plain):
            parts[name] = _plain(o[name], 340 + n * 20 + k)
        for name, draw in parts.items():
            out[f"player_{outfit}_{name}"] = draw(size)
    return out
