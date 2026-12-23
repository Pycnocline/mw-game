"""Signal circuit blocks: wires, switches, the lamp and the logic parts.

Names mirror `mw_circuit::Piece`. Parts are drawn facing north: the front looks at the player and the
signal leaves through the back (south), so the symbol's arrow points south. All of them sit at the
height of the wire's core, so wire arms meet their pins.
"""
from pack_canvas import Canvas

WIRES = {"": (196, 92, 48), "_blue": (58, 108, 208), "_green": (66, 158, 84), "_yellow": (214, 176, 54)}
LEDS = {"": (74, 40, 38), "_on": (255, 214, 110), "_busy": (222, 126, 58)}
FACINGS = {"": 0, ":east": 1, ":south": 2, ":west": 3}
CASE, CASE_DARK, CASE_EDGE, INK = (92, 98, 112), (66, 71, 84), (120, 127, 142), (226, 232, 240)
CHIP, CONTACT = (44, 52, 62), (206, 176, 104)
TONES = {"": (92, 196, 108), "_yellow": (232, 190, 64), "_red": (222, 82, 64)}
GATES = ("inverter", "delay", "delay_2", "delay_4", "delay_8", "gate", "gate_xor", "compare",
         "compare_subtract", "latch", "pin")


def box(lo, hi, faces, **more):
    return {"from": lo, "to": hi, "faces": faces if isinstance(faces, dict) else {"all": faces}, **more}


def entry(parts, tex):
    return {"model": "faces", "render": "cutout", "faces": {"all": tex}, "parts": parts}


def wire(tex):
    return entry({"core": [box([6.5] * 3, [9.5] * 3, tex)], "arm": [box([9.5, 7, 7], [16, 9, 9], tex)]}, tex)


def lever(on):
    lean = {"tilt": {"deg": 30, "dir": "south", "pivot": [8, 1, 8], "shift": [0, 0, 0]}} if on else {}
    tip = "signal_led_on" if on else "signal_led"
    return entry({"boxes": [box([5, 0, 4], [11, 2, 12], "stone"), box([7, 1, 7], [9, 9, 9], "planks", **lean),
                            box([6.5, 9, 6.5], [9.5, 11, 9.5], tip, **lean)]}, "stone")


def gate(kind, look, turns):
    led = "signal_led" + look
    pins = [([6.5, 6.5, 0], [9.5, 9.5, 2]), ([0, 6.5, 6.5], [2, 9.5, 9.5]), ([14, 6.5, 6.5], [16, 9.5, 9.5])]
    boxes = [box([2, 5, 2], [14, 11, 14], {"all": "signal_case", "up": "signal_top_" + kind}),
             box([6.5, 6.5, 14], [9.5, 9.5, 16], led), box([7, 11, 11], [9, 12, 13], led)]
    boxes += [box(lo, hi, "signal_case") for lo, hi in pins]
    parts = {"boxes": boxes}
    if turns:
        parts["rotate_y"] = turns
    return entry(parts, "signal_case")


def chip(on, turns):
    """A flat package with a contact on every side; the notch marks the side that was north when it was packed."""
    led = "signal_led_on" if on else "signal_led"
    boxes = [box([2, 5, 2], [14, 10, 14], {"all": "signal_chip_side", "up": "signal_top_chip"}),
             box([11, 10, 11], [13, 11, 13], led)]
    boxes += [box(lo, hi, "signal_contact") for lo, hi in (
        ([6.5, 6.5, 0], [9.5, 9.5, 2]), ([6.5, 6.5, 14], [9.5, 9.5, 16]),
        ([0, 6.5, 6.5], [2, 9.5, 9.5]), ([14, 6.5, 6.5], [16, 9.5, 9.5]))]
    parts = {"boxes": boxes}
    if turns:
        parts["rotate_y"] = turns
    return entry(parts, "signal_chip_side")


def signal_blocks():
    """Entries without the base: prefix."""
    out = {"signal_wire" + c: wire("signal_wire" + c) for c in WIRES}
    for on, height in (("", 1), ("_on", 0.5)):
        out["pressure_plate_wood" + on] = entry({"boxes": [box([1, 0, 1], [15, height, 15], "planks")]}, "planks")
    out["button"] = entry({"boxes": [box([5, 0, 6], [11, 2, 10], "planks")]}, "planks")
    out["button_on"] = entry({"boxes": [box([5, 0, 6], [11, 1, 10], "planks")]}, "planks")
    out["lever"], out["lever_on"] = lever(False), lever(True)
    for look in LEDS:
        out["signal_lamp" + look] = {"model": "faces", "faces": {"all": "signal_lamp" + look}}
        for kind in GATES:
            for facing, turns in FACINGS.items():
                out[f"signal_{kind}{look}{facing}"] = gate(kind, look, turns)
    for on in (False, True):
        for facing, turns in FACINGS.items():
            out["signal_chip" + "_on" * on + facing] = chip(on, turns)
    for tone, color in TONES.items():
        name = "indicator_lamp" + tone
        out[name] = {"model": "faces", "faces": {"all": name}, "light": {"color": "#%02x%02x%02x" % color, "level": 5}}
    out["signal_lamp_on"]["light"] = {"color": "#ffd67a", "level": 14}
    return out


