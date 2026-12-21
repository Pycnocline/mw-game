"""UI skin: nine-slice panels, slots, buttons, bars, tooltip and crosshair.
Drawn natively at any tile size in design units (16 per tile; slots are 18 wide,
bars 8 tall). Raised parts are lit from the top left, recessed parts from the
bottom right; high detail adds a soft vertical gradient and a glossy edge.
The renderer scales by `scale` in gui.json (nearest neighbor)."""
from pack_canvas import Canvas
from pack_palette import RAMPS, ramp, rgb

UI, ACC = RAMPS["ui"], RAMPS["accent"]
BAR = {
    "amber": RAMPS["amber"], "teal": RAMPS["teal"],
    "good": ramp("#1f4a2c", "#2f7a3e", "#4fa85a", "#6cbf7a", "#a6e0a6"),
    "warn": ramp("#5a1a1a", "#8c2a28", "#b83a36", "#d9534f", "#f09a90"),
}


def _mix(a, b, t):
    return tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(4))


def box(size, w, hgt, fill, light, dark, notch=True, tone=0.10, rows=None):
    """Beveled box: dark outline, light top/left edge, shaded bottom/right edge.
    `tone` is how far the fill shifts from top to bottom in high detail."""
    c = Canvas(size, rows=rows or hgt)
    c.rect(0, 0, w, hgt, UI[0])
    c.rect(1, 1, w - 1, hgt - 1, fill)
    if c.hd and tone:
        c.gradient(1, 1, w - 1, hgt - 1, _mix(fill, light, tone), _mix(fill, dark, tone))
    c.rect(1, 1, w - 1, 2, light)
    c.rect(1, 1, 2, hgt - 1, light)
    c.rect(1, hgt - 2, w - 1, hgt - 1, dark)
    c.rect(w - 2, 1, w - 1, hgt - 1, dark)
    if notch:
        for x, y in ((0, 0), (w - 1, 0), (0, hgt - 1), (w - 1, hgt - 1)):
            c.rect(x, y, x + 1, y + 1, (0, 0, 0, 0))
    return c


def _speckle(c, size_w, seed=77):
    from pack_palette import h
    if c.hd:
        return
    for y in range(2, 14):
        for x in range(2, size_w - 2):
            if h(x, y, seed) > 0.94:
                c.pixel(x, y, UI[4])


def panel(size):
    c = box(size, 16, 16, UI[2], UI[4], UI[1], tone=0.06)
    _speckle(c, 16)
    return c.image()


def panel_inset(size):
    return box(size, 16, 16, UI[1], UI[0], UI[3], notch=False, tone=0.14).image()


def slot(size, state="normal"):
    fill = UI[3] if state == "hover" else UI[1]
    c = box(size, 18, 18, fill, UI[0], UI[4], notch=False, tone=0.16)
    if state == "selected":
        c.rect(0, 0, 18, 18, ACC[3])
        c.rect(1, 1, 17, 17, ACC[1])
        c.rect(2, 2, 16, 16, UI[1])
        c.rect(2, 2, 16, 3, UI[0])
        c.rect(2, 2, 3, 16, UI[0])
        if c.hd:
            c.gradient(3, 3, 15, 15, UI[1], UI[2])
        c.rect(0, 0, 18, 1, ACC[4])
        c.rect(0, 0, 1, 18, ACC[4])
    return c.image()


def button(size, state="normal"):
    fills = {"normal": (UI[4], UI[5], UI[2]), "hover": (UI[5], rgb("#6a8497"), UI[3]),
             "pressed": (UI[2], UI[1], UI[4]), "disabled": (UI[2], UI[3], UI[1])}
    fill, light, dark = fills[state]
    if state == "pressed":
        return box(size, 16, 16, fill, dark, light, tone=0.12).image()
    return box(size, 16, 16, fill, light, dark, tone=0.14 if state != "disabled" else 0.04).image()


def bar_bg(size):
    return box(size, 16, 8, UI[1], UI[0], UI[3], notch=False, tone=0.16).image()


def bar_fill(size, name):
    r = BAR[name]
    c = Canvas(size, rows=8)
    for y0, y1, col in ((1, 2, r[4]), (2, 4, r[3]), (4, 6, r[2]), (6, 7, r[1])):
        c.rect(0, y0, 16, y1, col)
    if c.hd:
        c.gradient(0, 2, 16, 6, r[3], r[2])
        c.rect(0, 1, 16, 1.5, _mix(r[4], (255, 255, 255, 255), 0.35))
    return c.image()


def tab(size, active):
    return box(size, 16, 16, UI[4] if active else UI[2], UI[5] if active else UI[3], UI[1], tone=0.12).image()


def tooltip(size):
    return box(size, 16, 16, rgb("#0a1014"), ACC[1], UI[0], tone=0.0).image()


def crosshair(size):
    c = Canvas(size)
    ink, edge = (233, 228, 216, 255), (14, 20, 24, 255)
    for x0, y0, x1, y1 in ((3, 7, 7, 9), (9, 7, 13, 9), (7, 3, 9, 7), (7, 9, 9, 13)):
        c.rect(x0, y0, x1, y1, ink)
    for x, y in ((6, 7), (9, 7)):
        c.rect(x, y, x + 1, y + 1, edge)
    return c.image()


def gui_tiles(size=16):
    return {
        "panel": panel(size), "panel_inset": panel_inset(size),
        "slot": slot(size), "slot_hover": slot(size, "hover"), "slot_selected": slot(size, "selected"),
        "button": button(size), "button_hover": button(size, "hover"),
        "button_pressed": button(size, "pressed"), "button_disabled": button(size, "disabled"),
        "bar_bg": bar_bg(size), "bar_energy": bar_fill(size, "amber"), "bar_progress": bar_fill(size, "teal"),
        "bar_good": bar_fill(size, "good"), "bar_warn": bar_fill(size, "warn"),
        "tab": tab(size, False), "tab_active": tab(size, True), "tooltip": tooltip(size), "crosshair": crosshair(size),
    }


def gui_manifest(k=1):
    nine = {"panel": 4, "panel_inset": 3, "button": 4, "button_hover": 4, "button_pressed": 4,
            "button_disabled": 4, "tab": 4, "tab_active": 4, "tooltip": 4, "bar_bg": 2}
    elements = {n: {"texture": n, "slice": [v * k] * 4} for n, v in nine.items()}
    for n in ("slot", "slot_hover", "slot_selected", "crosshair", "bar_energy", "bar_progress",
              "bar_good", "bar_warn"):
        elements[n] = {"texture": n}
    return {"scale": 2 if k == 1 else 2 / k, "elements": elements, "colors": {
        "text": "#e9e4d8", "text_dim": "#8d9aa2", "accent": "#e0883a", "warn": "#d9534f",
        "good": "#6cbf7a", "energy": "#e8c43a", "shadow": "#0e1418"}}
