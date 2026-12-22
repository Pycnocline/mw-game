"""Recipes for the placeable blocks of the vault network."""
from vault_recipes_data import OUT, free, shaped


def devices():
    shaped("hub_core", ["IRI", "RPR", "IRI"], {"I": "iron_ingot", "R": "@resonite_charged", "P": "@proc_orch"})
    free("line_light", ["wire", "wire", "fiber"], 2)
    free("line_trunk", ["@line_light"] * 4 + ["plate"])
    shaped("rack", ["IGI", "GCG", "IWI"], {"I": "iron_ingot", "G": "glass", "C": "chest", "W": "@proc_path"})
    # Every other device: a casing, a function core and one or two key parts.
    table = {
        "port_in": ["@core_form", "@line_light"], "port_out": ["@core_break", "@line_light"],
        "port_in_fluid": ["@port_in", "pipe"], "port_out_fluid": ["@port_out", "pipe"],
        "port_ext": ["@core_form", "@core_break", "chest"], "port_ext_fluid": ["@port_ext", "pipe"],
        "port_feed": ["@core_form", "@proc_count", "@line_light"], "port_gate": ["@core_form", "@proc_orch", "@line_trunk"],
        "port_restock": ["@core_form", "@proc_count", "@cell_screen"], "port_signal": ["@core_form", "wire", "@cell_screen"],
        "port_toggle": ["@core_form", "wire", "@resonite"], "port_toggle_inv": ["@port_toggle", "coal"],
        "sensor_lux": ["@resonite_charged", "@proc_path", "glass"],
        "term": ["@cell_screen", "@proc_path", "@line_light", "iron_ingot"],
        "term_craft": ["@term", "workbench", "@proc_count"], "term_card": ["@term", "@rcard_blank", "@proc_orch"],
        "term_fluid": ["@term", "pipe", "glass"], "term_feed": ["@term", "@port_feed"],
        "term_roster": ["@term", "@twin_core"], "term_secure": ["@term", "@pass_card", "@proc_count"],
        "screen_stock": ["@cell_screen", "@proc_count", "@line_light"], "screen_swap": ["@screen_stock", "@proc_orch"],
        "assembler": ["assembler", "@proc_count", "@core_form", "@silicon"],
        "proc_monitor": ["@cell_screen", "@proc_shell", "@proc_orch"],
        "wireless_point": ["@wireless_rx", "@core_form", "@line_light"],
        "tunnel_channel": ["@twin_core", "@line_trunk", "@line_trunk"], "tunnel_item": ["@twin_core", "pipe", "@line_trunk"],
        "tunnel_fluid": ["@twin_core", "pipe", "glass", "@line_trunk"], "tunnel_power": ["@twin_core", "cable", "@line_trunk"],
        "tunnel_signal": ["@twin_core", "wire", "@line_trunk"], "tunnel_light": ["@twin_core", "glass", "@line_trunk"],
        "spatial_io": ["@core_form", "@core_break", "@part_region_1", "@proc_orch"],
        "stamper": ["press", "@proc_path", "@resonite", "iron_ingot"], "grinder": ["gear", "gear", "iron_ingot", "@resonite"],
        "charger": ["generator", "@resonite_charged", "@line_light"], "growth_booster": ["glass", "@resonite_charged", "@proc_path", "iron_ingot"],
        "condenser": ["@cell_screen", "pipe", "@proc_count", "iron_ingot"], "cell_bench": ["workbench", "@proc_path", "@cell_shell"],
    }
    for key, ing in table.items():
        free(key, ing)
    shaped("crank", ["S  ", "SII", "  I"], {"S": "stick", "I": "iron_ingot"})
    shaped("spatial_pylon", ["GRG", "RPR", "GRG"], {"G": "glass", "R": "@prism_crystal", "P": "@proc_count"}, 2)
    shaped("proc_shell", ["IPI", "PGP", "IPI"], {"I": "iron_ingot", "P": "plate", "G": "glass"}, 2)
    for n, (part, chip) in enumerate([("part_cell_1", "proc_path"), ("part_cell_2", "proc_path"),
                                      ("part_cell_3", "proc_count"), ("part_cell_4", "proc_orch")], 1):
        free(f"proc_buffer_t{n}", ["@proc_shell", "@" + part])
        free(f"proc_core_t{n}", ["@proc_shell", "@" + chip] + (["@proc_core_t%d" % (n - 1)] if n > 1 else []))

    # Bulk storage: one controller and up to 500 storage blocks on top of it.
    shaped("bulk_cell", ["IGI", "GPG", "IGI"], {"I": "iron_ingot", "G": "@glass", "P": "@part_cell_5"})
    free("bulk_core", ["@rack", "@part_cell_6", "@twin_core", "@proc_orch"])
    free("bulk_core_fluid", ["@rack", "@part_tank_6", "@twin_core", "@proc_orch"])