def _solid(c, t=1.0):
    return tuple(min(255, round(v * t)) for v in c) + (255,)


def _wire_tile(color, size):
    c = Canvas(size, _solid(color))
    c.rect(0, 0, 16, 7, _solid(color, 0.78))
    c.rect(0, 7, 16, 8, _solid(color, 1.25))
    for x in range(1, 16, 4):
        c.rect(x, 0, x + 1, 16, _solid(color, 0.62))
    return c.image()


def _led_tile(color, size):
    c = Canvas(size, _solid(color))
    c.rect(7, 7, 9, 9, _solid(color, 1.2))
    return c.image()


def _lamp_tile(color, size):
    c = Canvas(size, _solid(CASE_DARK))
    c.rect(1, 1, 15, 15, _solid(CASE_EDGE))
    c.rect(2, 2, 14, 14, _solid(color, 0.8))
    c.rect(3, 3, 13, 13, _solid(color))
    c.rect(4, 4, 7, 7, _solid(color, 1.3))
    for v in (6, 10):
        c.rect(v - 0.5, 2, v + 0.5, 14, _solid(CASE))
        c.rect(2, v - 0.5, 14, v + 0.5, _solid(CASE))
    return c.image()


def _case(size):
    c = Canvas(size, _solid(CASE))
    c.rect(0, 0, 16, 6, _solid(CASE_EDGE))
    c.rect(0, 10, 16, 16, _solid(CASE_DARK))
    return c


def _top_tile(kind, size):
    """Symbol in the middle of the top, the arrow at the bottom points to the output."""
    c = Canvas(size, _solid(CASE_EDGE))
    c.rect(3, 3, 13, 13, _solid(CASE_DARK))
    ink = _solid(INK)

    def dots(cells):
        for x, y in cells:
            c.rect(x, y, x + 1, y + 1, ink)

    if kind == "inverter":
        c.poly([(5, 4), (11, 4), (8, 8)], ink)
        c.rect(7, 9, 9, 11, _solid(LEDS["_busy"]))
    elif kind.startswith("delay"):
        for i in range({"delay": 1, "delay_2": 2, "delay_4": 3, "delay_8": 4}[kind]):
            c.rect(4, 4 + i * 2, 12, 5 + i * 2, ink)
    elif kind == "gate":
        c.rect(5, 4, 11, 7, ink)
        c.rect(6, 7, 10, 9, ink)
    elif kind == "gate_xor":
        dots([(5 + i, 4 + i) for i in range(6)] + [(10 - i, 4 + i) for i in range(6)])
    elif kind == "compare":
        dots([(5, 4), (6, 5), (7, 6), (8, 6), (9, 5), (10, 4)])
        c.rect(5, 8, 11, 9, ink)
    elif kind == "compare_subtract":
        c.rect(5, 6, 11, 8, ink)
    elif kind == "pin":
        c.rect(7, 4, 9, 9, ink)
        c.poly([(4, 8), (12, 8), (8, 12)], ink)
    else:  # latch
        c.rect(5, 6, 11, 10, ink)
        c.rect(6, 4, 7, 6, ink)
        c.rect(9, 4, 10, 6, ink)
        c.rect(6, 4, 10, 5, ink)
    return c.image()


def _chip_top(size):
    c = Canvas(size, _solid(CHIP))
    c.rect(1, 1, 15, 15, _solid(CHIP, 1.35))
    c.rect(2, 2, 14, 14, _solid(CHIP, 1.1))
    c.rect(6, 1, 10, 3, _solid(CHIP, 0.6))
    for v in (5, 8, 11):
        c.rect(4, v, 9, v + 1, _solid(CONTACT, 0.8))
    return c.image()


def _flat_tile(color, size):
    c = Canvas(size, _solid(color))
    c.rect(0, 0, 16, 7, _solid(color, 1.2))
    return c.image()


def signal_tiles(size):
    out = {"signal_wire" + k: _wire_tile(v, size) for k, v in WIRES.items()}
    out.update({"signal_led" + k: _led_tile(v, size) for k, v in LEDS.items()})
    out.update({"signal_lamp" + k: _lamp_tile(v, size) for k, v in LEDS.items()})
    out.update({"indicator_lamp" + k: _lamp_tile(v, size) for k, v in TONES.items()})
    out.update({"signal_top_" + k: _top_tile(k, size) for k in GATES})
    out["signal_top_chip"] = _chip_top(size)
    out["signal_chip_side"], out["signal_contact"] = _flat_tile(CHIP, size), _flat_tile(CONTACT, size)
    out["signal_case"] = _case(size).image()
    return out
