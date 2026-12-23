"""Creature skins: six flat colour tiles per species (coat, under, trim, dark,
accent, eye), matched by the part tables of the client's creature models. The
shapes carry the design, so each tile is a calm colour with sparse patches.
All colours and figures are original to this pack."""
from pack_canvas import Canvas
from pack_palette import h, ramp

_SLOTS = ("coat", "under", "trim", "dark", "accent", "eye")

# One (base, lighter/darker spread) entry per slot.
_SPECIES = {
    "hound": ("#c08a4e", "#ecd9b4", "#d9b34a", "#3b2a22", "#a8432c", "#1c1a18"),
    "dairy": ("#e8e0cf", "#d99c94", "#cdb98a", "#4a3a30", "#6e4a34", "#1c1a18"),
    "fowl": ("#ece6da", "#d6cbb4", "#c9402e", "#2e2a28", "#e59a2c", "#1c1a18"),
    "shocker": ("#c7a555", "#e0c983", "#6f6a5e", "#3c3a36", "#b4673a", "#8ff0ff"),
    "blinker": ("#2d2547", "#4a3d72", "#5c4a8a", "#191428", "#7a62b4", "#d59bff"),
    "fleece": ("#f0ede5", "#dec7ae", "#9c928a", "#403a36", "#f8f4e8", "#221c18"),
}


def _shade(colour, k):
    rgb = [int(colour[i:i + 2], 16) for i in (1, 3, 5)]
    return "#" + "".join(f"{max(0, min(255, round(v * k))):02x}" for v in rgb)


def _tile(colour, seed):
    colors = ramp(*(_shade(colour, k) for k in (0.82, 0.91, 1.0, 1.07, 1.14)))

    def draw(size):
        c = Canvas(size)
        c.rect(0, 0, 16, 16, colors[2])
        for y in range(0, 16, 2):
            for x in range(0, 16, 2):
                v = h(x, y, seed)
                if v < 0.12 or v > 0.88:
                    c.rect(x, y, x + 2, y + 2, colors[1 if v < 0.5 else 3])
        c.rect(0, 14, 16, 16, colors[1])
        return c.image()

    return draw


def creature_tiles(size):
    """Every creature skin tile by name, drawn natively at `size`."""
    out = {}
    for n, (species, colours) in enumerate(_SPECIES.items()):
        for k, (slot, colour) in enumerate(zip(_SLOTS, colours)):
            out[f"creature_{species}_{slot}"] = _tile(colour, 500 + n * 10 + k)(size)
    out["creature_hurt"] = _tile("#d2483a", 590)(size)
    return out
