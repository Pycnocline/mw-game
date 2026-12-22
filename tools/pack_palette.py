"""Shared palette and deterministic noise for the default resource pack.

Every ramp runs dark to light. Shadows lean cool blue, highlights lean warm
amber: this hue shift is the look of the default pack.
"""
TILE = 16


def rgb(hexstr):
    return tuple(int(hexstr[i:i + 2], 16) for i in (1, 3, 5)) + (255,)


def ramp(*colors):
    return [rgb(c) for c in colors]


RAMPS = {
    "slate": ramp("#38373c", "#4d4c52", "#65656c", "#7f7f86", "#9a9aa0"),
    "basalt": ramp("#252427", "#333236", "#444246", "#57575e", "#6d6d75"),
    "soil": ramp("#35272a", "#4c372f", "#664a39", "#826149", "#9d7b5c"),
    "leaf": ramp("#2a3f36", "#3b5b3c", "#52793f", "#72973f", "#99b552"),
    "herb": ramp("#2f3a26", "#46542f", "#606f36", "#80893f", "#a8a852"),  # wild plants: quieter than "leaf", close to the turf
    "gray_tint": ramp("#6a6a6a", "#8a8a8a", "#a8a8a8", "#c4c4c4", "#e0e0e0"),
    "sand": ramp("#8c7458", "#a98e66", "#c5a974", "#dcc386", "#ecd9a0"),
    "snow": ramp("#9aa7c8", "#b5c2de", "#cfd9ec", "#e6edf8", "#f8fbff"),
    "water": ramp("#1c3f70", "#25568c", "#3070a6", "#4a8fbd", "#74b4d6"),
    "bark": ramp("#2c2224", "#3f2e2c", "#563c33", "#6e4e3d", "#88664d"),
    "wood": ramp("#5a3a2e", "#7a5239", "#9a6d45", "#b98a56", "#d3a76d"),
    "coral": ramp("#8a2a30", "#c0403e", "#e65c50", "#f27c6a", "#ffa892"),
    "steel": ramp("#2d3345", "#434b60", "#5d667e", "#7d879f", "#a2abc0"),
    "amber": ramp("#7a3a12", "#b5601a", "#e08a22", "#f5b53c", "#ffe08a"),
    "teal": ramp("#12474f", "#1b6a70", "#25908f", "#3fb5ab", "#7ddcc8"),
    "bronze": ramp("#4a3018", "#7a5228", "#a87a3a", "#d0a052", "#f0d08a"),
    "copper": ramp("#5a2f26", "#8a4a32", "#b8683c", "#dc8d4e", "#f2b878"),
    "tin": ramp("#4a5662", "#6b7886", "#8e9aa8", "#b1bcc8", "#d6dee6"),
    "iron": ramp("#4a3a3a", "#6b5650", "#8c7468", "#ad9684", "#cdb9a2"),
    "lead": ramp("#2d2f45", "#3f4263", "#555a82", "#7077a0", "#929ac0"),
    "gold": ramp("#80561a", "#b88426", "#e0ae34", "#f7d251", "#fff0a0"),
    "zinc": ramp("#3b4a63", "#58708f", "#7b97b5", "#a2bdd4", "#cfe3ee"),
    "nickel": ramp("#3a4a40", "#556b5b", "#74917a", "#98b8a0", "#c4dcc8"),
    "sulfur": ramp("#6e5a14", "#a68a1c", "#d4b82c", "#efdc4c", "#fff6a0"),
    "quartz": ramp("#7a6678", "#a58fa0", "#cdb8c4", "#e8d9e0", "#fff6fa"),
    "crystal": ramp("#5a1228", "#8c1f3c", "#c2304c", "#ec5a68", "#ffa0a8"),
    "vine": ramp("#1f3a2a", "#2f5a38", "#44803f", "#6aa84c", "#a2d06a"),
    "frost": ramp("#1c4a66", "#2c7690", "#46a6b4", "#82d2d4", "#d2f4f0"),
    "glass": ramp("#5a7a90", "#86aabf", "#b4d4e0", "#dcf0f6", "#ffffff"),
    "pearl": ramp("#4a5568", "#7a889c", "#a6b3c6", "#cdd6e3", "#f1f5fa"),
    "tubegreen": ramp("#0f4a2a", "#1c8a48", "#34c264", "#7ae89a", "#d2ffe0"),
    "hull": ramp("#10151d", "#1a212c", "#262f3d", "#364354", "#506278"),
    "glow": ramp("#0e4a5c", "#168aa0", "#28c4d4", "#7eeaf0", "#dffcff"),
    "violet": ramp("#2c1f5a", "#4a34a0", "#7458d8", "#a68cf4", "#e0d4ff"),
    "coal": ramp("#101018", "#1b1b26", "#2a2a38", "#3d3d4f", "#555569"),
}


