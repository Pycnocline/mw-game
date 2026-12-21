"""Lava and the rocks that water turns it into. Lava is an opaque four-frame strip
(dark crust drifting over bright melt); volcanic glass is the hard rock made when water
meets a lava source; cooled basalt is the cobble-like rock made by flowing lava."""
from PIL import Image

from pack_palette import TILE, fbm, h, new_tile, noise_tile, pick, ramp, vnoise_f

MELT = ramp("#7a1208", "#b02a0c", "#e0501a", "#ff8a2c", "#ffd05a")
CRUST = ramp("#1a1012", "#2c1a18", "#44261e", "#603428", "#82482e")
GLASS = ramp("#0e0a1a", "#1a1230", "#2a1e4a", "#3e2e6a", "#5e4a92")
BASALT = ramp("#1c1c24", "#2a2a34", "#3a3a46", "#4e4e5c", "#66667a")


def lava_frames(frames=4, size=TILE):
    """Lava strip; sampled finer above 16 px, so crust islands keep their shape."""
    img = new_tile(size * frames) if size == TILE else Image.new("RGBA", (size, size * frames), (0, 0, 0, 0))
    k = TILE / size
    for f in range(frames):
        for y in range(size):
            for x in range(size):
                xd, yd = (x + 0.5) * k - 0.5, (y + 0.5) * k - 0.5
                flow = vnoise_f((xd + 4 * f) % TILE, yd, 861, 8)
                eddy = vnoise_f(xd, (yd + 4 * f) % TILE, 862, 4)
                v = 0.6 * flow + 0.4 * eddy
                if v < 0.27:
                    px = pick(CRUST, v * 3)  # dark crust islands
                else:
                    px = pick(MELT, 0.3 + (v - 0.27) * 1.4)
                img.putpixel((x, f * size + y), px[:3] + (255,))
    return img


def volcanic_glass():
    img = noise_tile(GLASS, 871, contrast=1.1)
    for i in range(-TILE, TILE, 6):  # glassy sheen streaks
        for k in range(TILE):
            x = i + k
            if 0 <= x < TILE and k % 5:
                img.putpixel((x, k), GLASS[4])
    for y in range(TILE):
        for x in range(TILE):
            if h(x, y, 872) > 0.97:
                img.putpixel((x, y), (200, 150, 255, 255))  # embedded sparkle
    return img


def cooled_basalt():
    img = noise_tile(BASALT, 873, contrast=1.2)
    for y in range(TILE):
        for x in range(TILE):
            if x % 4 == 3 or y % 4 == 3 or fbm(x, y, 874) < 0.12:
                img.putpixel((x, y), BASALT[0])  # cracked, rubble-like blocks
    return img


def fluid_tiles():
    return {"volcanic_glass": volcanic_glass(), "cooled_basalt": cooled_basalt()}


def fluid_blocks():
    return {
        "lava": {"model": "faces", "render": "opaque", "animation": "lava", "faces": {"all": "lava"},
                 "light": {"level": 15, "color": "#ff8a3a"}},
        "volcanic_glass": {"model": "faces", "faces": {"all": "volcanic_glass"}},
        "cooled_basalt": {"model": "faces", "faces": {"all": "cooled_basalt"}},
    }
