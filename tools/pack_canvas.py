"""A small drawing canvas in design coordinates.

Art is authored on a 16 x 16 design grid and rasterized at any tile size. At 16
pixels every shape snaps to hard pixels; at 32 and above shapes are drawn 4x
oversampled and averaged down, so diagonals and curves come out smooth. Callers
never see pixel sizes, only design units, so one drawing serves every size.
"""
from PIL import Image, ImageChops, ImageDraw, ImageFilter

GRID = 16


class Canvas:
    def __init__(self, size=16, base=None, rows=GRID):
        self.size = size
        self.rows = rows  # design rows; 16 is square, 8 is a half-height strip
        self.hd = size > GRID
        self.ss = 4 if self.hd else 1
        self.k = size * self.ss / GRID  # device pixels per design unit
        mode_base = base if base else (0, 0, 0, 0)
        self.img = Image.new("RGBA", (size * self.ss, size * self.ss * rows // GRID), mode_base)
        self.draw = ImageDraw.Draw(self.img)

    def _px(self, v):
        return v * self.k

    def rect(self, x0, y0, x1, y1, color):
        a, b, c, d = (round(self._px(v)) for v in (x0, y0, x1, y1))
        if c > a and d > b:
            self.draw.rectangle([a, b, c - 1, d - 1], fill=color)

    def pixel(self, x, y, color):
        self.rect(x, y, x + 1, y + 1, color)

    def poly(self, points, color):
        self.draw.polygon([(self._px(x), self._px(y)) for x, y in points], fill=color)

    def line(self, p0, p1, width, color):
        self.draw.line([(self._px(p0[0]), self._px(p0[1])), (self._px(p1[0]), self._px(p1[1]))],
                       fill=color, width=max(1, round(self._px(width))))

    def gradient(self, x0, y0, x1, y1, top, bottom):
        """Vertical gradient; at 16 it steps in whole pixels, above it is smooth."""
        rows = max(1, round(self._px(y1) - self._px(y0)))
        for r in range(rows):
            t = r / max(1, rows - 1)
            c = tuple(round(top[i] + (bottom[i] - top[i]) * t) for i in range(4))
            self.draw.rectangle([round(self._px(x0)), round(self._px(y0)) + r,
                                 round(self._px(x1)) - 1, round(self._px(y0)) + r], fill=c)

    def bloom(self, strength=0.6, threshold=200):
        """Soft glow around bright pixels. Only in high-detail sizes."""
        if not self.hd:
            return
        gray = self.img.convert("L").point(lambda v: 255 if v >= threshold else 0)
        glow = self.img.copy()
        glow.putalpha(ImageChops.multiply(gray, self.img.getchannel("A")))
        glow = glow.filter(ImageFilter.GaussianBlur(self.k * 0.9))
        glow.putalpha(glow.getchannel("A").point(lambda v: int(v * strength)))
        self.img = Image.alpha_composite(self.img, glow)
        self.draw = ImageDraw.Draw(self.img)

    def image(self):
        if self.ss == 1:
            return self.img
        return self.img.resize((self.size, self.size * self.rows // GRID), Image.BOX)
