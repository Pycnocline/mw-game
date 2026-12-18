"""Layered textures: material ramps, index templates and composition rules.

Reference implementation of the `materials.json` / `templates/` / `compose.json`
parts of format v1. A renderer may compose at load time; `bake` writes the same
images to disk for tools and for old renderers.

Usage: python3 -B tools/pack_compose.py PACK OUT
"""
import json
import sys
from pathlib import Path

from PIL import Image

# Five tones per material, dark to light. Each target mixes into the base color
# by an integer percentage, so every implementation gets identical bytes.
TARGETS = ((0x10, 0x14, 0x1E, 72), (0x1C, 0x25, 0x40, 45), None, (0xFF, 0xE6, 0xB4, 30), (0xFF, 0xFA, 0xF0, 62))


def mix(a, b, w):
    return (a * (100 - w) + b * w + 50) // 100


def hex_rgb(text):
    return tuple(int(text[i:i + 2], 16) for i in (1, 3, 5))


def derive_ramp(color):
    base = hex_rgb(color) if isinstance(color, str) else tuple(color)
    ramp = []
    for t in TARGETS:
        rgb = base if t is None else tuple(mix(base[k], t[k], t[3]) for k in range(3))
        ramp.append(rgb + (255,))
    return ramp


def material_ramp(spec):
    if "ramp" in spec:
        return [hex_rgb(c) + (255,) for c in spec["ramp"]]
    return derive_ramp(spec["color"])


def apply_template(template, ramp):
    """Template red channel 0..4 picks a ramp tone; alpha is the mask."""
    out = Image.new("RGBA", template.size, (0, 0, 0, 0))
    for y in range(template.height):
        for x in range(template.width):
            r, _, _, a = template.getpixel((x, y))
            if a:
                out.putpixel((x, y), ramp[min(r, 4)][:3] + (a,))
    return out


def load_json(pack, name):
    return json.loads((Path(pack) / name).read_text(encoding="utf-8"))


def compose(pack, family, material, materials=None, rules=None):
    """Return the image for one family and material of a pack."""
    pack = Path(pack)
    materials = materials or load_json(pack, "materials.json")["materials"]
    rules = rules or load_json(pack, "compose.json")["families"]
    fam, spec = rules[family], materials[material]
    img = None
    for layer in fam["layers"]:
        if "texture" in layer:
            part = Image.open(pack / "textures" / (layer["texture"] + ".png")).convert("RGBA")
        else:
            tpl = Image.open(pack / "templates" / (layer["template"] + ".png")).convert("RGBA")
            source = layer.get("ramp", "material")
            part = apply_template(tpl, material_ramp(spec) if source == "material" else material_ramp(materials[source]))
        if img is None:
            img = part
        else:
            img.alpha_composite(part)
    return img


def texture_name(family, material, rules):
    return rules[family]["name"].format(material=material)


def bake(pack, out):
    pack, out = Path(pack), Path(out)
    materials = load_json(pack, "materials.json")
    rules = load_json(pack, "compose.json")["families"]
    count = 0
    for family, fam in sorted(rules.items()):
        for material in materials["groups"][fam["group"]]:
            img = compose(pack, family, material, materials["materials"], rules)
            path = out / "textures" / (fam["kind"]) / (texture_name(family, material, rules) + ".png")
            path.parent.mkdir(parents=True, exist_ok=True)
            img.save(path, format="PNG")
            count += 1
    return count


if __name__ == "__main__":
    print(bake(sys.argv[1], sys.argv[2]), "textures")
