"""Shared surfaces for machine faces: the pearl casing, the recessed glass screen
and the status lights, with the finishing passes that only matter in high
detail (brushed grain, scanlines, a glass reflection). Callers keep drawing in
16 x 16 design units; `Panel.bloom` applies the screen finish and then the glow,
so a drawer that ends with `c.bloom()` needs no other change.
Light comes from the top left everywhere; see docs/design/art/style-guide.md."""
from PIL import Image, ImageDraw

from pack_canvas import Canvas
from pack_palette import RAMPS, h

PEARL, HULL = RAMPS["pearl"], RAMPS["hull"]
BODY, LIGHT, SHADE, EDGE = PEARL[3], PEARL[4], PEARL[2], PEARL[0]


class Panel(Canvas):
    """A canvas that remembers its glass screens and finishes them in `bloom`."""

    def __init__(self, size=16, base=None):
        super().__init__(size, base)
        self.screens = []

    def _overlay(self, draw_fn):
        layer = Image.new("RGBA", self.img.size, (0, 0, 0, 0))
        draw_fn(ImageDraw.Draw(layer))
        self.img = Image.alpha_composite(self.img, layer)
        self.draw = ImageDraw.Draw(self.img)

    def finish_screens(self):
        """Scanlines and one diagonal reflection per screen (high detail only)."""
        if not self.hd:
            return
        k = self.k

        def paint(d):
            for x0, y0, x1, y1 in self.screens:
                a, b, c, e = (round(v * k) for v in (x0 + 0.5, y0 + 0.5, x1 - 0.5, y1 - 0.5))
                step = max(2, round(k * 0.5))
                for y in range(b, e, step * 2):
                    d.rectangle([a, y, c - 1, min(e - 1, y + step - 1)], fill=(0, 0, 0, 34))
                w, ht = c - a, e - b
                d.polygon([(a, b), (a + w * 0.55, b), (a, b + ht * 0.55)], fill=(255, 255, 255, 14))
                d.line([(a + w * 0.6, b), (a, b + ht * 0.6)], fill=(255, 255, 255, 18), width=max(1, round(k * 0.3)))
        self._overlay(paint)

    def bloom(self, strength=0.6, threshold=200):
        self.finish_screens()
        super().bloom(strength, threshold)

    def grain(self, x0, y0, x1, y1, seed, amp=7):
        """Fine horizontal brushed streaks: each device row gets a small brightness offset."""
        if not self.hd:
            return
        px = self.img.load()
        a, b, c, e = (round(v * self.k) for v in (x0, y0, x1, y1))
        for y in range(b, e):
            d = int((h(y // max(1, self.ss // 2), 0, seed) - 0.5) * 2 * amp)
            for x in range(a, c):
                r, g, bl, al = px[x, y]
                px[x, y] = (max(0, min(255, r + d)), max(0, min(255, g + d)), max(0, min(255, bl + d)), al)


def casing(size, kind, trim=None):
    """Body with a bright top-left bevel, shaded bottom-right bevel and dark outline."""
    c = Panel(size)
    c.rect(0, 0, 16, 16, EDGE)
    c.gradient(1, 1, 15, 15, LIGHT if c.hd else BODY, SHADE if c.hd else BODY)
    if not c.hd:
        c.rect(1, 12, 15, 15, SHADE)
    c.grain(1, 1, 15, 15, 11)
    c.rect(1, 1, 15, 2, LIGHT)
    c.rect(1, 1, 2, 15, LIGHT)
    c.rect(1, 14, 15, 15, PEARL[1])
    c.rect(14, 1, 15, 15, PEARL[1])
    for x, y in ((1, 1), (14, 1), (1, 14), (14, 14)):  # chamfered corners read as cut metal
        c.pixel(x, y, EDGE if (x, y) != (1, 1) else PEARL[2])
    if kind == "side":
        for y in (5, 8, 11):  # vent slits: dark cut with a bright lower lip
            c.rect(4, y, 12, y + 1, PEARL[1])
            c.rect(4, y + 1, 12, y + 2, LIGHT)
    if kind == "top":
        window(c, 4, 4, 12, 12)
        c.rect(6, 8, 10, 9, PEARL[1])
        c.rect(8, 6, 9, 10, PEARL[1])
    if trim:
        c.rect(3, 12, 13, 13, trim[3])
        if c.hd:
            c.rect(3, 12.75, 13, 13, trim[1])
    return c


def window(c, x0, y0, x1, y1):
    """Recessed glass screen: a bezel that is dark on top and left, a deep fill,
    and a lit lower and right lip (inverse of a raised bevel)."""
    c.rect(x0 - 1, y0 - 1, x1 + 1, y1 + 1, PEARL[1])
    c.rect(x0 - 1, y1, x1 + 1, y1 + 1, BODY)
    c.rect(x1, y0 - 1, x1 + 1, y1 + 1, BODY)
    c.rect(x0, y0, x1, y1, HULL[0])
    if c.hd:
        c.gradient(x0 + 0.5, y0 + 0.5, x1 - 0.5, y1 - 0.5, HULL[1], HULL[0])
    c.rect(x0, y0, x1, y0 + 1, HULL[0])
    c.rect(x0, y0, x0 + 1, y1, HULL[0])
    c.rect(x0, y1 - 1, x1, y1, HULL[3])
    c.rect(x1 - 1, y0, x1, y1, HULL[3])
    if hasattr(c, "screens"):
        c.screens.append((x0, y0, x1, y1))


def status(c, y, colors, n=3):
    for k in range(n):
        c.rect(4 + 2 * k, y, 5 + 2 * k, y + 1, colors[4] if k == 0 else colors[3])
        c.rect(4 + 2 * k, y + 1, 5 + 2 * k, y + 2, colors[1])