def h(x, y, seed):
    n = (x * 374761393 + y * 668265263 + seed * 1442695041) & 0xFFFFFFFF
    n = ((n ^ (n >> 13)) * 1274126177) & 0xFFFFFFFF
    return ((n ^ (n >> 16)) & 0xFFFF) / 65535.0


def _smooth(t):
    return t * t * (3 - 2 * t)


def vnoise(x, y, seed, cell):
    """Value noise that tiles seamlessly across a 16 px tile."""
    n = TILE // cell
    gx, gy = x // cell, y // cell
    fx, fy = _smooth((x % cell) / cell), _smooth((y % cell) / cell)
    a = h(gx % n, gy % n, seed)
    b = h((gx + 1) % n, gy % n, seed)
    c = h(gx % n, (gy + 1) % n, seed)
    d = h((gx + 1) % n, (gy + 1) % n, seed)
    return (a + (b - a) * fx) * (1 - fy) + (c + (d - c) * fx) * fy


def vnoise_f(x, y, seed, cell):
    """`vnoise` at fractional coordinates, so a tile can be sampled finer than 16
    pixels. At whole numbers it returns exactly what `vnoise` returns."""
    n = TILE // cell
    gx, gy = int(x // cell), int(y // cell)
    fx, fy = _smooth((x % cell) / cell), _smooth((y % cell) / cell)
    a = h(gx % n, gy % n, seed)
    b = h((gx + 1) % n, gy % n, seed)
    c = h(gx % n, (gy + 1) % n, seed)
    d = h((gx + 1) % n, (gy + 1) % n, seed)
    return (a + (b - a) * fx) * (1 - fy) + (c + (d - c) * fx) * fy


def fbm(x, y, seed):
    """Two noise octaves plus grain. No octave is wider than a quarter tile: a wider one
    leaves one light and one dark half per tile, which shows as stripes across a field."""
    return 0.32 * vnoise(x, y, seed, 4) + 0.38 * vnoise(x, y, seed + 1, 2) + 0.3 * h(x, y, seed + 2)


def centered(v, weight):
    """A noise value in 0..1 as an offset around zero, `weight` wide."""
    return (v - 0.5) * weight


def muted(colors, keep=0.62):
    """The same greens with less color and a touch of straw, so warm light does not turn them garish."""
    out = []
    for r, g, b, a in colors:
        gray = 0.35 * r + 0.55 * g + 0.1 * b
        out.append(tuple(int(max(0, min(255, gray + (c - gray) * keep + lift))) for c, lift in ((r, 9), (g, 1), (b, -12))) + (a,))
    return out


def leaning(color, v, reach=0.09):
    """Shifts a color toward straw (`v` near 1) or toward cool green (near 0); gray tiles keep it after tinting."""
    lean = (v - 0.5) * 2 * reach
    return tuple(int(max(0, min(255, c * k))) for c, k in zip(color, (1 + lean, 1, 1 - 1.6 * lean))) + (color[3],)


def pick(colors, v, shift=0):
    i = int(max(0.0, min(0.9999, v)) * len(colors)) + shift
    return colors[max(0, min(len(colors) - 1, i))]


def blend(colors, v):
    """Like `pick`, but between two tones: soft materials without hard steps from pixel to pixel."""
    at = max(0.0, min(1.0, v)) * (len(colors) - 1)
    i = min(int(at), len(colors) - 2)
    return tuple(round(a + (b - a) * (at - i)) for a, b in zip(colors[i], colors[i + 1]))


def even_wood(colors):
    """Wood with its darks pulled toward the middle tone. Lighting already darkens grooves and seams;
    painting them in the darkest tone as well turned them black indoors."""
    middle = len(colors) // 2

    def raised(color):
        return tuple(round(a * 0.55 + b * 0.45) for a, b in zip(color, colors[middle]))
    return [raised(color) for color in colors[:middle]] + list(colors[middle:])


def new_tile(height=TILE):
    from PIL import Image
    return Image.new("RGBA", (TILE, height), (0, 0, 0, 0))


def noise_tile(colors, seed, bias=0.0, contrast=1.0):
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            v = (fbm(x, y, seed) - 0.5) * contrast + 0.5 + bias
            img.putpixel((x, y), pick(colors, v))
    return img


def filled(img):
    """Gives each clear pixel the mean blade color of its row, or of the nearest row below that has one.

    Mip levels average clear pixels in; black there would darken the ends of leaves and blades."""
    out = img.convert("RGBA")
    px, near = out.load(), None
    for y in reversed(range(out.height)):
        row = [px[x, y][:3] for x in range(out.width) if px[x, y][3]]
        if row:
            near = tuple(round(sum(c[k] for c in row) / len(row)) for k in range(3))
        for x in range(out.width):
            if near and not px[x, y][3]:
                px[x, y] = (*near, 0)
    return out


def save(img, path):
    path.parent.mkdir(parents=True, exist_ok=True)
    img.save(path, format="PNG")


# UI ramps follow the colors chosen in mw-ui's theme: deep teal-gray panels
# with a warm copper accent.
RAMPS["ui"] = ramp("#0e1418", "#121b21", "#1d2830", "#2a3b46", "#34454f", "#4a6070")
RAMPS["accent"] = ramp("#5a3418", "#8f5524", "#c26f2c", "#e0883a", "#f4b878")


def _scale2x(img):
    """EPX pixel-art enlargement: each pixel becomes four, a corner takes a neighbor's
    color only where two neighbors agree and form a diagonal edge. No new colors."""
    from PIL import Image
    w, hh = img.size
    src = list(img.getdata())
    out = Image.new("RGBA", (w * 2, hh * 2))
    px = out.load()
    for y in range(hh):
        for x in range(w):
            p = src[y * w + x]
            a = src[(y - 1) * w + x] if y else p
            d = src[(y + 1) * w + x] if y < hh - 1 else p
            c = src[y * w + x - 1] if x else p
            b = src[y * w + x + 1] if x < w - 1 else p
            px[2 * x, 2 * y] = a if c == a and c != d and a != b else p
            px[2 * x + 1, 2 * y] = b if a == b and a != c and b != d else p
            px[2 * x, 2 * y + 1] = c if d == c and d != b and c != a else p
            px[2 * x + 1, 2 * y + 1] = d if b == d and b != a and d != c else p
    return out


def upscale(img, k):
    """Enlarge 16-native art by a whole factor. Powers of two use EPX smoothing, so
    stair-steps on diagonals soften without adding colors; other factors repeat pixels."""
    from PIL import Image
    if k == 1:
        return img
    if k & (k - 1) == 0:
        while k > 1:
            img, k = _scale2x(img), k // 2
        return img
    return img.resize((img.width * k, img.height * k), Image.NEAREST)
