//! 清单的格式版本门、文件归属校验与主维度格式：这些保护独立于崩溃注入测试。

use mw_save::generation::{FaultIo, GenStore, Manifest, SaveIo};
use mw_save::SaveError;

/// 独立实现的 FNV-1a 32 位，不调用被测代码。
fn fnv(bytes: &[u8]) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for &b in bytes {
        h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
    }
    h
}

/// 去掉末行校验和，对改动后的正文重新签名（按头部版本选择 FNV-1a-32 或 Fast64）。
fn resign(text: &str) -> String {
    let mut body = String::new();
    for l in text.lines().filter(|l| !l.starts_with("checksum")) {
        body.push_str(l);
        body.push('\n');
    }
    if text.starts_with("mw-save-manifest 4\n") {
        format!(
            "{body}checksum {:016x}\n",
            mw_save::fast_checksum64(body.as_bytes())
        )
    } else {
        format!("{body}checksum {:08x}\n", fnv(body.as_bytes()))
    }
}

fn two_dims(s: &mut GenStore<FaultIo>, n: u8) {
    let mut tx = s.begin_commit();
    tx.set_meta(format!("seed 1\nn {n}\n").into_bytes());
    tx.put_region([0, 0, 0], vec![n; 30]);
    tx.put_region_in("base-nether", [0, 0, 0], vec![n + 100; 30]);
    tx.put_domain("chests", vec![n; 10]);
    tx.put_domain_in("base-nether", "chests", vec![n + 100; 10]);
    tx.commit(0).unwrap();
}

fn fresh() -> GenStore<FaultIo> {
    GenStore::open(FaultIo::new()).unwrap()
}

#[test]
fn main_only_manifest_is_byte_identical_to_single_dimension_format() {
    let mut s = fresh();
    let mut tx = s.begin_commit();
    tx.set_meta(b"seed 1\n".to_vec());
    tx.put_region([1, 2, 3], vec![9; 8]);
    tx.put_domain("a", vec![1]);
    tx.commit(0).unwrap();
    let io = s.into_io();
    let got = String::from_utf8(io.read("save.1.manifest").unwrap()).unwrap();
    // 新提交默认写出 v4（algo fast64 + 16 位校验和）。
    let want_v4_body = format!(
        "mw-save-manifest 4\ngen 1\nprev none\ntime_ms 0\nalgo fast64\n\
         meta world.1.txt 7 {:016x}\n\
         region 1 2 3 r.1.2.3.1.mwr 8 {:016x}\n\
         domain a state.a.1.mws 1 {:016x}\n",
        mw_save::fast_checksum64(b"seed 1\n"),
        mw_save::fast_checksum64(&[9; 8]),
        mw_save::fast_checksum64(&[1]),
    );
    let want_v4 = format!(
        "{want_v4_body}checksum {:016x}\n",
        mw_save::fast_checksum64(want_v4_body.as_bytes())
    );
    assert_eq!(got, want_v4);
    // 旧格式 v2（FNV-1a-32）仍保持逐字节双读兼容。
    let body = format!(
        "mw-save-manifest 2\ngen 1\nprev none\ntime_ms 0\n\
         meta world.1.txt 7 {:08x}\n\
         region 1 2 3 r.1.2.3.1.mwr 8 {:08x}\n\
         domain a state.a.1.mws 1 {:08x}\n",
        fnv(b"seed 1\n"),
        fnv(&[9; 8]),
        fnv(&[1]),
    );
    let legacy = format!("{body}checksum {:08x}\n", fnv(body.as_bytes()));
    let parsed = Manifest::from_text(&legacy).unwrap();
    assert_eq!(parsed.to_legacy_text(), legacy);
}

#[test]
fn header_version_tracks_whether_extra_dimensions_exist() {
    let mut s = fresh();
    let mut tx = s.begin_commit();
    tx.set_meta(b"seed 1\n".to_vec());
    tx.commit(0).unwrap();
    two_dims(&mut s, 2);
    let io = s.into_io();
    let v1 = String::from_utf8(io.read("save.1.manifest").unwrap()).unwrap();
    let v2 = String::from_utf8(io.read("save.2.manifest").unwrap()).unwrap();
    assert!(v1.starts_with("mw-save-manifest 4\n"));
    assert!(!v1.contains("\ndim "));
    assert!(v2.starts_with("mw-save-manifest 4\n"));
    assert!(v2.contains("\ndim base-nether\n"));
    let s = GenStore::open(io).unwrap();
    assert_eq!(s.generation(), 2);
}

#[test]
fn newer_format_version_refuses_to_open_instead_of_falling_back() {
    let mut s = fresh();
    two_dims(&mut s, 1);
    let mut io = s.into_io();
    io.write_file("save.2.manifest", b"mw-save-manifest 9\nwhatever\n")
        .unwrap();
    io.fsync_file("save.2.manifest").unwrap();
    io.fsync_dir().unwrap();
    match GenStore::open(io) {
        Err(SaveError::Version(9)) => {}
        other => panic!("应拒绝打开：{:?}", other.map(|s| s.generation())),
    }
}

