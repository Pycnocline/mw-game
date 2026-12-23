//! 清单里的维度命名空间：同坐标互不覆盖、主维度格式不变、回收白名单认识带维度的名字。

use mw_save::generation::{is_managed, FaultIo, GenStore, Manifest, SaveIo, Tear, MAIN_DIM};

fn fresh() -> GenStore<FaultIo> {
    GenStore::open(FaultIo::new()).unwrap()
}

fn two_dims(s: &mut GenStore<FaultIo>, n: u8) -> Result<u64, mw_save::SaveError> {
    let mut tx = s.begin_commit();
    tx.set_meta(format!("seed 1\nn {n}\n").into_bytes());
    tx.put_region([0, 0, 0], vec![n; 30]);
    tx.put_region_in("base-nether", [0, 0, 0], vec![n + 100; 30]);
    tx.put_domain("chests", vec![n; 10]);
    tx.put_domain_in("base-nether", "chests", vec![n + 100; 10]);
    tx.put_domain_in("base-nether", "claims", vec![n; 5]);
    tx.commit(0)
}

#[test]
fn same_coordinate_and_domain_in_two_dimensions_never_collide() {
    let mut s = fresh();
    two_dims(&mut s, 1).unwrap();
    let io = s.into_io();
    for n in [
        "r.0.0.0.1.mwr",
        "r.base-nether.0.0.0.1.mwr",
        "state.chests.1.mws",
        "state.base-nether.chests.1.mws",
    ] {
        assert!(io.list().unwrap().contains(&n.to_string()), "{n}");
        assert!(is_managed(n));
    }
    let s = GenStore::open(io).unwrap();
    assert_eq!(s.read_region([0, 0, 0]).unwrap().unwrap(), vec![1; 30]);
    assert_eq!(
        s.read_region_in("base-nether", [0, 0, 0]).unwrap().unwrap(),
        vec![101; 30]
    );
    assert_eq!(
        s.read_region_in(MAIN_DIM, [0, 0, 0]).unwrap().unwrap(),
        vec![1; 30]
    );
    assert_eq!(
        s.read_domain_in("base-nether", "chests").unwrap().unwrap(),
        vec![101; 10]
    );
    assert_eq!(s.read_domain("chests").unwrap().unwrap(), vec![1; 10]);
    assert!(
        s.read_domain("claims").unwrap().is_none(),
        "维度之间的域名互不可见"
    );
    assert!(s.read_region_in("base-end", [0, 0, 0]).unwrap().is_none());
}

#[test]
fn main_only_manifest_has_no_dimension_lines() {
    let mut s = fresh();
    let mut tx = s.begin_commit();
    tx.set_meta(b"seed 1\n".to_vec());
    tx.put_region([1, 2, 3], vec![9; 8]);
    tx.put_domain("a", vec![1]);
    tx.put_region_in(MAIN_DIM, [4, 5, 6], vec![2; 8]);
    tx.commit(0).unwrap();
    let io = s.into_io();
    let text = String::from_utf8(io.read("save.1.manifest").unwrap()).unwrap();
    let kinds: Vec<&str> = text.lines().map(|l| l.split(' ').next().unwrap()).collect();
    assert_eq!(
        kinds,
        [
            "mw-save-manifest",
            "gen",
            "prev",
            "time_ms",
            "algo",
            "meta",
            "region",
            "region",
            "domain",
            "checksum"
        ]
    );
    for l in text.lines().filter(|l| l.starts_with("region")) {
        assert_eq!(l.split(' ').count(), 7, "主维度的区域行没有维度字段：{l}");
    }
    assert!(io.list().unwrap().contains(&"r.4.5.6.1.mwr".to_string()));
}

#[test]
fn dimension_manifest_roundtrips_and_declares_dims() {
    let mut s = fresh();
    two_dims(&mut s, 2).unwrap();
    let m = s.manifest().unwrap().clone();
    assert_eq!(m.dims.iter().collect::<Vec<_>>(), ["base-nether"]);
    assert_eq!(Manifest::from_text(&m.to_text()).unwrap(), m);
    let text = m.to_text();
    assert!(text.lines().any(|l| l == "dim base-nether"));
}

#[test]
fn parser_rejects_undeclared_or_main_dimension_declarations() {
    let mut s = fresh();
    two_dims(&mut s, 1).unwrap();
    let good = s.manifest().unwrap().clone();
    assert!(Manifest::from_text(&good.to_text()).is_ok());
    // 文件属于没有声明的维度：校验和有效，但内容自相矛盾，必须拒绝。
    let mut undeclared = good.clone();
    undeclared.dims.clear();
    assert!(Manifest::from_text(&undeclared.to_text()).is_err());
    // 主维度不能作为额外维度声明。
    let mut main_dim = good.clone();
    main_dim.dims.insert(MAIN_DIM.to_string());
    assert!(Manifest::from_text(&main_dim.to_text()).is_err());
    // 非法 slug。
    let mut bad_slug = good;
    bad_slug.dims.insert("A.b".to_string());
    assert!(Manifest::from_text(&bad_slug.to_text()).is_err());
}

