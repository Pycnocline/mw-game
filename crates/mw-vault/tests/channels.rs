use mw_coord::{coord, Coord};
use mw_vault::channels::{Capacity, DeviceKind, Layout, LineKind, Rules, Verdict};
use mw_vault::power::{shed, Consumer};

fn line_row(l: &mut Layout, kind: LineKind, xs: std::ops::Range<i32>) {
    for x in xs {
        l.lines.insert([coord(x), 0, 0], kind);
    }
}

fn dev(l: &mut Layout, id: u32, at: [Coord; 3]) {
    l.devices.insert(id, (DeviceKind::Terminal, at));
}

fn online(m: &std::collections::BTreeMap<u32, Verdict>) -> Vec<u32> {
    m.iter()
        .filter(|(_, v)| v.online())
        .map(|(&k, _)| k)
        .collect()
}

#[test]
fn small_net_without_controller_takes_six_devices() {
    let mut l = Layout::default();
    line_row(&mut l, LineKind::Trunk, 0..3);
    // Seven terminals around the three trunk cells.
    for (i, at) in [
        [0, 1, 0],
        [0, -1, 0],
        [1, 1, 0],
        [1, -1, 0],
        [2, 1, 0],
        [2, -1, 0],
        [3, 0, 0],
    ]
    .into_iter()
    .enumerate()
    {
        dev(&mut l, i as u32 + 1, at);
    }
    let m = l.allocate();
    assert_eq!(online(&m), [1, 2, 3, 4, 5, 6]);
    assert_eq!(m[&7], Verdict::NeedsController);
    // One control core makes room for all seven.
    l.cores.insert([-1, 0, 0]);
    let m = l.allocate();
    assert_eq!(online(&m), [1, 2, 3, 4, 5, 6, 7]);
}

#[test]
fn a_thin_cable_carries_any_number_of_devices() {
    let mut l = Layout::default();
    l.cores.insert([0, 0, 0]);
    line_row(&mut l, LineKind::Light, 1..9);
    for x in 1..9 {
        dev(&mut l, x as u32, [x, 1, 0]);
        dev(&mut l, x as u32 + 8, [x, -1, 0]);
    }
    assert_eq!(online(&l.allocate()).len(), 16);
}

/// A core with six trunk spokes; every spoke cell has four free faces for devices.
fn spokes(l: &mut Layout, count: u32) {
    let dirs: [[Coord; 3]; 6] = [
        [1, 0, 0],
        [-1, 0, 0],
        [0, 1, 0],
        [0, -1, 0],
        [0, 0, 1],
        [0, 0, -1],
    ];
    let mut id = 1;
    for d in dirs {
        for step in 1..=3 {
            let at = [d[0] * step, d[1] * step, d[2] * step];
            l.lines.insert(at, LineKind::Trunk);
            for side in dirs
                .iter()
                .filter(|s| s.iter().zip(&d).all(|(a, b)| a * b == 0))
            {
                if id <= count {
                    l.devices.insert(
                        id,
                        (
                            DeviceKind::Rack,
                            [at[0] + side[0], at[1] + side[1], at[2] + side[2]],
                        ),
                    );
                    id += 1;
                }
            }
        }
    }
}

#[test]
fn each_control_core_adds_32_channels_and_there_is_no_core_limit() {
    let mut l = Layout::default();
    l.cores.insert([0, 0, 0]);
    spokes(&mut l, 40);
    let out = l.allocate_nets();
    assert_eq!(online(&out.verdicts).len(), 32);
    assert_eq!((out.nets[0].used, out.nets[0].total), (32, 32));
    assert_eq!(out.nets[0].offline.len(), 8);
    let first = out.nets[0].offline[0];
    assert_eq!(out.verdicts[&first], Verdict::NoChannel);
    // A second core anywhere on the same network adds 32 more.
    l.cores.insert([40, 0, 0]);
    assert_eq!(l.allocate_nets().nets.len(), 2, "not touching yet");
    for x in 4..40 {
        l.lines.insert([x, 0, 0], LineKind::Light);
    }
    let out = l.allocate_nets();
    assert_eq!((out.nets[0].used, out.nets[0].total), (40, 64));
    assert!(out.nets[0].offline.is_empty());
    for x in 41..49 {
        l.cores.insert([x, 0, 0]);
    }
    assert_eq!(l.allocate_nets().nets[0].total, 32 * 10);
}

