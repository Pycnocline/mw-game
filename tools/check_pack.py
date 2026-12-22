"""Validates a resource pack directory against format v1.
Usage: python3 -B tools/check_pack.py [DIR ...]   (default: assets/packs/*)"""
import json
import re
import sys
from pathlib import Path

from PIL import Image
from check_icons import check_icons
from check_surfaces import check_surface_fields, check_surfaces
from check_templates import LIMITS, check_tilt, expand

MODELS = {"faces", "connector", "cross"}
FACE_KEYS = {"all", "side", "up", "down", "north", "south", "east", "west", "front"}
TINTS = {"grass", "foliage", "water"}
# Sheets drawn over 2x2 blocks (leaf clumps, ground cover, two-block plants) and the model each needs.
SHEETS = {"bushy": "faces", "cover": "faces", "tall": "cross"}
RENDER = {"opaque", "cutout", "translucent"}
HEX = re.compile(r"^#[0-9a-fA-F]{6}$")
TWO_WIDE = re.compile(r"_(clump|sward)$")  # how a layer without blocks.json names its 2x2-block sheets
KEY = re.compile(r"^[a-z0-9_]+(:[a-z0-9_]+)?$")
BLOCK_KEY = re.compile(r"^[a-z0-9_]+(:[a-z0-9_]+){0,2}$")  # base:name:east names a facing


def sheets_of(spec):
    """The 2x2-block sheets of a block by field; `high` is the one inside `cover`."""
    drawn = {field: spec[field] for field in SHEETS if field in spec}
    if isinstance(spec.get("cover"), dict) and "high" in spec["cover"]:
        drawn["high"] = spec["cover"]["high"]
    return drawn


def load(path, errors):
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as e:
        errors.append(f"{path}: {e}")
        return None


def tex_size(pack, kind, name):
    path = pack / "textures" / kind / (name + ".png")
    if not path.is_file():
        return None
    with Image.open(path) as im:
        return im.size


def face_textures(face):
    if isinstance(face, str):
        return [face]
    return [face.get("texture")] + ([face["overlay"]] if "overlay" in face else [])


def check_block(pack, key, spec, tile, errors, templates=None):
    if not BLOCK_KEY.fullmatch(key):
        errors.append(f"block key '{key}' must be lowercase with optional namespace")
    model = spec.get("model")
    if model not in MODELS:
        errors.append(f"{key}: unknown model '{model}'")
        return
    if spec.get("render", "opaque") not in RENDER:
        errors.append(f"{key}: bad render mode")
    if "feature" in spec and spec["feature"] not in ("factory", "vault", "husbandry"):
        errors.append(f"{key}: feature must be factory, vault or husbandry")
    check_surface_fields(key, spec, errors)
    names = []
    if model == "faces":
        faces = spec.get("faces", {})
        if not faces or set(faces) - FACE_KEYS:
            errors.append(f"{key}: faces must use only {sorted(FACE_KEYS)}")
        for face in faces.values():
            names += face_textures(face)
            if isinstance(face, dict):
                for t in (face.get("tint"), face.get("overlay_tint")):
                    if t is not None and t not in TINTS:
                        errors.append(f"{key}: unknown tint '{t}'")
    elif model == "cross":
        names = [spec.get("texture")]
    else:
        names = [spec.get("core"), spec.get("arm")]
        if model == "connector" and not 1 <= spec.get("radius_px", 0) <= tile // 2:
            errors.append(f"{key}: radius_px out of range")
    for name in names:
        size = tex_size(pack, "block", name) if name else None
        if size is None:
            errors.append(f"{key}: missing texture block/{name}")
        elif size[0] != tile or size[1] % tile:
            errors.append(f"{key}: block/{name} is {size}, width must be {tile} and height a multiple")
    if not isinstance(spec.get("joins_slope", False), bool):
        errors.append(f"{key}: joins_slope must be true or false")
    for field, sheet in sheets_of(spec).items():  # one texture over 2x2 blocks
        wants = SHEETS.get(field, "faces")
        sheet = sheet if isinstance(sheet, dict) else {}
        size = tex_size(pack, "block", sheet["texture"]) if "texture" in sheet else None
        if model != wants or size != (tile * 2, tile * 2) or sheet.get("tint", "foliage") not in TINTS:
            errors.append(f"{key}: {field} needs a {wants} model, a texture of {tile * 2} px square and an optional known tint")
        if field == "tall" and not 0 < sheet.get("height", 2) <= 2:
            errors.append(f"{key}: tall height must be above 0 and at most 2")
        if field == "cover" and not 0 < sheet.get("amount", 0) <= 1:
            errors.append(f"{key}: cover amount must be above 0 and at most 1")
    if "petals" in spec:  # blossom: one of 4x4 cells of a clump-sized sheet
        p = spec["petals"] if isinstance(spec["petals"], dict) else {}
        size = tex_size(pack, "block", p["texture"]) if "texture" in p else None
        if model != "cross" or size != (tile * 2, tile * 2) or p.get("cell") not in range(16) or p.get("height") not in range(1, 16):
            errors.append(f"{key}: petals needs a cross model, a texture of {tile * 2} px square, cell 0-15 and height 1-15")
    if "tag_overlay" in spec:  # the icon is chosen per instance; check it with the first one
        check_parts(pack, key, spec["tag_overlay"], tile, errors, templates, {"icon": "tag_icon_0"})
    if "parts" in spec:
        check_parts(pack, key, spec["parts"], tile, errors, templates)
    anim = spec.get("animation")
    if anim and not (pack / "textures" / "block" / (anim + ".anim.json")).is_file():
        errors.append(f"{key}: missing animation meta for {anim}")
    light = spec.get("light")
    if light and not (0 <= light.get("level", -1) <= 15 and HEX.match(light.get("color", ""))):
        errors.append(f"{key}: light needs level 0-15 and #rrggbb color")


