"""Looks of the factory-hall blocks, one group per factory; same row format as `pack_tech_rules`.

Rows reuse faces that other machines already have: every new face takes a layer of the texture array."""

PLANT_RULES = """
plant_exhaust | hull port wind steel
plant_filter | hull port filter violet
plant_control | hull control chip teal
plant_power | hull machine chip amber
plant_loader | hull control crane amber
plant_terminal_wafer|wafer_stepper | hull machine wafer glow
wafer_saw | pearl machine saw steel
plant_terminal_steel | hull machine heat copper
plant_terminal_battery | hull machine chip teal
battery_mixer | hull port drop violet
battery_coater | hull control press amber
battery_calender | hull control press teal
battery_slitter | hull machine saw teal
battery_winder | hull control orbit copper
battery_filler | hull port drop amber
battery_formation | hull control chip amber
battery_packer | hull control crane amber
plant_terminal_car | hull machine chip amber
car_press | hull control press teal
car_welder | hull control crane violet
car_sprayer | hull port drop teal
car_oven | hull control orbit amber
car_engine_line | hull machine saw amber
car_tyre_press | hull control press copper
car_dash_line | hull control chip teal
car_final | hull machine crane teal
truck_final | hull machine crane amber
digger_final | hull machine crane copper
plant_terminal_reactor | hull machine atom glow
steel_coke_oven | hull control flame amber
steel_blast_furnace | hull control ore amber
steel_converter | hull control ore copper
steel_strand_caster | hull control caster amber
steel_rolling_mill | hull control press glow
plant_terminal_refinery | hull machine heat copper
refinery_atmos_tower | hull control flame amber
refinery_vacuum_tower | hull control ore violet
refinery_cracker | hull control flame copper
refinery_reformer | hull control press violet
refinery_polymerizer | hull control caster steel
refinery_flare | hull control flame glow
refinery_rubber_reactor | hull control press copper
refinery_extractor | hull control ore violet
refinery_paint_mixer | hull control flame amber
crystal_puller | hull machine crystal teal
wafer_cleaner | hull port drop water
wafer_implanter | hull control beam crystal
film_coater | hull port filter violet
wafer_etcher | hull control orbit glow
plant_terminal_pack | hull machine chip violet
frame_stamper | hull control press glow
die_bonder | hull control crane glow
wire_bonder | hull port link amber
mold_press | hull port press teal
trim_tester | hull machine target crystal
flip_bonder | hull control crane glow
stack_bonder | hull control chip glow
"""
