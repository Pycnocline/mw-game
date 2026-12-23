//! 牧场：旧域导入无损、v2 往返、行为与单机玩法一致。
use mw_genome::{Dec, Enc};
use mw_husbandry::{Pen, Trough};
use mw_mod_husbandry::{HusbandryModule, Pasture, PastureHost, PenPos, Stray};
use mw_runtime::Coord;
use mw_runtime::System;

#[derive(Default)]
struct Host {
    strays: Vec<Stray>,
    spawned: Vec<(String, [Coord; 3])>,
    dropped: Vec<(PenPos, String, u32)>,
    auto: bool,
}
impl PastureHost for Host {
    fn loaded(&self, _: PenPos) -> bool {
        true
    }
    fn seed(&self) -> u64 {
        0
    }
    fn cell(&self, _: PenPos) -> Option<mw_mod_husbandry::host::Cell> {
        None
    }
    fn strays(&self) -> Vec<Stray> {
        self.strays.clone()
    }
    fn spawn(&mut self, species: &str, at: [Coord; 3]) -> Option<u64> {
        self.spawned.push((species.into(), at));
        Some(100 + self.spawned.len() as u64)
    }
    fn drop_item(&mut self, at: PenPos, item: &str, n: u32) {
        self.dropped.push((at, item.into(), n));
    }
    fn auto_collect(&self) -> bool {
        self.auto
    }
}