#[test]
fn nearest_devices_win_and_ties_go_to_the_lower_id() {
    let mut l = Layout::default();
    l.rules.per_core = 2;
    l.cores.insert([0, 0, 0]);
    line_row(&mut l, LineKind::Light, 1..3);
    dev(&mut l, 1, [3, 0, 0]);
    dev(&mut l, 6, [1, 1, 0]);
    dev(&mut l, 5, [1, -1, 0]);
    dev(&mut l, 7, [1, 0, 1]);
    let m = l.allocate();
    assert_eq!(online(&m), [5, 6]);
    assert_eq!(m[&5], Verdict::Online { hops: 2 });
    assert_eq!(m[&1], Verdict::NoChannel);
}

#[test]
fn loose_devices_are_unreachable() {
    let mut l = Layout::default();
    l.cores.insert([0, 0, 0]);
    dev(&mut l, 2, [50, 50, 50]);
    assert_eq!(l.allocate()[&2], Verdict::Unreachable);
}

#[test]
fn capacity_values_come_from_data_and_the_rule_can_be_replaced() {
    assert_eq!(
        Rules::default(),
        Rules {
            per_core: 32,
            small_net: 6
        }
    );
    assert_eq!(
        Rules::parse(r#"{"per_core":8,"small_net":2}"#).map(|r| r.total(3)),
        Ok(24)
    );
    assert!(Rules::parse(r#"{"per_core":8}"#).is_err());
    struct One;
    impl Capacity for One {
        fn total(&self, _: u32) -> u32 {
            1
        }
    }
    let mut l = Layout::default();
    l.lines.insert([0, 0, 0], LineKind::Light);
    dev(&mut l, 1, [1, 0, 0]);
    dev(&mut l, 2, [-1, 0, 0]);
    assert_eq!(online(&l.allocate_with(&One).verdicts), [1]);
}

#[test]
fn separate_networks_are_computed_apart() {
    let mut l = Layout::default();
    l.cores.insert([0, 0, 0]);
    l.lines.insert([1, 0, 0], LineKind::Light);
    dev(&mut l, 1, [1, 1, 0]);
    l.lines.insert([20, 0, 0], LineKind::Light);
    dev(&mut l, 2, [20, 1, 0]);
    dev(&mut l, 3, [20, -1, 0]);
    let m = l.allocate();
    assert!(m[&1].online());
    // Net two has no controller: device 2 is the origin, 3 joins it.
    assert!(m[&2].online() && m[&3].online());
}

#[test]
fn power_shortage_sheds_high_ids_first_and_keeps_stored_items() {
    // One core, devices 1 to 8, device 3 is a rack with four disks: 2 + 8 + 4 = 14.
    let devices: Vec<_> = (1..=8)
        .map(|id| Consumer {
            id,
            disks: if id == 3 { 4 } else { 0 },
            protected: false,
        })
        .collect();
    let s = shed(1, &devices, 14);
    assert!(s.offline.is_empty() && s.load == 14);
    let s = shed(1, &devices, 10);
    assert_eq!(s.offline.into_iter().collect::<Vec<_>>(), [5, 6, 7, 8]);
    assert_eq!(s.load, 10);
    assert!(!s.controller_offline);
    // Supply restored: nobody offline.
    assert!(shed(1, &devices, 14).offline.is_empty());
}

#[test]
fn protected_devices_go_last_and_the_controller_after_everything() {
    let mut devices: Vec<_> = (1..=4)
        .map(|id| Consumer {
            id,
            disks: 0,
            protected: false,
        })
        .collect();
    devices[3].protected = true;
    // Load is 2 + 4 = 6. Supply 4 sheds 4 then 3 although 4 has the highest id.
    let s = shed(1, &devices, 4);
    assert_eq!(s.offline.into_iter().collect::<Vec<_>>(), [2, 3]);
    let s = shed(1, &devices, 1);
    assert!(s.controller_offline && s.offline.len() == 4 && s.load == 0);
}

#[test]
fn different_colors_do_not_connect_and_undyed_joins_any() {
    let mut l = Layout::default();
    line_row(&mut l, LineKind::Light, 0..3);
    l.colors.insert([0, 0, 0], 1);
    l.colors.insert([1, 0, 0], 2);
    let nets = l.allocate_nets().labels;
    assert_ne!(nets[&[0, 0, 0]], nets[&[1, 0, 0]]);
    // 第三格没染色，跟着第二格走。
    assert_eq!(nets[&[1, 0, 0]], nets[&[2, 0, 0]]);
    l.colors.remove(&[1, 0, 0]);
    let nets = l.allocate_nets().labels;
    assert_eq!(nets[&[0, 0, 0]], nets[&[2, 0, 0]]);
}
