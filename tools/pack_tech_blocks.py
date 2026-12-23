"""Which look each shard machine, port, altar and farm device takes.

`tech_entries` fails on a block without a rule: a new block gets a look of its own instead
of silently showing another machine's shell."""
import re

from pack_groves import DYES, shades
from pack_palette import RAMPS
from pack_plant_rules import PLANT_RULES
from pack_tech_rules import RULES as TABLE
from pack_whole_machines import whole_machines
from pack_tech_looks import FORMS, cloth, front, side, top, wool

RULES = [(re.compile(pattern), *look.split()) for pattern, look in
         (line.rsplit(" | ", 1) for line in (PLANT_RULES.rstrip() + TABLE).strip().splitlines())]
# Shapes of these belong to the small-fixture models; only the surface is set here.
PLAIN = {"button": "stone", "lever": "stone", "wireless_lever": "stone", "pressure_plate_wood": "planks", "pressure_plate_steel": "tech_hull_top"}
CARPETS = {"black": RAMPS["coal"], "blue": shades(DYES["blue"]), "green": shades(DYES["green"]), "orange": shades(DYES["orange"]),
           "purple": shades(DYES["violet"]), "red": shades(DYES["red"]), "white": RAMPS["snow"], "yellow": shades(DYES["yellow"])}
SHELLS = ("cooling_rack", "assembler", "generator", "battery")  # the machines whose faces the placeholders borrow
SHELL_FRONTS = {name + "_front" for name in SHELLS}
UNTIERED = {  # parts of the pipe network that the shard tables do not list
    "hand_crank": ("timber", "machine", "hand", "copper"), "clockwork_box": ("brass", "machine", "clock", "gold"),
    "small_driver": ("pearl", "machine", "gear", "amber"), "transfer_node": ("hull", "port", "swap", "violet"),
    "route_node": ("hull", "port", "radar", "violet"),
    "controller": ("hull", "control", "chip", "violet")}
PENDING = re.compile(r"sapling_|flora_|ruin_|survey_filter_panel")  # not placeable yet: they keep the old shell


def look_of(key):
    """`(material, form, sign, color, tier)` of a block key, or None when no rule fits."""
    if key in UNTIERED:
        return (*UNTIERED[key], None)
    base = re.sub(r"_[tlr]\d+(_w\d+)?(?=_|$)", "", key)
    tier = re.search(r"_[tlr](\d+)", key)
    for pattern, *look in RULES:
        if pattern.fullmatch(base):
            assert look[1] in FORMS, look
            return (*look, int(tier.group(1)) if tier else None)
    return None


def _suffix(tier):
    return "" if tier is None else f"_t{tier}"


def _names(look):
    material, form, sign, color, tier = look
    s = _suffix(tier)
    face = f"tech_{material}_{form}_{color}{s}" if form == "shell" else f"tech_{material}_{form}_{sign}_{color}{s}"
    return face, f"tech_{material}_side{s}", f"tech_{material}_top{s}"


def _entry(look):
    form, (face, side_name, top_name) = look[1], _names(look)
    if form == "shell":
        return {"model": "faces", "faces": {"all": face}}
    # These blocks cannot be turned yet, so the sign shows on all four sides.
    flat = {"front": face, "side": face, "up": top_name, "down": top_name}
    if form == "table":
        flat.update(front=side_name, side=side_name, up=face)
    entry = {"model": "faces", "faces": flat}
    lid = {"all": side_name, "up": face, "down": top_name}
    boxes = {"table": [([0, 12, 0], [16, 16, 16], lid), ([1, 0, 1], [15, 12, 15], {"all": side_name})],
             "pad": [([0, 0, 0], [16, 2, 16], lid)],
             "pedestal": [([1, 0, 1], [15, 3, 15], {"all": top_name}), ([4, 3, 4], [12, 12, 12], {"all": side_name}),
                          ([2, 12, 2], [14, 16, 14], lid)]}.get(form)
    if boxes:
        entry.update(feature="factory", parts={"boxes": [{"from": a, "to": b, "faces": f} for a, b, f in boxes]})
    return entry


def tech_entries(blocks):
    """New entries for the blocks that still show a shared shell. Raises with the names that no rule covers."""
    out, bare = {key: _entry(look_of(key)) for key in UNTIERED if key not in blocks}, []
    whole = set(whole_machines())
    for key, old in blocks.items():
        if PENDING.match(key) or key in SHELLS or old.get("faces", {}).get("front") not in SHELL_FRONTS:
            continue
        kept = {k: v for k, v in old.items() if k not in ("model", "faces")}
        if key in PLAIN or key.startswith("carpet_"):
            out[key] = {"model": "faces", "faces": {"all": PLAIN.get(key, key)}, **kept}
            continue
        look = look_of(key) or (look_of("whole_machine") if key in whole else None)
        if look:
            out[key] = {**_entry(look), **kept}
        else:
            bare.append(key)
    if bare:
        raise ValueError("no look for: " + " ".join(bare))
    return out


def tech_tiles(size, blocks):
    """The tiles that the entries of `tech_entries` in `blocks` (pack names) refer to."""
    keys = [k.split(":")[1] for k, v in blocks.items() if any(t.startswith("tech_") for t in v.get("faces", {}).values() if isinstance(t, str))]
    out = {f"carpet_{name}": wool(size, colors, 1311) for name, colors in CARPETS.items()}
    out.update({f"cloth_{name}": cloth(size, colors, 1321) for name, colors in CARPETS.items()})
    out["tech_hull_top"] = top(size, "hull", None)
    for look in {look_of(k) for k in keys} - {None}:
        material, _, _, _, tier = look
        face, side_name, top_name = _names(look)
        out[face] = front(size, *look)
        if look[1] != "shell":
            out[top_name] = top(size, material, tier)
        if look[1] in ("table", "pad", "pedestal"):
            out[side_name] = side(size, material, tier)
    return out


def surface_looks(blocks):
    """Texture name -> `(look, part)` for the tiles of `tech_tiles`, from which their surface maps are drawn."""
    keys = [k.split(":")[1] for k, v in blocks.items() if any(t.startswith("tech_") for t in v.get("faces", {}).values() if isinstance(t, str))]
    out = {"tech_hull_top": (("hull", "machine", None, None, None), "top")}
    for look in {look_of(k) for k in keys} - {None}:
        out.update({name: (look, part) for name, part in zip(_names(look), ("front", "side", "top"))})
    return out
