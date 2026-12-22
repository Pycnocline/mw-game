"""Item icons of the vault network: one silhouette per shape (see `pack_vault_shapes`,
drawn natively at any size) tinted by the accent ramp. Block items are small
isometric cubes of the block's own tiles."""
from pack_iso import iso_cube
from pack_palette import RAMPS
from pack_vault import seed_of
from pack_vault_shapes import SHAPES
from vault_blocks_data import HIGH_DEVICES, DEVICES, FAMILIES, GLASS, LINES, ORES, PLAIN, SHAPED, TIERS
from vault_items_data import HIGH_ITEMS, ITEMS


def vault_icons(tiles, size=16):
    icons = {}
    for key, _, _, shape, accent, _ in ITEMS + HIGH_ITEMS:
        icons["vault_" + key] = SHAPES[shape](size, RAMPS[accent], seed_of(key))
    t = tiles

    def cube(top, left, right=None):
        return iso_cube(t[top], t[left], t[right or left])

    for key, _, look, accent, _ in DEVICES + HIGH_DEVICES:
        icons["vault_" + key] = cube(f"vault_top_{accent}", f"vault_{key}_front", f"vault_side_{accent}")
    for key, _, _, accent, _ in TIERS:
        icons["vault_" + key] = cube(f"vault_top_{accent}", f"vault_{key}_side")
    for key, _, accent in LINES:
        icons["vault_" + key] = t[f"vault_{key}_arm"]
    for key, _, _ in ORES + GLASS + [(p[0], 0, 0) for p in PLAIN]:
        icons["vault_" + key] = cube("vault_" + key, "vault_" + key)
    for stem, _, _ in FAMILIES:
        for name in [stem] + [f"{stem}_{s}" for s, _ in SHAPED]:
            icons["vault_" + name] = cube("vault_" + stem, "vault_" + stem)
    return icons
