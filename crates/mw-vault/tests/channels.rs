use mw_vault::channels::{DeviceKind, Layout, LineKind, Verdict};
use mw_vault::power::{shed, Consumer};

fn line_row(l: &mut Layout, kind: LineKind, xs: std::ops::Range<i32>) {
    for x in xs {
        l.lines.insert([x, 0, 0], kind);
    }
}

fn dev(l: &mut Layout, id: u32, at: [i32; 3]) {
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
fn a_light_segment_is_the_bottleneck_and_diagnostics_name_it() {
    let mut l = Layout::default();
    l.cores.insert([0, 0, 0]);
    line_row(&mut l, LineKind::Trunk, 1..3);
    l.lines.insert([3, 0, 0], LineKind::Light);
    for (id, at) in [
        (10, [3, 1, 0]),
        (11, [3, -1, 0]),
        (12, [3, 0, 1]),
        (13, [3, 0, -1]),
        (14, [4, 0, 0]),
    ] {
        dev(&mut l, id, at);
    }
    let m = l.allocate();
    assert_eq!(online(&m), [10, 11, 12, 13]);
    assert_eq!(m[&14], Verdict::LineFull { cell: [3, 0, 0] });
    l.lines.insert([3, 0, 0], LineKind::Trunk);
    assert_eq!(online(&l.allocate()), [10, 11, 12, 13, 14]);
}

/// A core with six trunk spokes; every spoke cell has four free faces for devices.
fn spokes(l: &mut Layout, count: u32) {
    let dirs: [[i32; 3]; 6] = [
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
fn each_control_core_adds_32_channels() {
    let mut l = Layout::default();
    l.cores.insert([0, 0, 0]);
    spokes(&mut l, 40);
    let m = l.allocate();
    assert_eq!(online(&m).len(), 32);
    assert_eq!(m.values().filter(|v| **v == Verdict::NoChannel).count(), 8);
    // A second core of the same controller adds 32 more.
    l.cores.insert([0, 0, 0]);
    l.cores.insert([0, 0, -1]);
    l.lines.remove(&[0, 0, -1]);
    for (id, v) in l.allocate() {
        assert!(v.online() || id > 32, "{id} {v:?}");
    }
}

#[test]
fn nearest_devices_win_and_ties_go_to_the_lower_id() {
    let mut l = Layout::default();
    l.cores.insert([0, 0, 0]);
    l.lines.insert([1, 0, 0], LineKind::Light);
    // Four near devices on the first light cell fill it, so device 1 (far) is cut off
    // even though it has the lowest id.
    for (id, at) in [
        (5, [1, 1, 0]),
        (6, [1, -1, 0]),
        (7, [1, 0, 1]),
        (8, [1, 0, -1]),
    ] {
        dev(&mut l, id, at);
    }
    l.lines.insert([2, 0, 0], LineKind::Light);
    dev(&mut l, 1, [3, 0, 0]);
    let m = l.allocate();
    assert_eq!(online(&m), [5, 6, 7, 8]);
    assert_eq!(m[&1], Verdict::LineFull { cell: [1, 0, 0] });
}

#[test]
fn two_controllers_on_one_network_take_everything_offline() {
    let mut l = Layout::default();
    l.cores.insert([0, 0, 0]);
    l.cores.insert([6, 0, 0]);
    line_row(&mut l, LineKind::Trunk, 1..6);
    dev(&mut l, 1, [3, 1, 0]);
    assert_eq!(l.allocate()[&1], Verdict::Conflict);
    // Remove the second core: back to normal.
    l.cores.remove(&[6, 0, 0]);
    assert!(l.allocate()[&1].online());
}

#[test]
fn five_adjacent_cores_are_too_many_and_loose_devices_are_unreachable() {
    let mut l = Layout::default();
    for z in 0..5 {
        l.cores.insert([0, 0, z]);
    }
    dev(&mut l, 1, [1, 0, 0]);
    dev(&mut l, 2, [50, 50, 50]);
    let m = l.allocate();
    assert_eq!(m[&1], Verdict::TooManyCores);
    assert_eq!(m[&2], Verdict::Unreachable);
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
