"""Non-cube shapes of the steam-age machines, as part templates.

Boxes are in 1/16 block units and every coordinate is a multiple of 0.5 (see
`pack_parts`); machines face north. Each look has a plinth, a body and the bits
that make it read as hand-built iron: the engine carries its cog on the front
and a chimney, the boiler a protruding firebox door and a steam dome, the tank
a dome with a valve and brass bands. Parameters are texture names only."""
from pack_parts import box, p

PARAMS = ["side", "top", "front"]


def _engine():
    side, top, front = p("side"), p("top"), p("front")
    return {"boxes": [
        box((0, 0, 0), (16, 3, 16), {"all": side, "up": top}),
        box((1, 3, 4), (15, 9, 15), {"side": side, "up": top, "down": top}),
        box((3, 3.5, 0.5), (13, 9.5, 4), {"all": side, "north": front}),  # cog flywheel standing proud of the front
        box((6, 5.5, 0), (10, 7.5, 0.5), top),  # hub cap
        box((2, 9, 6), (10, 13, 14), {"all": side, "up": top}),  # cylinder
        box((3, 13, 7), (9, 14, 13), top),
        box((11, 9, 10), (14, 12, 13), side),  # chimney base
        box((11.5, 12, 10.5), (13.5, 16, 12.5), top),  # chimney
        box((14, 4, 5), (16, 7, 8), top),  # side steam pipe stub
    ]}


def _boiler():
    side, top, front = p("side"), p("top"), p("front")
    return {"boxes": [
        box((0, 0, 0), (16, 2, 16), {"all": top}),
        box((1, 2, 1), (15, 11, 15), {"all": side, "north": front, "up": top}),
        box((3, 2, 0), (13, 8, 1), {"all": top, "north": front}),  # firebox door
        box((3, 11, 3), (9, 14, 9), {"all": top}),  # steam dome
        box((4, 14, 4), (8, 15, 8), side),
        box((10, 11, 9), (14, 14, 13), side),  # flue
        box((10.5, 14, 9.5), (13.5, 16, 12.5), side),  # chimney top
    ]}


def _tank():
    side, top, front = p("side"), p("top"), p("front")
    return {"boxes": [
        box((1, 0, 1), (15, 2, 15), {"all": side, "up": top}),
        box((2, 2, 2), (14, 12, 14), {"all": side, "north": front, "up": top}),
        box((1.5, 4, 1.5), (14.5, 5.5, 14.5), top),  # brass bands
        box((1.5, 8.5, 1.5), (14.5, 10, 14.5), top),
        box((4, 12, 4), (12, 14, 12), {"all": side, "up": top}),  # dome
        box((7, 14, 7), (9, 16, 9), top),  # valve stem
        box((5.5, 15, 7), (10.5, 16, 9), top),  # valve wheel
    ]}


def steam_templates():
    return {f"{k}": {"params": PARAMS, **fn()} for k, fn in
            (("steam_engine", _engine), ("steam_boiler", _boiler), ("steam_tank", _tank))}


def steam_parts(look):
    return {"template": look, "params": {"side": look + "_side", "top": look + "_top", "front": look + "_front"}}