def check_parts(pack, key, parts, tile, errors, templates=None, fill=None):
    """Optional 3D geometry: boxes in 1/16 units with per-face textures."""
    parts = expand(key, parts, templates, errors, fill) if isinstance(parts, dict) else parts
    if not isinstance(parts, dict) or not parts or set(parts) - set(LIMITS) - {"rotate_y", "fence"}:
        errors.append(f"{key}: parts must use only {sorted(LIMITS)}, rotate_y and fence")
        return
    turns = parts.get("rotate_y", 0)
    if isinstance(turns, bool) or turns not in (0, 1, 2, 3):
        errors.append(f"{key}: parts.rotate_y must be 0 to 3 quarter turns")
    for group, boxes in parts.items():
        if group == "rotate_y":
            continue
        if group == "fence":
            if boxes is not True or "arm" not in parts:
                errors.append(f"{key}: parts.fence is only for shapes with arms and must be true")
            continue
        if not isinstance(boxes, list) or not 1 <= len(boxes) <= LIMITS[group]:
            errors.append(f"{key}: parts.{group} needs 1 to {LIMITS[group]} boxes after expansion")
            continue
        for b in boxes:
            lo, hi, faces = b.get("from"), b.get("to"), b.get("faces", {})
            nums = isinstance(lo, list) and isinstance(hi, list) and len(lo) == len(hi) == 3 and all(
                isinstance(a, (int, float)) and not isinstance(a, bool) for a in lo + hi)
            if not nums or any(not 0 <= a < c <= 16 for a, c in zip(lo, hi)):
                errors.append(f"{key}: parts.{group} box outside 0..16 or empty")
                continue
            if any(a * 2 != int(a * 2) for a in lo + hi):
                errors.append(f"{key}: parts.{group} coordinates must be multiples of 0.5")
                continue
            if not faces or set(faces) - FACE_KEYS:
                errors.append(f"{key}: parts.{group} faces must use only {sorted(FACE_KEYS)}")
            for flag in ("glow", "flame"):
                if not isinstance(b.get(flag, False), bool):
                    errors.append(f"{key}: parts.{group} {flag} must be true or false")
            if "tilt" in b:
                check_tilt(key, group, b["tilt"], errors)
            for name in faces.values():
                if not isinstance(name, str) or tex_size(pack, "block", name) is None:
                    errors.append(f"{key}: parts texture block/{name} missing")


def check_tags(pack, errors):
    """models/tags.json: existing icon textures, up to 256 #rrggbb colors, and optional
    presets with unique ids 1 to 65535 (0 is untagged) whose icon and color indexes exist."""
    data = load(pack / "models" / "tags.json", errors)
    if data is None:
        return
    icons, colors = data.get("icons", []), data.get("colors", [])
    for name in icons:
        if tex_size(pack, "block", name) is None:
            errors.append(f"tags.json: missing icon texture block/{name}")
    if not icons or not 1 <= len(colors) <= 256 or any(not HEX.match(c) for c in colors):
        errors.append("tags.json: needs icons and 1 to 256 #rrggbb colors")
        return
    seen = set()
    for t in data.get("presets", []):
        tid = t.get("id")
        if not isinstance(tid, int) or not 1 <= tid <= 65535 or tid in seen:
            errors.append(f"tags.json: bad or duplicate preset id {tid}")
        seen.add(tid)
        if not (isinstance(t.get("icon"), int) and 0 <= t["icon"] < len(icons)
                and isinstance(t.get("color"), int) and 0 <= t["color"] < len(colors)):
            errors.append(f"tags.json: preset {tid} has a bad icon or color index")