#[test]
fn managed_names_cover_dimensions_and_leave_sidecars_alone() {
    for n in [
        "r.base-nether.-1.0.3.7.mwr",
        "state.industry-deep_space.global.12.mws",
        "r.base-nether.0.0.0.1.mwr.tmp",
    ] {
        assert!(is_managed(n), "{n}");
    }
    for n in [
        "map.bin",
        "map.base-nether.bin",
        "player.json",
        "r.Base-nether.0.0.0.1.mwr",
        "r.nether.0.0.0.1.mwr",
        "state.a--b.x.1.mws",
        "r.a.b.0.0.0.1.mwr",
        "r.base-nether.0.0.1.mwr.x",
        "state.a.b.c.1.mws",
        "state.base-nether.my.chests.1.mws",
    ] {
        assert!(!is_managed(n), "{n}");
    }
}

#[test]
fn unchanged_dimension_files_are_inherited_and_survive_gc() {
    let mut s = fresh();
    two_dims(&mut s, 1).unwrap();
    for g in 2..=5u8 {
        let mut tx = s.begin_commit();
        tx.set_meta(format!("seed 1\nn {g}\n").into_bytes());
        tx.commit(0).unwrap();
    }
    let m = s.manifest().unwrap().clone();
    assert_eq!(
        m.dim_regions[&("base-nether".to_string(), [0, 0, 0])].name,
        "r.base-nether.0.0.0.1.mwr"
    );
    let io = s.into_io();
    assert!(io
        .list()
        .unwrap()
        .contains(&"r.base-nether.0.0.0.1.mwr".to_string()));
    let s = GenStore::open(io).unwrap();
    assert_eq!(
        s.read_region_in("base-nether", [0, 0, 0]).unwrap().unwrap(),
        vec![101; 30]
    );
}

#[test]
fn removing_a_dimension_domain_and_declaring_an_empty_dimension() {
    let mut s = fresh();
    two_dims(&mut s, 1).unwrap();
    let mut tx = s.begin_commit();
    tx.remove_domain_in("base-nether", "claims")
        .declare_dim("base-end");
    tx.commit(0).unwrap();
    assert!(s.read_domain_in("base-nether", "claims").unwrap().is_none());
    assert!(s.read_domain_in("base-nether", "chests").unwrap().is_some());
    let s = GenStore::open(s.into_io()).unwrap();
    assert!(s.manifest().unwrap().dims.contains("base-end"));
}

#[test]
fn bad_dimension_or_domain_names_are_refused_at_commit() {
    for (dim, dom) in [
        ("Base-nether", "a"),
        ("nether", "a"),
        ("a--b", "a"),
        ("-", "a"),
        ("a-b-c", "a"),
        ("base-", "a"),
        ("a.b", "a"),
        ("", "a"),
        ("base-nether", "a.b"),
        ("base-nether", ""),
    ] {
        let mut s = fresh();
        let mut tx = s.begin_commit();
        tx.set_meta(b"seed 1\n".to_vec());
        tx.put_domain_in(dim, dom, vec![1]);
        assert!(tx.commit(0).is_err(), "{dim}/{dom}");
        assert_eq!(s.generation(), 0);
    }
}

#[test]
fn crash_at_every_step_with_two_dimensions_yields_old_or_new() {
    let digest = |s: &GenStore<FaultIo>| {
        let m = s.manifest().unwrap();
        let mut out = vec![s.read_meta().unwrap().unwrap()];
        for d in m.domains.keys() {
            out.push(s.read_domain(d).unwrap().unwrap());
        }
        for r in m.regions.keys() {
            out.push(s.read_region(*r).unwrap().unwrap());
        }
        for (d, r) in m.dim_regions.keys() {
            out.push(s.read_region_in(d, *r).unwrap().unwrap());
        }
        for (dim, d) in m.dim_domains.keys() {
            out.push(s.read_domain_in(dim, d).unwrap().unwrap());
        }
        out
    };
    let mut base = fresh();
    two_dims(&mut base, 1).unwrap();
    let old = digest(&base);
    let io = base.into_io();
    let mut full = GenStore::open(io.clone()).unwrap();
    two_dims(&mut full, 2).unwrap();
    let new = digest(&full);
    let end = full.into_io();
    let total = end.ops() - io.ops();
    let commit_point = end.log()[io.ops()..]
        .iter()
        .rposition(|k| *k == "fsync_dir")
        .unwrap();
    for tear in [Tear::Empty, Tear::Half] {
        for k in 0..=total {
            let mut io = io.clone();
            let at = io.ops() + k;
            io.crash_at(at);
            let mut s = GenStore::open(io).unwrap();
            let _ = two_dims(&mut s, 2);
            let back = GenStore::open(s.into_io().restart(tear)).unwrap();
            let want = if k <= commit_point { &old } else { &new };
            assert_eq!(&digest(&back), want, "k={k}");
        }
    }
}
