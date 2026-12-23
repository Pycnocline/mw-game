"""Checks of surface maps (`textures/block/<tile>_m.png`) and of the block fields that go with them."""
import re

from PIL import Image


def check_surfaces(pack, errors):
    folder = pack / "textures" / "block"
    for path in sorted(folder.glob("*_m.png")):
        tile = folder / (path.stem[:-2] + ".png")
        if not tile.is_file():
            errors.append(f"{path.name}: no color texture {tile.name} in the same pack")
            continue
        with Image.open(path) as img, Image.open(tile) as color:
            if img.mode != "RGBA" or img.size != color.size:
                errors.append(f"{path.name}: must be RGBA and {color.size} like its color texture")
                continue
            metal, height = img.getchannel("G"), img.getchannel("A")
        if any(metal.histogram()[1:255]):
            errors.append(f"{path.name}: metal (green) must be 0 or 255")
        if height.getextrema()[0] < 1:
            errors.append(f"{path.name}: height (alpha) must be 1 to 255")


def check_surface_fields(key, spec, errors):
    if "joins" in spec and (spec["joins"] not in ("line", "sheet") or spec.get("model") != "faces"):
        errors.append(f"{key}: joins must be line or sheet, on a faces model")
    for field, top in (("translucency", 1), ("emission", 64)):
        value = spec.get(field, 0)
        if isinstance(value, bool) or not isinstance(value, (int, float)) or not 0 <= value <= top:
            errors.append(f"{key}: {field} must be a number from 0 to {top}")
    if spec.get("soaks", "no") not in ("no", "sand", "cloth", "turf"):
        errors.append(f"{key}: soaks must be no, sand, cloth or turf")
    if "inside" in spec:
        inside = spec["inside"] if isinstance(spec["inside"], dict) else {}
        if not re.fullmatch(r"#[0-9a-fA-F]{6}", str(inside.get("tint"))):
            errors.append(f"{key}: inside needs a tint written as #rrggbb")
        cloudy = inside.get("cloudy", 0)
        if isinstance(cloudy, bool) or not isinstance(cloudy, (int, float)) or not 0 <= cloudy <= 1:
            errors.append(f"{key}: inside.cloudy must be a number from 0 to 1")
