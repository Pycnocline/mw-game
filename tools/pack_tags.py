"""Group tags for conduits: the color list, icon list and preset tags of a pack.

A tag is instance state (an id kept with the world), never a block of its own, so any
number of tiers can carry any tag. The world holds each tag's name, icon index and
color index; the pack supplies what those indexes mean: `icons` (32 default texture
names, white on a dark plate) and `colors` (16 default hexes). The renderer draws the
`tag_plate` part with the tag's icon texture multiplied by the tag's color. `presets`
is an optional quick-pick list; nothing depends on it."""
from pack_canvas import Canvas
from pack_palette import RAMPS
from pack_tag_icons import ICONS, tag_icon

HULL = RAMPS["hull"]
# Sixteen distinct, evenly spread hues.
COLORS = (
    ("red", "#e8504a"), ("orange", "#f08a30"), ("amber", "#f5c030"), ("lime", "#a6d84a"),
    ("green", "#3cc470"), ("mint", "#4cd8b0"), ("cyan", "#38c8e8"), ("sky", "#4a98f0"),
    ("blue", "#4a64e0"), ("indigo", "#7a5ae0"), ("violet", "#a85ae8"), ("magenta", "#e050c8"),
    ("pink", "#f078a8"), ("brown", "#a8744a"), ("silver", "#b8c4d0"), ("white", "#f4f8ff"),
)
PRESET_ICONS = ("disc", "bar", "triangle", "diamond")


def tag_plate_edge(size):
    c = Canvas(size)
    c.rect(3, 3, 13, 13, HULL[1])
    c.rect(3, 3, 13, 4, HULL[3])
    return c.image()


def tag_tiles(size=16):
    tiles = {f"tag_icon_{i}": tag_icon(size, i) for i in range(len(ICONS))}
    tiles["tag_plate_edge"] = tag_plate_edge(size)
    return tiles


def tags_json():
    """Icons, colors and 64 presets (ids 1 to 64; id 0 means untagged and is never listed)."""
    presets = []
    for icon, icon_name in enumerate(PRESET_ICONS):
        for i, (name, _) in enumerate(COLORS):
            presets.append({"id": icon * 16 + i + 1, "name": f"{name}_{icon_name}", "icon": icon, "color": i})
    return {"format": 1, "icons": [f"tag_icon_{i}" for i in range(len(ICONS))],
            "colors": [c for _, c in COLORS], "presets": presets}
