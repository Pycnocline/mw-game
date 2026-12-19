//! 原地刷新的快照必须与完整重建逐字段一致，包括设备与田增删、停抽恢复之后。

use mw_mod_fluidfield::{sample_draw, FieldSnapshot, Wells};
use mw_runtime::System;

#[test]
fn refresh_matches_full_snapshot_after_every_step() {
    let mut sys = Wells::new(9, Default::default());
    let mut kept: FieldSnapshot = sys.snapshot();
    let draw = String::from_utf8(sample_draw(9)).unwrap();
    assert!(!draw.is_empty());
    let mut now = 0;
    let steps: Vec<(u64, String)> = vec![
        (0, draw.clone()),
        (20_000, draw.clone()),
        (0, "field_add 0 0 crude_oil 100 120".into()),
        (0, "field_add 1 -2 crude_oil 1000 500".into()),
        (0, "draw 1 -2".into()),
        (30_000, draw.clone()),
        (700_000, "field_add 0 0 light_gas 200 150".into()),
        (5_000, "draw 0 0".into()),
        (2_000_000, "bogus".into()),
    ];
    for (i, (advance, text)) in steps.iter().enumerate() {
        now += advance;
        if *advance > 0 {
            sys.advance(*advance);
        }
        let _ = sys.command(now, text.as_bytes());
        sys.refresh_snapshot(&mut kept);
        assert_eq!(kept, sys.snapshot(), "第 {i} 步：{text}");
    }
    assert!(!kept.fields.is_empty() && !kept.pumps.is_empty());
}
