"""Looks of the factory-hall blocks, one group per factory; same row format as `pack_tech_rules`.

Rows reuse faces that other machines already have: every new face takes a layer of the texture array."""

PLANT_RULES = """
plant_exhaust | hull port wind steel
plant_filter | hull port filter violet
plant_terminal_wafer|wafer_stepper | hull machine wafer glow
wafer_saw | pearl machine saw steel
plant_terminal_steel | hull machine heat copper
plant_terminal_reactor | hull machine atom glow
steel_coke_oven | hull control flame amber
steel_blast_furnace | hull control ore amber
steel_converter | hull control ore copper
steel_strand_caster | hull control caster amber
steel_rolling_mill | hull control press glow
"""