def check_pack(pack):
    pack, errors = Path(pack), []
    meta = load(pack / "pack.json", errors)
    if meta is None:
        return errors
    if meta.get("format_version") != 1:
        errors.append("pack.json: format_version must be 1")
    tile = meta.get("tile_size")
    if tile not in (16, 32, 64, 128):
        errors.append("pack.json: tile_size must be 16, 32, 64 or 128")
        return errors
    for field in ("id", "name", "version"):
        if not meta.get(field):
            errors.append(f"pack.json: missing {field}")
    layer = not (pack / "blocks.json").is_file()  # textures only, on top of the default pack
    data = {} if layer else load(pack / "blocks.json", errors)
    tpl_file = pack / "models" / "templates.json"
    templates = (load(tpl_file, errors) or {}).get("templates", {}) if tpl_file.is_file() else {}
    for key, spec in (data or {}).get("blocks", {}).items():
        check_block(pack, key, spec, tile, errors, templates)
    if (pack / "models" / "tags.json").is_file():
        check_tags(pack, errors)
    if (pack / "models" / "icons.json").is_file():
        check_icons(pack, errors, tile)
    clumps = {sheet.get("texture") for b in ((data or {}).get("blocks") or {}).values() for sheet in [*sheets_of(b).values(), b.get("petals")] if isinstance(sheet, dict)}
    for sub in sorted((pack / "textures").glob("*/*.png")) if (pack / "textures").is_dir() else []:
        with Image.open(sub) as im:
            if im.mode != "RGBA" and im.mode != "P":
                errors.append(f"{sub.name}: PNG must be RGBA")
            clump = bool(TWO_WIDE.search(sub.stem.removesuffix("_m"))) if layer else sub.stem.removesuffix("_m") in clumps
            if im.size[0] != (2 * tile if clump else tile) and sub.parent.name in ("block", "item"):
                errors.append(f"{sub.name}: width {im.size[0]} != tile_size {tile}")
    for anim in (pack / "textures" / "block").glob("*.anim.json"):
        info = load(anim, errors) or {}
        size = tex_size(pack, "block", anim.name[: -len(".anim.json")])
        if not size or size[1] != tile * info.get("frames", 0) or info.get("frame_ticks", 0) < 1:
            errors.append(f"{anim.name}: frames must match strip height, frame_ticks >= 1")
    for cmap in ("grass", "foliage"):
        path = pack / "colormaps" / (cmap + ".png")
        if path.is_file():
            with Image.open(path) as im:
                if im.size != (32, 32):
                    errors.append(f"colormaps/{cmap}.png must be 32x32")
    check_surfaces(pack, errors)
    check_gui(pack, errors)
    check_layers(pack, errors)
    check_fonts(pack, errors)
    env = pack / "environment.json"
    if env.is_file():
        for color in re.findall(r'"(#[^"]*)"', env.read_text(encoding="utf-8")):
            if not HEX.match(color):
                errors.append(f"environment.json: bad color {color}")
    return errors


def check_gui(pack, errors):
    data = load(pack / "gui.json", errors) if (pack / "gui.json").is_file() else None
    for name, el in (data or {}).get("elements", {}).items():
        size = tex_size(pack, "gui", el.get("texture", ""))
        if size is None:
            errors.append(f"gui.json: {name} has no texture gui/{el.get('texture')}")
            continue
        cut = el.get("slice")
        if cut and (len(cut) != 4 or 2 * max(cut) >= min(size)):
            errors.append(f"gui.json: {name} slice {cut} does not fit {size}")


def check_fonts(pack, errors):
    for meta in sorted((pack / "font").glob("*.json")) if (pack / "font").is_dir() else []:
        info = load(meta, errors) or {}
        try:
            cw, ch = info["cell"]
            with Image.open(pack / "font" / (info["texture"] + ".png")) as im:
                if im.size != (info["columns"] * cw, info["rows"] * ch):
                    errors.append(f"{meta.name}: atlas size {im.size} does not match cell grid")
            if len(info["advance"]) != info["columns"] * info["rows"]:
                errors.append(f"{meta.name}: advance needs one entry per cell")
        except (KeyError, OSError, ValueError) as e:
            errors.append(f"{meta.name}: {e!r}")


def check_layers(pack, errors):
    if not (pack / "compose.json").is_file():
        return
    mats = (load(pack / "materials.json", errors) or {}) if (pack / "materials.json").is_file() else {}
    rules = (load(pack / "compose.json", errors) or {}).get("families", {})
    for name, spec in mats.get("materials", {}).items():
        colors = spec.get("ramp") or [spec.get("color", "")]
        if not KEY.fullmatch(name) or not all(HEX.match(c) for c in colors) or len(spec.get("ramp", [0] * 5)) != 5:
            errors.append(f"materials.json: bad material {name}")
    for fam, rule in rules.items():
        if rule.get("group") not in mats.get("groups", {}):
            errors.append(f"compose.json: {fam} uses unknown group {rule.get('group')}")
        if "{material}" not in rule.get("name", ""):
            errors.append(f"compose.json: {fam} name needs {{material}}")
        for layer in rule.get("layers", []):
            if "template" in layer and not (pack / "templates" / (layer["template"] + ".png")).is_file():
                errors.append(f"compose.json: {fam} missing template {layer['template']}")
            if "texture" in layer and not (pack / "textures" / (layer["texture"] + ".png")).is_file():
                errors.append(f"compose.json: {fam} missing texture {layer['texture']}")


def main(argv):
    packs = [Path(a) for a in argv] or sorted(Path("assets/packs").glob("*"))
    failed = False
    for pack in packs:
        errors = check_pack(pack)
        failed |= bool(errors)
        print(f"{pack}: " + ("ok" if not errors else f"{len(errors)} error(s)"))
        for e in errors:
            print("  " + e)
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
