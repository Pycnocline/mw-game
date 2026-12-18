"""UI skin: nine-slice panels, slots, buttons, bars, tooltip and crosshair.
Drawn at 1x; the renderer scales by `scale` in gui.json (nearest neighbor)."""
from PIL import Image

from pack_palette import RAMPS, h, ramp, rgb

UI, ACC = RAMPS["ui"], RAMPS["accent"]
CLEAR = (0, 0, 0, 0)
BAR = {
    "amber": RAMPS["amber"], "teal": RAMPS["teal"],
    "good": ramp("#1f4a2c", "#2f7a3e", "#4fa85a", "#6cbf7a", "#a6e0a6"),
    "warn": ramp("#5a1a1a", "#8c2a28", "#b83a36", "#d9534f", "#f09a90"),
}


def box(w, hgt, fill, light, dark, notch=True, grain=0):
    """Beveled box: dark outline, light top/left edge, shaded bottom/right edge."""
    img = Image.new("RGBA", (w, hgt), CLEAR)
    for y in range(hgt):
        for x in range(w):
            c = fill
            if grain and h(x, y, 77) > 1 - grain:
                c = light
            if y == 1 and 1 <= x < w - 1:
                c = light
            if x == 1 and 1 <= y < hgt - 1:
                c = light
            if y == hgt - 2 and 1 <= x < w - 1 or x == w - 2 and 1 <= y < hgt - 1:
                c = dark
            if x in (0, w - 1) or y in (0, hgt - 1):
                c = UI[0]
            img.putpixel((x, y), c)
    if notch:
        for p in ((0, 0), (w - 1, 0), (0, hgt - 1), (w - 1, hgt - 1)):
            img.putpixel(p, CLEAR)
    return img


def panel():
    return box(16, 16, UI[2], UI[4], UI[1], grain=0.06)


def panel_inset():
    return box(16, 16, UI[1], UI[0], UI[3], notch=False)


def slot(state="normal"):
    fill = UI[3] if state == "hover" else UI[1]
    img = box(18, 18, fill, UI[0], UI[4], notch=False)
    if state == "selected":
        for i in range(18):
            for p in ((i, 0), (i, 17), (0, i), (17, i)):
                img.putpixel(p, ACC[3])
            for p in ((i, 1), (i, 16), (1, i), (16, i)):
                img.putpixel(p, ACC[1])
    return img


def button(state="normal"):
    fills = {"normal": (UI[4], UI[5], UI[2]), "hover": (UI[5], rgb("#6a8497"), UI[3]),
             "pressed": (UI[2], UI[1], UI[4]), "disabled": (UI[2], UI[3], UI[1])}
    fill, light, dark = fills[state]
    img = box(16, 16, fill, light, dark)
    if state == "pressed":
        img = box(16, 16, fill, dark, light)
    return img


def bar_bg():
    return box(16, 8, UI[1], UI[0], UI[3], notch=False)


def bar_fill(ramp_name):
    c = BAR[ramp_name]
    img = Image.new("RGBA", (16, 8), CLEAR)
    for y in range(1, 7):
        for x in range(16):
            img.putpixel((x, y), c[4] if y == 1 else c[3] if y < 4 else c[2] if y < 6 else c[1])
    return img


def tab(active):
    return box(16, 16, UI[4] if active else UI[2], UI[5] if active else UI[3], UI[1])


def tooltip():
    img = box(16, 16, rgb("#0a1014"), ACC[1], UI[0])
    return img


def crosshair():
    img = Image.new("RGBA", (16, 16), CLEAR)
    for i in list(range(3, 7)) + list(range(9, 13)):
        for p in ((i, 7), (i, 8), (7, i), (8, i)):
            img.putpixel(p, (233, 228, 216, 255))
    for i in (6, 9):
        img.putpixel((i, 7), (14, 20, 24, 255))
    return img


def gui_tiles():
    return {
        "panel": panel(), "panel_inset": panel_inset(),
        "slot": slot(), "slot_hover": slot("hover"), "slot_selected": slot("selected"),
        "button": button(), "button_hover": button("hover"),
        "button_pressed": button("pressed"), "button_disabled": button("disabled"),
        "bar_bg": bar_bg(), "bar_energy": bar_fill("amber"), "bar_progress": bar_fill("teal"),
        "bar_good": bar_fill("good"), "bar_warn": bar_fill("warn"),
        "tab": tab(False), "tab_active": tab(True), "tooltip": tooltip(), "crosshair": crosshair(),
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
