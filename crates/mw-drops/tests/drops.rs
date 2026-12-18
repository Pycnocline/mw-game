use mw_drops::{Drops, Field};

/// 地面在 y=0 以下实心；`water` 为真时 y<4 的格有水并往 +x 流。
struct Flat {
    water: bool,
}

impl Field for Flat {
    fn solid(&self, c: [i32; 3]) -> bool {
        c[1] < 0
    }
    fn wet(&self, c: [i32; 3]) -> bool {
        self.water && c[1] >= 0 && c[1] < 4
    }
    fn flow(&self, _: [i32; 3]) -> [f32; 2] {
        [1.0, 0.0]
    }
}

fn stack(_: u32) -> u32 {
    64
}

fn run(d: &mut Drops, secs: f32, f: &Flat) {
    for _ in 0..(secs * 60.0) as usize {
        d.tick(1.0 / 60.0, f, &stack);
    }
}

#[test]
fn a_dropped_item_falls_and_rests_on_the_ground() {
    let mut d = Drops::new();
    d.spawn([0.5, 5.0, 0.5], [0.0; 3], 1, 3, 0.0);
    run(&mut d, 2.0, &Flat { water: false });
    let it = d.iter().next().unwrap();
    assert!(
        it.pos[1] > 0.0 && it.pos[1] < 0.3,
        "停在地面上：{}",
        it.pos[1]
    );
    assert_eq!(it.vel[1], 0.0);
}

#[test]
fn water_pushes_items_downstream_and_keeps_them_afloat() {
    let mut d = Drops::new();
    d.spawn([0.5, 1.0, 0.5], [0.0; 3], 1, 1, 0.0);
    run(&mut d, 2.0, &Flat { water: true });
    let it = d.iter().next().unwrap();
    assert!(it.pos[0] > 1.5, "被水流推走了：{}", it.pos[0]);
    assert!(it.pos[1] > 1.0, "没有沉底：{}", it.pos[1]);
}

#[test]
fn nearby_same_items_merge_up_to_the_stack_limit() {
    let mut d = Drops::new();
    d.spawn([0.5, 0.2, 0.5], [0.0; 3], 1, 40, 0.0);
    d.spawn([0.6, 0.2, 0.5], [0.0; 3], 1, 40, 0.0);
    d.spawn([0.6, 0.2, 0.6], [0.0; 3], 2, 5, 0.0);
    run(&mut d, 0.1, &Flat { water: false });
    let mut counts: Vec<_> = d.iter().map(|x| (x.item, x.count)).collect();
    counts.sort();
    assert_eq!(counts, vec![(1, 16), (1, 64), (2, 5)]);
}

#[test]
fn items_vanish_after_five_minutes() {
    let mut d = Drops::new();
    d.spawn([0.5, 0.2, 0.5], [0.0; 3], 1, 1, 0.0);
    run(&mut d, 299.0, &Flat { water: false });
    assert_eq!(d.len(), 1);
    run(&mut d, 2.0, &Flat { water: false });
    assert!(d.is_empty());
}

#[test]
fn pickup_waits_for_the_cooldown_then_pulls_and_collects() {
    let mut d = Drops::new();
    d.spawn([0.5, 0.2, 0.5], [0.0; 3], 7, 5, 0.5);
    let near = [0.5, 0.9, 1.5];
    let mut taken = 0;
    let mut accept = |_: u32, n: u32| {
        taken += n;
        0
    };
    d.collect(near, 0.016, &mut accept);
    assert_eq!(d.len(), 1, "冷却中不能拾取");
    run(&mut d, 0.6, &Flat { water: false });
    let mut got = vec![];
    for _ in 0..60 {
        got.extend(d.collect(near, 1.0 / 60.0, &mut accept));
        d.tick(1.0 / 60.0, &Flat { water: false }, &stack);
    }
    assert!(d.is_empty());
    assert_eq!(got, vec![(7, 5)]);
}

#[test]
fn a_full_inventory_leaves_the_rest_on_the_ground() {
    let mut d = Drops::new();
    d.spawn([0.5, 0.2, 0.5], [0.0; 3], 7, 10, 0.0);
    let mut accept = |_: u32, n: u32| n - 4;
    let got = d.collect([0.5, 0.3, 0.5], 0.016, &mut accept);
    assert_eq!(got, vec![(7, 4)]);
    assert_eq!(d.iter().next().unwrap().count, 6);
}

#[test]
fn scatter_splits_by_stack_limit_and_is_deterministic() {
    let make = || {
        let mut d = Drops::new();
        d.scatter([0.5, 1.0, 0.5], 3, 150, 64, 0.5);
        d.iter().map(|x| (x.count, x.vel)).collect::<Vec<_>>()
    };
    let a = make();
    assert_eq!(a.iter().map(|x| x.0).collect::<Vec<_>>(), vec![64, 64, 22]);
    assert_eq!(a, make());
}

#[test]
fn bytes_round_trip_and_reject_garbage() {
    let mut d = Drops::new();
    d.spawn([1.0, 2.0, 3.0], [0.5, 0.0, -1.0], 9, 17, 0.25);
    d.spawn([4.0, 5.0, 6.0], [0.0; 3], 2, 1, 0.0);
    let bytes = d.to_bytes();
    let mut e = Drops::new();
    e.restore(&bytes).unwrap();
    assert_eq!(d.iter().collect::<Vec<_>>(), e.iter().collect::<Vec<_>>());
    assert!(e.restore(&bytes[..bytes.len() - 1]).is_err());
    assert!(e.restore(&[0; 3]).is_err());
}

#[test]
fn the_cap_drops_the_oldest() {
    let mut d = Drops::new();
    d.params.cap = 3;
    for i in 0..5 {
        d.spawn([0.5, 0.2, 0.5], [0.0; 3], i, 1, 0.0);
        run(&mut d, 0.02, &Flat { water: false });
    }
    assert_eq!(d.len(), 3);
}