#[test]
fn corrupt_newest_manifest_still_falls_back_to_previous_generation() {
    let mut s = fresh();
    two_dims(&mut s, 1);
    let mut io = s.into_io();
    let mut text = String::from_utf8(io.read("save.1.manifest").unwrap()).unwrap();
    text = text.replace("gen 1", "gen 2");
    // 版本 3 合法，但改了正文而校验和没变：是损坏，不是不支持。
    io.write_file("save.2.manifest", text.as_bytes()).unwrap();
    io.fsync_file("save.2.manifest").unwrap();
    let s = GenStore::open(io).unwrap();
    assert_eq!(s.generation(), 1);
    assert!(!s.problems().is_empty());
}

#[test]
fn version_below_two_is_corrupt_not_unsupported() {
    let mut s = fresh();
    two_dims(&mut s, 1);
    let mut io = s.into_io();
    io.write_file("save.2.manifest", b"mw-save-manifest 1\ngen 2\n")
        .unwrap();
    let s = GenStore::open(io).unwrap();
    assert_eq!(s.generation(), 1);
}

#[test]
fn files_must_belong_to_their_dimension_and_record() {
    let mut s = fresh();
    two_dims(&mut s, 1);
    let good = s.manifest().unwrap().clone();
    let nether = "base-nether".to_string();
    let cases: Vec<(&str, Manifest)> = {
        let mut v = Vec::new();
        let mut m = good.clone();
        m.dim_domains
            .get_mut(&(nether.clone(), "chests".into()))
            .unwrap()
            .name = "state.chests.1.mws".into();
        v.push(("额外维度的域引用主维度文件", m));
        let mut m = good.clone();
        m.dim_regions
            .get_mut(&(nether.clone(), [0, 0, 0]))
            .unwrap()
            .name = "r.0.0.0.1.mwr".into();
        v.push(("额外维度的区域引用主维度文件", m));
        let mut m = good.clone();
        m.dim_regions
            .get_mut(&(nether.clone(), [0, 0, 0]))
            .unwrap()
            .name = "r.base-nether.1.0.0.1.mwr".into();
        v.push(("区域坐标与文件名不符", m));
        let mut m = good.clone();
        m.dim_domains
            .get_mut(&(nether.clone(), "chests".into()))
            .unwrap()
            .name = "state.base-nether.claims.1.mws".into();
        v.push(("域名与文件名不符", m));
        let mut m = good.clone();
        m.dim_domains
            .get_mut(&(nether.clone(), "chests".into()))
            .unwrap()
            .name = "state.base-nether.chests.9.mws".into();
        v.push(("文件代号超过本清单的代号", m));
        let mut m = good.clone();
        m.domains.get_mut("chests").unwrap().name = "state.base-nether.chests.1.mws".into();
        v.push(("主维度的域引用额外维度文件", m));
        let mut m = good.clone();
        let dup = m.domains["chests"].clone();
        m.domains.insert("other".into(), dup);
        v.push(("同一文件被两条记录引用", m));
        v
    };
    for (what, m) in cases {
        assert!(Manifest::from_text(&m.to_text()).is_err(), "{what}");
    }
    assert!(Manifest::from_text(&good.to_text()).is_ok());
}

#[test]
fn legal_inheritance_of_older_generation_files_is_accepted() {
    let mut s = fresh();
    two_dims(&mut s, 1);
    for g in 2..=4u8 {
        let mut tx = s.begin_commit();
        tx.set_meta(format!("seed 1\nn {g}\n").into_bytes());
        tx.commit(0).unwrap();
    }
    let m = s.manifest().unwrap().clone();
    assert_eq!(m.gen, 4);
    let nether = ("base-nether".to_string(), [0, 0, 0]);
    assert_eq!(m.dim_regions[&nether].name, "r.base-nether.0.0.0.1.mwr");
    assert_eq!(Manifest::from_text(&m.to_text()).unwrap(), m);
}

#[test]
fn duplicate_or_contradictory_lines_are_rejected() {
    let mut s = fresh();
    two_dims(&mut s, 1);
    let text = s.manifest().unwrap().to_text();
    let dup_of = |prefix: &str| {
        let mut out = String::new();
        for l in text.lines() {
            out.push_str(l);
            out.push('\n');
            if l.starts_with(prefix) {
                out.push_str(l);
                out.push('\n');
            }
        }
        resign(&out)
    };
    for p in [
        "gen ", "prev ", "time_ms ", "dim ", "meta ", "region ", "domain ",
    ] {
        assert!(Manifest::from_text(&dup_of(p)).is_err(), "重复的 {p} 行");
    }
    // 同一维度声明了两次、同一区域在额外维度里被记两条也算重复。
    assert!(
        Manifest::from_text(&resign(&text)).is_ok(),
        "重新签名本身不改变内容"
    );
}

#[test]
fn manifest_file_name_must_match_its_generation() {
    let mut s = fresh();
    two_dims(&mut s, 1);
    two_dims(&mut s, 2);
    let mut io = s.into_io();
    // 把第 1 代清单复制成 save.3.manifest：正文是第 1 代，名字却是第 3 代。
    let first = io.read("save.1.manifest").unwrap();
    io.write_file("save.3.manifest", &first).unwrap();
    io.fsync_file("save.3.manifest").unwrap();
    let s = GenStore::open(io).unwrap();
    assert_eq!(s.generation(), 2, "冒名的清单不能被选中");
    assert!(!s.problems().is_empty());
}
