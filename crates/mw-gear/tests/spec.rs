use mw_gear::*;

fn parts(blade: &str, handle: &str, binding: &str) -> ToolParts {
    ToolParts {
        shape: Shape::Pickaxe,
        blade: blade.into(),
        handle: handle.into(),
        binding: binding.into(),
    }
}

#[test]
fn builtin_table_loads_nine_materials() {
    assert_eq!(builtin().unwrap().len(), 9);
}

#[test]
fn spec_durability_examples() {
    let t = builtin().unwrap();
    let a = parts("steel", "wood", "bronze").stats(&t).unwrap();
    assert_eq!((a.durability, a.efficiency, a.hardness), (850, 7, 3));
    let b = parts("steel", "steel", "steel").stats(&t).unwrap();
    assert_eq!(b.durability, 1300);
}

#[test]
fn flint_cannot_be_handle() {
    let t = builtin().unwrap();
    assert!(parts("steel", "flint", "wood").stats(&t).is_none());
}

#[test]
fn spec_break_time() {
    assert_eq!(break_time_ms(21, 7), 3000);
    assert_eq!(break_time_ms(21, 4), 5250);
}

#[test]
fn spec_repair_examples() {
    let mut tool = ToolState::new(parts("steel", "wood", "bronze"));
    assert!(tool.use_once(850, 900));
    assert!(!tool.can_mine(
        &parts("steel", "wood", "bronze")
            .stats(&builtin().unwrap())
            .unwrap(),
        1
    ));
    let one = tool.preview_repair(850, 1);
    assert_eq!((one.restored, one.used), (212, 1));
    let five = tool.preview_repair(850, 5);
    assert_eq!((five.restored, five.used, five.overflow), (850, 5, 210));
    let r = tool.repair(850, 9);
    assert_eq!((r.used, tool.wear), (5, 0));
}

#[test]
fn spec_pool_examples() {
    let mut pool = Pool::new();
    pool.add_micro("bronze", 230);
    assert!(pool.cast("bronze", Part::Handle));
    assert_eq!(pool.micro("bronze"), 110);
    assert!(!pool.cast("bronze", Part::Handle));
    assert!(!pool.can_cast("bronze", Part::Blade));
    assert_eq!(pool.micro("bronze"), 110);
}

#[test]
fn bytes_round_trip() {
    let mut s = ToolState::new(parts("bronze", "wood", "iron"));
    s.wear = 17;
    assert_eq!(ToolState::from_bytes(&s.to_bytes()), Some(s));
    assert_eq!(ToolState::from_bytes(b"bad"), None);
}

#[test]
fn every_blade_material_has_valid_stats() {
    let t = builtin().unwrap();
    for m in t.iter() {
        let s = parts(&m.key, "wood", "wood").stats(&t).unwrap();
        assert!(s.durability > 0 && s.hardness <= m.tier.min(4));
    }
}
