"""Icons of the items that have no drawing of their own: a shape and a material from a table.

`table_icons` fails on an item without a rule, so new content cannot fall back to a plain
colored square unnoticed."""
import re

from pack_canvas import Canvas
from pack_food import FORMS as FOOD
from pack_glyphs import sign_image
from pack_icon_kit import dust, gear, ingot, lump, pick, plate, rod, tube
from pack_item_forms import FORMS as HARD
from pack_item_forms_soft import FORMS as SOFT
from pack_item_rules import RULES as TABLE
from pack_compose import derive_ramp
from pack_palette import RAMPS

KIT = {"dust": dust, "gear": gear, "ingot": ingot, "lump": lump, "pick": pick, "plate": plate, "rod": rod, "tube": tube}
RULES = [(re.compile(pattern), *look.split()) for pattern, look in
         (line.rsplit(" | ", 1) for line in TABLE.strip().splitlines())]
# Colors of materials without a ramp in the palette. Keys are words of item keys.
COLORS = {
    "solder": "#8a929c", "bronze": "#b07a3a", "silver": "#c4ccd8", "brass": "#d0a848", "aluminum": "#b8c4cc", "stainless": "#9aa8b4",
    "electrum": "#e4cc7c", "nichrome": "#8c8478", "platinum": "#c8d4d8", "chromium": "#a4c0cc", "uranium": "#6a9c3c", "titanium": "#8c88a8",
    "tungsten": "#4c5058", "iridium": "#d8d0e8", "silicon": "#4a5468", "plastic": "#e0dcd0", "rubber": "#33333a", "clay": "#b07c64", "stone": "#7c8090",
    "diamond": "#7ce0e0", "refractory": "#a05840", "composite": "#3c4854", "red": "#c83c3c", "orange": "#e8842c", "yellow": "#ecc83c", "green": "#4c9c48",
    "blue": "#3c6cc8", "purple": "#8448b4", "white": "#e8ecf0", "black": "#30303a", "uv": "#a078f0", "flint": "#484c58", "bone": "#e4dcc4",
    "leather": "#9c6440", "stellar": "#f0c0f0", "star": "#ecd880", "primal": "#e06cb0", "catalyst": "#30b8a0", "harmony": "#a88cf0", "infused": "#8c6ce0",
    "lattice": "#6cd8e8", "red_crystal": "#e04454", "reef": "#48b8c0", "ash": "#8c8c90", "charge": "#585c70",
    "batch": "#d8e0dc", "wheat": "#dcb454", "rye": "#b48c54", "rice": "#ece4cc", "maize": "#f0c43c", "barley": "#d0a85c", "carrot": "#ec8424",
    "cabbage": "#84c454", "potato": "#c49858", "bean": "#7ca448", "pumpkin": "#ec8c28", "tomato": "#dc3830", "chili": "#cc2824", "melon": "#60b860",
    "berry": "#94349c", "grape": "#783898", "coffee": "#784830", "tea": "#74984c", "hops": "#a0c860", "cane": "#a4c868", "flax": "#6c8cd8", "bamboo": "#8cb850",
    "cactus": "#549c50", "glowcap": "#50d8c0", "cocoa": "#7c4830", "peanut": "#c89c60", "cucumber": "#589c44", "garlic": "#ece4e8", "leek": "#94cc6c",
    "beet": "#a42c58", "cotton": "#f0f0f4", "sunseed": "#5c5048", "herb": "#58a850", "shroom": "#c0906c", "citrus": "#f4b830", "nut": "#a87844",
    "fiber": "#b0b468", "rigid": "#98a0b0", "flow": "#48a0e0", "blaze": "#f07028", "decay": "#78a838", "maple": "#d85c2c", "giant": "#3c6c48",
    "palm": "#8cb040", "fruit": "#e8685c", "marsh": "#5c7c48", "deep": "#4c4c68", "sugar": "#f8dce4", "milk": "#f0f0e8", "wax": "#ecd088", "seed": "#c0a060",
    "compost": "#685038", "oil": "#3c3428", "ferment": "#b04868", "silk": "#f0ecf4", "field": "#e0a830", "shade": "#48784c", "nectar": "#f49838",
    "humid": "#4898d0", "mutate": "#b858d0", "stable": "#8c94a0", "yield": "#f0c030", "life": "#e05870", "climate": "#58b8a0", "yeast": "#d8c088",
    "enzyme": "#58b8d8", "leach": "#88a838", "culture": "#68c878", "temp": "#e87038", "antidote": "#58c878", "swift": "#60c0f0", "magnet": "#d84848",
    "miner": "#e0a030", "crafter": "#b08050", "vault": "#5890c8", "tank": "#48a8b0", "mass": "#7078c8", "turret": "#c05048", "area": "#60a858",
    "realm": "#7858b8", "clump": "#907868", "rime": "#a8dcf0", "glow": "#58e0d8", "tundra": "#b8d0dc", "spent": "#606058", "fresh": "#70d850", "depleted": "#606058",
    "wood": None, "steel": None, "copper": None, "tin": None, "iron": None, "lead": None, "gold": None, "zinc": None, "nickel": None, "sulfur": None, "quartz": None,
    "glass": None, "coal": None, "resin": "#d89030", "basalt": None, "sand": None, "frost": None, "crystal": None, "amber": None, "dye": None}
