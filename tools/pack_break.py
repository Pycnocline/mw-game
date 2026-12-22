"""Block breaking crack overlay textures for the default resource pack.

Generates 10 cumulative 16x16 RGBA pixel-art fracture stages (`break_stage_0`
through `break_stage_9`) radiating asymmetrically from an off-center impact
point at (6, 8). Each stage strictly builds on the previous one with 8-connected
1px dark charcoal fissures, restrained crevice AO shadows at bends and
junctions, and subtle cool bevel lips along main inner trunks (kept soft so
linear HDR blending stays natural without bright speckles). Larger sizes use
strict nearest-neighbor resampling.
"""
from PIL import Image

from pack_palette import TILE, h

STAGES = 10
ORIGIN = (6, 8)
CORE_RGB = (14, 16, 20)
RIM_RGB = (22, 24, 30)
BEVEL_RGB = (195, 205, 218)

# Cumulative 1px fracture core pixels added at each stage (0..9).
# Every stage stays strictly 8-connected to ORIGIN with jagged stepped trunks,
# delicate hairline forks, zero chunky hub blob, and clear block corners.
_CORE_ADDITIONS = (
    # Stage 0: crisp asymmetric impact notch (~4.7% visible).
    ((6, 8), (7, 7), (5, 8), (6, 9), (8, 6)),
    # Stage 1: crooked initial legs (up-right dominant, short left/down).
    ((9, 6), (4, 7), (5, 10), (7, 9)),
    # Stage 2: primary trunks bend outward; down-right branch sprouts.
    ((10, 5), (3, 6), (4, 11), (8, 9)),
    # Stage 3: first hairline forks branch off primary trunks.
    ((9, 5), (10, 4), (3, 7), (9, 10), (5, 11)),
    # Stage 4: upper/right arms push outward; left fork climbs.
    ((8, 4), (11, 3), (2, 5), (4, 5), (10, 10), (11, 4)),
    # Stage 5: long fracture arms reach mid-tile; lower-left extends.
    ((8, 3), (12, 2), (1, 5), (3, 12), (10, 11), (11, 9)),
    # Stage 6: delicate branching web spans cleanly with open stone between.
    ((7, 2), (12, 5), (3, 4), (11, 12), (12, 9), (2, 8), (13, 2)),
    # Stage 7: hairline tips reach toward edges with subtle secondary forks.
    ((7, 1), (13, 5), (2, 3), (2, 13), (1, 9), (12, 13), (13, 8), (4, 13), (14, 1)),
    # Stage 8: fracture web connects across upper/right/lower plates cleanly.
    ((6, 0), (14, 6), (1, 2), (1, 14), (0, 8), (13, 14), (11, 6), (14, 9), (6, 12), (10, 12), (9, 13)),
    # Stage 9: near-shattered 1px branching web; corners & texture stay clear.
    ((15, 0), (0, 4), (5, 14), (7, 12), (6, 4), (5, 5), (7, 8), (8, 7), (15, 6), (15, 10), (9, 14), (8, 12), (11, 7)),
)

# Inner trunk coordinates eligible for a whisper-soft lower-right bevel lip.
# Restricting bevels to main inner fractures keeps HDR planks/stone clean and
# completely eliminates distracting bright speckles on outer twigs.
_BEVEL_ELIGIBLE = frozenset({
    (6, 8), (7, 7), (5, 8), (6, 9), (8, 6), (9, 6), (4, 7), (5, 10),
    (7, 9), (8, 9), (9, 10), (10, 5), (3, 6), (4, 11),
})


def _in_bounds(x, y):
    return 0 <= x < TILE and 0 <= y < TILE


def _dist_sq(x, y):
    return (x - ORIGIN[0]) ** 2 + (y - ORIGIN[1]) ** 2


def _core_alpha(x, y):
    """Deeper charcoal near the impact pocket, tapering slightly at outer tips."""
    d2 = _dist_sq(x, y)
    base = 242 if d2 <= 4 else (232 if d2 <= 20 else 220)
    return max(215, min(245, int(round(base + (h(x, y, 91) - 0.5) * 12))))


