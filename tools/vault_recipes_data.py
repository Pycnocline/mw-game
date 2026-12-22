"""Recipes of the vault network. A leading @ names a vault item: @resonite is
vault_resonite. Dies (stamp items) sit in a machine's die slot and are not
listed as inputs; the machine behaviour arrives with the processing layer."""
from vault_blocks_data import FAMILIES, SHAPED

OUT = []


def v(name):
    return "vault_" + name[1:] if name.startswith("@") else name


def amt(a):
    k, n = (a if isinstance(a, tuple) else (a, 1))
    return {"item": v(k), "count": n}


def shaped(out, shape, key, n=1, station="workbench", rid=None):
    OUT.append({"id": "vault_" + (rid or out), "station": station, "shape": shape,
                "key": {c: v(i) for c, i in key.items()},
                "output": {"item": "vault_" + out, "count": n}})


def free(out, items, n=1, station="workbench", rid=None):
    OUT.append({"id": "vault_" + (rid or out), "station": station,
                "shapeless": [v(i) for i in items], "output": {"item": "vault_" + out, "count": n}})


def proc(rid, station, inputs, out, n=1, ms=3000, energy=0, ext=False):
    OUT.append({"id": "vault_" + rid, "station": station, "inputs": [amt(a) for a in inputs],
                "time_ms": ms, "energy": energy,
                "output": {"item": out if ext else "vault_" + out, "count": n}})


def materials():
    proc("smelt_resonite", "furnace", ["@ore_resonite"], "resonite", ms=3200)
    proc("smelt_resonite_charged", "furnace", ["@ore_resonite_charged"], "resonite_charged", ms=4000)
    proc("smelt_silicon", "furnace", [("sand", 2)], "silicon", ms=3000)
    proc("grind_ore", "vault_grinder", ["@ore_resonite"], "resonite_dust", 2, 2500, 30)
    proc("grind_resonite", "vault_grinder", ["@resonite"], "resonite_dust", 1, 1500, 20)
    proc("charge_resonite", "vault_charger", ["@resonite"], "resonite_charged", 1, 4000, 400)
    free("prism_dust", ["@resonite_charged", "wire", "sand"], 2)
    free("resonite_seed", ["@resonite_dust", "sand"])
    free("resonite_charged_seed", ["@resonite_dust", "@resonite_charged"])
    free("prism_seed", ["@prism_dust", "sand"])
    for seed, crystal in (("resonite_seed", "resonite"), ("resonite_charged_seed", "resonite_charged"),
                          ("prism_seed", "prism_crystal")):
        proc("grow_" + crystal, "vault_growth_booster", ["@" + seed], crystal, 1, 15000, 60)
    for stem, centre in (("silicon", "@silicon"), ("path", "circuit"), ("count", "gear"),
                         ("orch", "@resonite_charged"), ("label", "stick")):
        shaped("stamp_" + stem, ["PPP", "PXP", "PPP"], {"P": "plate", "X": centre})
    for kind, base in (("path", "copper_ingot"), ("count", "@resonite"), ("orch", "@resonite_charged")):
        proc("print_" + kind, "vault_stamper", [base], "circuit_" + kind, 1, 1800, 50)
        proc("make_proc_" + kind, "vault_stamper", ["@circuit_" + kind, "@silicon", ("wire", 2)],
             "proc_" + kind, 1, 2400, 80)
    free("core_form", ["@resonite_charged", "@proc_path", "@silicon"])
    free("core_break", ["@resonite_charged", "@proc_orch", "@silicon"])
    shaped("cell_shell", ["GWG", "W W", "III"], {"G": "glass", "W": "wire", "I": "iron_ingot"})
    free("cell_screen", ["glass", "@resonite_charged", "wire"])
    shaped("wireless_rx", ["  R", "ICI", " I "], {"R": "@resonite_charged", "I": "iron_ingot", "C": "circuit"})
    free("twin_core", ["@prism_crystal", "@resonite_charged", "@proc_orch"], 2)
    free("rcard_blank", ["plate", "@resonite_dust"], 2)
    free("rcard_asm", ["@rcard_blank"], station="vault_term_card")
    free("rcard_proc", ["@rcard_blank", "@resonite_dust"], station="vault_term_card")
    free("pass_card", ["plate", "@silicon"])
    free("paint_ball", ["@resonite_dust", "sand", "@silicon"], 4)
    free("paint_ball_lit", ["@paint_ball", "@resonite_charged"], 2)
    free("matter_ball", ["iron_ingot", "@resonite_dust"], 8)
    free("breach_charge", ["coal", "@resonite_dust", "wire", "sand"])


