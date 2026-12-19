use mw_world::{
    can_harvest, effective_break_ms, BlockDef, BlockRegistry, HarvestReq, MiningTool, Registry,
    ToolKind, MIN_BREAK_MS, UNBREAKABLE, WRONG_TOOL_PENALTY_PCT,
};

const PICK_T1: HarvestReq = HarvestReq {
    kind: ToolKind::Pickaxe,
    min_tier: 1,
};

const PICK_T2: HarvestReq = HarvestReq {
    kind: ToolKind::Pickaxe,
    min_tier: 2,
};

fn tool(kind: ToolKind, tier: u8, speed_pct: u16) -> MiningTool {
    MiningTool {
        kind,
        tier,
        speed_pct,
    }
}

#[test]
fn unbreakable_and_instant_ignore_tool_and_req() {
    let pick = Some(tool(ToolKind::Pickaxe, 3, 550));
    assert_eq!(effective_break_ms(UNBREAKABLE, None, None), None);
    assert_eq!(effective_break_ms(UNBREAKABLE, Some(PICK_T1), pick), None);
    assert_eq!(effective_break_ms(0, None, None), Some(0));
    assert_eq!(effective_break_ms(0, Some(PICK_T2), None), Some(0));
    assert_eq!(effective_break_ms(0, Some(PICK_T2), pick), Some(0));
}

#[test]
fn no_requirement_keeps_base_time_and_always_harvests() {
    let pick = Some(tool(ToolKind::Pickaxe, 1, 200));
    assert_eq!(effective_break_ms(500, None, None), Some(500));
    assert_eq!(effective_break_ms(500, None, pick), Some(500));
    assert!(can_harvest(None, None));
    assert!(can_harvest(None, pick));
}

#[test]
fn matching_tool_accelerates_with_floor_and_harvests() {
    let wood = tool(ToolKind::Pickaxe, 1, 200);
    let copper = tool(ToolKind::Pickaxe, 2, 350);
    let iron = tool(ToolKind::Pickaxe, 3, 550);
    let slow = tool(ToolKind::Pickaxe, 1, 50);

    assert_eq!(
        effective_break_ms(1500, Some(PICK_T1), Some(wood)),
        Some(750)
    );
    assert_eq!(
        effective_break_ms(1500, Some(PICK_T1), Some(copper)),
        Some(428)
    );
    assert_eq!(
        effective_break_ms(1500, Some(PICK_T1), Some(iron)),
        Some(272)
    );
    assert_eq!(
        effective_break_ms(1500, Some(PICK_T1), Some(slow)),
        Some(1500),
        "speed_pct 低于 100 时按 100 封底"
    );
    assert_eq!(
        effective_break_ms(100, Some(PICK_T1), Some(iron)),
        Some(MIN_BREAK_MS)
    );
    assert!(can_harvest(Some(PICK_T1), Some(wood)));
    assert!(can_harvest(Some(PICK_T2), Some(copper)));
    assert!(can_harvest(Some(PICK_T2), Some(iron)));
}

#[test]
fn wrong_or_weak_tool_penalizes_time_and_blocks_harvest() {
    let wood = Some(tool(ToolKind::Pickaxe, 1, 200));
    let axe = Some(tool(ToolKind::Axe, 3, 550));
    let expected = 1500 * WRONG_TOOL_PENALTY_PCT / 100;

    assert_eq!(
        effective_break_ms(1500, Some(PICK_T1), None),
        Some(expected)
    );
    assert_eq!(effective_break_ms(1500, Some(PICK_T1), axe), Some(expected));
    assert_eq!(
        effective_break_ms(1500, Some(PICK_T2), wood),
        Some(expected)
    );

    assert!(!can_harvest(Some(PICK_T1), None));
    assert!(!can_harvest(Some(PICK_T1), axe));
    assert!(!can_harvest(Some(PICK_T2), wood));

    let max_penalized = (u32::MAX - 1).saturating_mul(WRONG_TOOL_PENALTY_PCT) / 100;
    assert_eq!(
        effective_break_ms(u32::MAX - 1, Some(PICK_T1), None),
        Some(max_penalized)
    );
}

#[test]
fn registry_exposes_harvest_requirement() {
    let mut reg = Registry::new();
    let dirt = reg.register(BlockDef::solid("test:dirt", 1)).unwrap();
    let stone = reg
        .register(BlockDef {
            harvest: Some(PICK_T1),
            ..BlockDef::solid("test:stone", 2)
        })
        .unwrap();
    assert_eq!(reg.harvest(mw_world::AIR), None);
    assert_eq!(reg.harvest(dirt), None);
    assert_eq!(reg.harvest(stone), Some(PICK_T1));
}