def _rim_alpha(x, y):
    d2 = _dist_sq(x, y)
    base = 138 if d2 <= 6 else (120 if d2 <= 24 else 104)
    return max(100, min(155, int(round(base + (h(x, y, 137) - 0.5) * 16))))


def _bevel_alpha(x, y):
    d2 = _dist_sq(x, y)
    base = 36 if d2 <= 6 else (30 if d2 <= 16 else 24)
    return max(22, min(40, int(round(base + (h(x, y, 211) - 0.5) * 8))))


def _place(state, pixels, x, y, level):
    """Monotonically upgrades pixel state: 0=empty < 1=bevel < 2=rim < 3=core."""
    if not _in_bounds(x, y) or state[y][x] >= level:
        return False
    state[y][x] = level
    if level == 3:
        pixels[y][x] = (*CORE_RGB, _core_alpha(x, y))
    elif level == 2:
        pixels[y][x] = (*RIM_RGB, _rim_alpha(x, y))
    else:
        pixels[y][x] = (*BEVEL_RGB, _bevel_alpha(x, y))
    return True


def _pick_rim(state, x, y, stage_idx):
    """Picks at most one subtle AO shadow pixel tucked along inner bends."""
    d2 = _dist_sq(x, y)
    # Keep outer hairline twigs crisp by thinning AO away from the hub.
    if d2 > 14 and h(x, y, 53) > (0.34 if stage_idx >= 6 else 0.38):
        return ()
    if d2 > 36 and h(x, y, 83) > 0.40:
        return ()
    has_left = _in_bounds(x - 1, y) and state[y][x - 1] == 3
    has_up = _in_bounds(x, y - 1) and state[y - 1][x] == 3
    if has_left and not has_up:
        return ((x, y - 1),)
    if has_up and not has_left:
        return ((x - 1, y),)
    if not has_left and not has_up:
        return ((x - 1, y),) if (x + y) % 2 == 0 else ((x, y - 1),)
    return ()


def _pick_bevel(state, x, y):
    """Picks a single soft lower-right bevel lip on main inner trunks only."""
    if (x, y) not in _BEVEL_ELIGIBLE:
        return ()
    has_right = _in_bounds(x + 1, y) and state[y][x + 1] == 3
    has_down = _in_bounds(x, y + 1) and state[y + 1][x] == 3
    if not has_down and (has_right or (x + y) % 2 == 0):
        return ((x, y + 1),)
    if not has_right:
        return ((x + 1, y),)
    return ()


def _build_stage_images():
    """Builds the 10 cumulative 16x16 crack images with strict monotonic growth."""
    state = [[0] * TILE for _ in range(TILE)]
    pixels = [[(0, 0, 0, 0)] * TILE for _ in range(TILE)]
    images = []

    for stage_idx, additions in enumerate(_CORE_ADDITIONS):
        new_cores = [(x, y) for x, y in additions if _place(state, pixels, x, y, 3)]

        # Subtle crevice AO tucked into shadowed inner bends without bloating twigs.
        for x, y in new_cores:
            for nx, ny in _pick_rim(state, x, y, stage_idx):
                _place(state, pixels, nx, ny, 2)

        # Whisper-soft cool bevel lip on main inner trunks only (HDR-safe).
        for x, y in new_cores:
            for nx, ny in _pick_bevel(state, x, y):
                _place(state, pixels, nx, ny, 1)

        img = Image.new("RGBA", (TILE, TILE))
        img.putdata([px for row in pixels for px in row])
        images.append(img)

    return images


def break_tiles(size=TILE):
    """Returns `{"break_stage_0": img, ..., "break_stage_9": img}` at `size` px square."""
    if size <= 0 or size % TILE:
        raise ValueError("size must be a positive multiple of 16")
    stages = _build_stage_images()
    return {
        f"break_stage_{i}": img if size == TILE else img.resize((size, size), Image.NEAREST)
        for i, img in enumerate(stages)
    }