def cells():
    procs = ("@proc_path", "@proc_count", "@proc_orch", "@twin_core", "@twin_core", "@twin_core")
    shaped("part_cell_1", ["RSR", "SPS", "RSR"], {"R": "@resonite_dust", "S": "@silicon", "P": "@proc_path"})
    shaped("part_tank_1", ["RGR", "GPG", "RGR"], {"R": "@resonite_dust", "G": "glass", "P": "@proc_path"})
    for kind, extra in (("cell", "@silicon"), ("tank", "glass")):
        for n in range(2, 8):
            # 六、七级另需棱晶和编排处理器，不只是把前一级堆上去。
            more = {6: ["@prism_crystal"], 7: ["@prism_crystal", "@proc_orch"]}.get(n, [])
            free(f"part_{kind}_{n}", [f"@part_{kind}_{n - 1}"] * 3 + [procs[n - 2], extra] + more)
    free("part_region_1", ["@part_cell_2", "@prism_crystal", "@proc_count"])
    free("part_region_2", ["@part_region_1"] * 3 + ["@proc_orch", "@silicon"])
    free("part_region_3", ["@part_region_2"] * 3 + ["@proc_orch", "@twin_core"])
    for kind, count in (("", 7), ("_fluid", 7), ("_region", 3)):
        stem = {"": "cell", "_fluid": "tank", "_region": "region"}[kind]
        for n in range(1, count + 1):
            free(f"disk{kind}_{n}", ["@cell_shell", f"@part_{stem}_{n}"])
    free("pocket_disk", ["@cell_shell", "@part_cell_1", "@cell_screen", "@proc_path"])
    free("pocket_disk_fluid", ["@cell_shell", "@part_tank_1", "@cell_screen", "@proc_path"])
    cards = {"basic": (["plate", "@silicon", "@resonite_dust", "wire"], 2),
             "adv": (["@card_basic", "@resonite_charged", "@proc_count"], 1),
             "speed": (["@card_adv", "@prism_dust", "gear"], 1), "cap": (["@card_basic", "@silicon", "@resonite_dust"], 1),
             "signal": (["@card_basic", "wire", "wire"], 1), "invert": (["@card_basic", "coal"], 1),
             "fuzzy": (["@card_basic", "glass", "@prism_dust"], 1), "craft": (["@card_adv", "workbench"], 1),
             "range": (["@card_adv", "@twin_core"], 1)}
    for k, (ing, n) in cards.items():
        free("card_" + k, ing, n)


def tools():
    shaped("tool_wrench", ["I I", "IRI", " I "], {"I": "iron_ingot", "R": "@resonite"})
    free("tool_probe", ["circuit", "@resonite_charged", "@cell_screen"])
    free("tool_memory", ["@card_basic", "@proc_path", "@cell_screen"])
    free("tool_painter", ["@paint_ball", "iron_ingot", "@proc_path"])
    shaped("tool_cutter", ["R", "S"], {"R": "@resonite", "S": "stick"})
    free("tool_compass", ["iron_ingot", "@resonite_charged", "@proc_path", "@silicon"])
    free("tool_pocket", ["@wireless_rx", "@term", "@cell_screen", "@proc_count"])
    free("tool_entropy", ["@tool_wrench", "@proc_orch", "@resonite_charged"])
    free("tool_cannon", ["@matter_ball", "iron_ingot", "@proc_count", "pipe"])
    free("tool_staff", ["@resonite_charged", "@proc_orch", "stick", "@twin_core"])


def decor():
    for stem, base in (("crystal_block", "@resonite"), ("prism_block", "@prism_crystal")):
        shaped(stem, ["BB", "BB"], {"B": base})
    shaped("crystal_ribbed", ["B", "B"], {"B": "@crystal_block"}, 2)
    free("crystal_chiseled", ["@crystal_block_slab", "@crystal_block_slab"], rid="crystal_chiseled")
    free("slate", ["stone", "@resonite_dust"], 2)
    shaped("slate_brick", ["SS", "SS"], {"S": "@slate"}, 4)
    shaped("slate_tile", ["SS", "SS"], {"S": "@slate_brick"}, 4)
    for stem, _, _ in FAMILIES:
        shaped(f"{stem}_stairs", ["B  ", "BB ", "BBB"], {"B": "@" + stem}, 4)
        shaped(f"{stem}_slab", ["BBB"], {"B": "@" + stem}, 6)
    shaped("crystal_lamp", ["R", "S"], {"R": "@resonite_charged", "S": "stick"}, 2)
    free("glass_lit", ["glass", "@resonite_charged"])
    free("glass", ["glass", "@resonite_dust"], 2)
    shaped("panel_lit_dark", ["GG"], {"G": "@glass"}, 2)
    free("panel_lit_bright", ["@panel_lit_dark", "@resonite_charged"])
    shaped("frame", ["PIP", "I I", "PIP"], {"P": "plate", "I": "iron_ingot"}, 2)
