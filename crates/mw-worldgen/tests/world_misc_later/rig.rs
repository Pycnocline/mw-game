use mw_worldgen::world_misc_later::rig::*;

#[test]
fn tunnel_miner_rates_and_power_pause() {
    assert_eq!(tunnel_block_ms(1), Some(4000));
    assert_eq!(tunnel_block_ms(3), Some(1000));
    assert_eq!(tunnel_block_ms(4), None);
    let mut m = TunnelMiner::new(2).unwrap();
    assert_eq!(m.advance(true, 1500), 0);
    // 缺电：进度保留，不前进。
    assert_eq!(m.advance(false, 10_000), 0);
    assert_eq!(m.progress_ms, 1500);
    // 来电后再 500 毫秒凑满第一块；再 4,000 毫秒两块。
    assert_eq!(m.advance(true, 500), 1);
    assert_eq!(m.advance(true, 4000), 2);
    assert_eq!(m.mined, 3);
    assert!(TunnelMiner::new(0).is_none());
}

#[test]
fn mount_fixes_direction_and_start() {
    let m = Mount {
        origin: [10, 5, 10],
        facing: 2,
    };
    assert_eq!(m.cell(3), Some([7, 5, 10]));
    assert_eq!(Mount { facing: 1, ..m }.cell(1), Some([10, 5, 11]));
    assert_eq!(Mount { facing: 9, ..m }.cell(1), None);
    assert!(tunnel_can_mine(true) && !tunnel_can_mine(false));
}

#[test]
fn ports_keep_progress_without_power() {
    assert_eq!(port_progress(300, false, 1000), 300);
    assert_eq!(port_progress(300, true, 1000), 1300);
    assert_eq!(drill_port_level(3), 3);
    assert!(first_rig_trophy(true, true) && !first_rig_trophy(true, false));
}