type Items<'a> = &'a [(&'a str, u32)];
type Row<'a> = (PenPos, &'a Pen, Items<'a>, &'a [u64], Items<'a>);

/// 与单机包 v1 完全相同的布局，独立于被测读取器手写。
fn legacy(pens: &[Row]) -> Vec<u8> {
    let mut e = Enc::default();
    e.u32(1).u32(pens.len() as u32);
    for (pos, pen, trough, actors, produced) in pens {
        // 坐标随宽度写；默认 32 位即旧格式。
        let mut at = Vec::new();
        mw_runtime::put3(&mut at, *pos);
        for b in at {
            e.u8(b);
        }
        pen.encode(&mut e);
        e.u32(trough.len() as u32);
        for (k, v) in *trough {
            e.str(k).u32(*v);
        }
        e.u32(actors.len() as u32);
        for a in *actors {
            e.u64(*a);
        }
        e.u32(produced.len() as u32);
        for (k, v) in *produced {
            e.str(k).u32(*v);
        }
    }
    e.finish()
}

#[test]
fn legacy_import_keeps_every_field() {
    let mut pen = Pen::new(32);
    pen.add_adult(0, 5).unwrap();
    pen.add_adult(1, 7).unwrap();
    let bytes = legacy(&[
        (
            [3, 64, -9],
            &pen,
            &[("fodder", 4_000)],
            &[11, 12],
            &[("milk", 2)],
        ),
        ([-1, 60, 0], &Pen::new(32), &[], &[], &[]),
    ]);
    let p = Pasture::from_legacy(&bytes).unwrap();
    assert_eq!(p.pens().len(), 2);
    let e = p.pen([3, 64, -9]).unwrap();
    assert_eq!(e.pen, pen);
    assert_eq!(e.trough.0.get("fodder"), Some(&4_000));
    assert_eq!(e.actors.iter().copied().collect::<Vec<_>>(), [11, 12]);
    assert_eq!(e.produced.get("milk"), Some(&2));
    assert!(p.pen([-1, 60, 0]).is_some());
    let mut enc = Enc::default();
    p.encode(&mut enc);
    let back = Pasture::decode(&mut Dec::new(&enc.finish())).unwrap();
    assert_eq!(back, p);
}

#[test]
fn legacy_conflicts_stop_the_import() {
    let pen = Pen::new(32);
    let dup = legacy(&[
        ([0, 0, 0], &pen, &[], &[], &[]),
        ([0, 0, 0], &pen, &[], &[], &[]),
    ]);
    assert!(Pasture::from_legacy(&dup).is_err());
    let mut odd = Pen::new(32);
    odd.add_adult(2, 0).unwrap();
    assert!(Pasture::from_legacy(&legacy(&[([0, 0, 0], &odd, &[], &[], &[])])).is_err());
    let mut v = legacy(&[]);
    v[0] = 9;
    assert!(Pasture::from_legacy(&v).is_err());
}

#[test]
fn feeding_breeds_births_and_collects() {
    let mut p = Pasture::new();
    let mut host = Host {
        auto: true,
        ..Default::default()
    };
    let pos = [10, 64, 10];
    p.ensure(pos);
    host.strays = vec![
        Stray {
            id: 1,
            species: "base:animal_dairy".into(),
            pos_mm: [10_500, 64_000, 10_500],
        },
        Stray {
            id: 2,
            species: "base:animal_dairy".into(),
            pos_mm: [10_900, 64_000, 10_500],
        },
        Stray {
            id: 3,
            species: "base:animal_dairy".into(),
            pos_mm: [90_000, 64_000, 0],
        },
        Stray {
            id: 4,
            species: "base:unknown".into(),
            pos_mm: [10_500, 64_000, 10_500],
        },
    ];
    p.bind(0, &host);
    assert_eq!(p.pen(pos).unwrap().actors.len(), 2);
    for _ in 0..4 {
        p.add_fodder(pos, 0, &mut host);
    }
    p.advance_pen(pos, 8_000, &mut host);
    assert_eq!(host.spawned.len(), 1);
    assert_eq!(
        host.spawned[0],
        ("base:animal_dairy".to_string(), [11_500, 64_000, 10_500])
    );
    assert!(p.pen(pos).unwrap().actors.contains(&101));
    assert!(host.dropped.iter().all(|d| d.0 == [10, 65, 10]));
    p.advance_pen(pos, 12_000, &mut host);
    let milk: u32 = host
        .dropped
        .iter()
        .filter(|d| d.1 == "milk")
        .map(|d| d.2)
        .sum();
    assert!(milk > 0, "到期应产出牛奶并掉落");
}

#[test]
fn system_v7_roundtrip_and_v1_v6_load_compat() {
    let mut sys = HusbandryModule::system(7).unwrap();
    sys.pasture_mut().ensure([1, 2, 3]).trough = Trough(Default::default());
    let bytes = sys.save();
    let back = sys.restore(7, &bytes).unwrap();
    assert_eq!(back.pasture(), sys.pasture());
    assert!(sys.restore(8, &bytes).is_err());
    // v6 载荷是 v7 去掉个体状态段，旧档可读且个体表为空。
    let empty = HusbandryModule::system(7).unwrap();
    let mut v6 = empty.save();
    let mut livestock_tail = Enc::default();
    mw_mod_husbandry::Livestock::default().encode(&mut livestock_tail);
    v6.truncate(v6.len() - livestock_tail.finish().len());
    assert!(empty.restore(6, &v6).unwrap().pasture().pens().is_empty());
    // v1 载荷是 v7 去掉牧场段、场地段、蜂场段、巢框段、兽群段与个体状态段。
    let mut v1 = v6;
    let mut tail = Enc::default();
    Pasture::new().encode(&mut tail);
    mono_site(&empty).encode(&mut tail);
    mw_mod_husbandry::Apiary::new(7).encode(&mut tail);
    tail.u32(0);
    tail.u8(0).u32(0);
    tail.u32(0); // 野外牲畜群记录
    v1.truncate(v1.len() - tail.finish().len());
    assert!(empty.restore(1, &v1).unwrap().pasture().pens().is_empty());
}

#[test]
fn pasture_decode_accepts_two_species_prefix_and_rejects_invalid() {
    let mut pen = Pen::new(32);
    pen.add_adult(0, 0).unwrap();
    pen.add_adult(1, 0).unwrap();
    let mut enc = Enc::default();
    enc.u32(2)
        .str("base:animal_dairy")
        .str("base:animal_fowl")
        .u32(1);
    let mut at = Vec::new();
    mw_runtime::put3(&mut at, [1, 2, 3]);
    for b in at {
        enc.u8(b);
    }
    pen.encode(&mut enc);
    enc.u32(0).u32(0).u32(0);
    let p = Pasture::decode(&mut Dec::new(&enc.finish())).unwrap();
    assert_eq!(p.pen([1, 2, 3]).unwrap().pen, pen);

    let mut wrong_order = Enc::default();
    wrong_order
        .u32(2)
        .str("base:animal_fowl")
        .str("base:animal_dairy")
        .u32(0);
    assert!(Pasture::decode(&mut Dec::new(&wrong_order.finish())).is_err());

    let mut empty_table = Enc::default();
    empty_table.u32(0).u32(0);
    assert!(Pasture::decode(&mut Dec::new(&empty_table.finish())).is_err());
}

#[test]
fn domain_framing_roundtrips_and_rejects_unknown_versions() {
    let mut sys = HusbandryModule::system(1).unwrap();
    sys.pasture_mut().ensure([4, 5, 6]);
    let bytes = sys.to_domain();
    assert_eq!(&bytes[..4], &7u32.to_le_bytes());
    let back = sys.from_domain(&bytes).unwrap();
    assert_eq!(back.pasture(), sys.pasture());
    let mut bad = bytes.clone();
    bad[0] = 9;
    assert!(sys.from_domain(&bad).is_err());
    assert!(sys.from_domain(&[1, 0]).is_err());
}

fn mono_site(_: &mw_mod_husbandry::HusbandrySystem) -> mw_mod_husbandry::Site {
    mw_mod_husbandry::Site::default()
}