# Words that pick the sign of a kit part, plan or card when its rule has a sign with `~`.
WORD_SIGNS = {
    "smelter": "flame", "smelt": "flame", "forming": "press", "foundry": "caster", "complex": "ore", "chem": "flask", "tower": "tower", "line": "crane",
    "room": "chip", "culture": "culture", "tank": "tank", "beam": "beam", "resolver": "atom", "star": "star", "catalyst": "drop", "vault": "battery",
    "array": "grid", "speed": "wind", "haste": "wind", "pace": "wind", "rate": "wind", "range": "target", "extend": "target", "save": "leaf", "saving": "leaf",
    "efficiency": "leaf", "blank": "ring", "yield": "gift", "precise": "needle", "mend": "hammer", "reinforce": "shield", "cushion": "level_down", "gill": "fish",
    "breath": "fish", "fell": "tree", "timber": "tree", "tree": "tree", "survey": "radar", "step": "level_up", "spring": "coil", "tread": "lines", "crop": "seed",
    "growth": "sun", "fert": "planter", "harvest": "cross_tools", "life": "heart", "temp": "thermo", "humid": "drop", "loop": "swap", "mutate": "dna",
    "stable": "lock", "pollinate": "bee", "sieve": "filter", "fireproof": "flame", "featherfall": "wind", "lens": "eye", "cap": "battery", "regen": "heart",
    "receive": "arrow_in", "supply": "arrow_out", "maintain": "hourglass", "desk": "book", "extract": "arrow_out", "sweep": "wash", "terminus": "trash",
    "slot": "grid", "push": "arrow_right", "pump": "pump", "signal": "dish", "readout": "screen", "switch": "switch", "valve": "valve", "core": "gear",
    "expander": "plug", "wear": "hammer", "snapshot": "eye", "wide": "bars", "item": "box", "fluid": "drop", "pickaxe": "cross_tools", "axe": "split",
    "shovel": "shade", "hammer": "hammer", "knife": "needle", "sword": "rune_d", "spear": "arrow_right", "handle": "rod", "binding": "link", "mattock": "branch",
    "cleaver": "saw", "calm": "moon", "shield": "shield", "nourish": "pot", "reach": "hand", "pouch": "box", "sensor": "eye", "magnet": "magnet", "climate": "thermo",
    "address": "home", "config": "gear", "layout": "grid", "action": "hand", "pattern": "hex", "template": "dna", "data": "chip", "night": "moon"}
ALIASES = {"wooden": "wood", "leaf": "leaf", "metal": "steel"}
# A dropped item shows an icon that the block renderer already holds: its layers are limited.
DROP_ICONS = {"ingot": "copper_ingot", "dust": "iron_dust", "plate": "plate", "rod": "iron_rod", "tube": "iron_tube", "gear": "gear",
              "coil": "wire", "lump": "iron_ore", "card": "circuit", "pick": "iron_pick"}
TIERS = ("wood", "iron", "copper", "amber", "teal", "crystal", "violet", "glow")


def material_of(key):
    """The ramp of the last material word in `key`, or None."""
    for word in reversed(key.split("_")):
        word = ALIASES.get(word, word)
        if COLORS.get(word):
            return derive_ramp(COLORS[word])
        if word in COLORS and word in RAMPS:
            return RAMPS[word]
    return None


def sign_of(key, sign):
    """The sign named by a rule; with `~` a word of the key may choose another one."""
    if not sign.startswith("~"):
        return sign
    return next((WORD_SIGNS[w] for w in reversed(key.split("_")) if w in WORD_SIGNS), sign[1:])


def look_of(key):
    """`(form, ramp, sign, tier)` of an item key, or None when no rule fits."""
    base = re.sub(r"_[tg]\d+(?=_|$)|_\d$", "", key)
    tier = re.search(r"_[tg]?(\d+)", key)
    for pattern, form, color, *sign in RULES:
        if pattern.fullmatch(base):
            named = material_of(base) if color[0] == "~" else None
            return form, named or RAMPS[color.lstrip("~")], sign_of(base, sign[0]) if sign else None, int(tier.group(1)) if tier else None
    return None


def drop_icon(key):
    """Icon name that stands for `key` when it lies on the ground."""
    return DROP_ICONS.get(look_of(key)[0], "parcel")


def _draw(size, form, ramp, sign):
    if form in KIT:
        return KIT[form](size, ramp)
    if form == "emblem":  # the sign itself, with a dark copy behind it
        img = sign_image(sign, [ramp[0]] * 5, size)
        out = img.copy()
        for dx, dy in ((1, 0), (0, 1), (1, 1)):
            step = size // 16
            out.alpha_composite(img.crop((0, 0, size - dx * step, size - dy * step)), (dx * step, dy * step))
        out.alpha_composite(sign_image(sign, ramp, size))
        return out
    canvas = Canvas(size)
    if form in FOOD:
        FOOD[form](canvas, (ramp[1], ramp[2], ramp[4]))
    else:
        {**HARD, **SOFT}[form](canvas, ramp)
    img = canvas.image()
    if sign:
        img.alpha_composite(sign_image(sign, [ramp[0]] * 5 if form in ("paper", "sheet") else ramp, size), (0, size // 16))
    return img


def _pips(img, tier, size):
    """One dot per tier along the lower edge, in the color of the tier."""
    k, ramp = size // 16, RAMPS[TIERS[min(tier, 7)]]
    for i in range(tier):
        x = (1 + i * 2) * k
        img.paste(ramp[0], (x, 14 * k, x + 2 * k, 16 * k))
        img.paste(ramp[4], (x, 14 * k, x + k, 15 * k))


def table_icons(keys, size):
    """An icon for every key. Raises with the names that no rule covers."""
    looks = {key: look_of(key) for key in keys}
    bare = sorted(key for key, look in looks.items() if look is None)
    if bare:
        raise ValueError("no icon rule for: " + " ".join(bare))
    out = {}
    for key, (form, ramp, sign, tier) in looks.items():
        out[key] = _draw(size, form, ramp, sign)
        if tier:
            _pips(out[key], tier, size)
    return out
