use super::*;
use mw_map::{Column, REGION};

const NETHER: &str = "base-nether";

fn dir(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("mw-map-store-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn column(height: i32) -> Column {
    Column {
        height,
        color: [1, 2, 3],
        water: 0,
    }
}

fn names(dir: &Path) -> Vec<String> {
    let files = std::fs::read_dir(dir).unwrap();
    let mut v: Vec<_> = files
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    v.sort();
    v
}

#[test]
fn only_changed_regions_are_written_and_dimensions_stay_apart() {
    let (dir, main) = (dir("regions"), mw_play::main_dimension_slug());
    let mut store = MapStore::new(Some(dir.clone()));
    let mut cache = MapCache::default();
    cache.insert(-1, 0, column(5));
    cache.insert(REGION, 0, column(6));
    assert!(store.save(&main, &mut cache, true).is_empty());
    assert_eq!(names(&dir), ["map.-1.0.bin", "map.1.0.bin"]);

    // 没有改动的区域不再写：删掉它的文件后存盘，文件不会回来。
    std::fs::remove_file(dir.join("map.1.0.bin")).unwrap();
    cache.insert(-1, 0, column(9));
    assert!(store.save(&main, &mut cache, false).is_empty());
    // 读之前先等后台写完。
    let back = store.load(&main);
    assert_eq!((back.len(), back.get(-1, 0)), (1, Some(column(9))));

    let mut other = store.load(NETHER);
    assert!(other.is_empty(), "新维度看不到主维度的地图");
    other.insert(3, 3, column(1));
    store.save(NETHER, &mut other, false);
    drop(store);
    assert_eq!(names(&dir), ["map.-1.0.bin", "map.base-nether.0.0.bin"]);
    let mut store = MapStore::new(Some(dir.clone()));
    assert_eq!(store.load(NETHER).get(3, 3), Some(column(1)));
    assert_eq!(store.load(&main).get(3, 3), None);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn failed_writes_are_reported_kept_and_retried() {
    let (dir, main) = (dir("retry"), mw_play::main_dimension_slug());
    let mut store = MapStore::new(Some(dir.clone()));
    let mut cache = MapCache::default();
    cache.insert(0, 0, column(5));
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(store.save(&main, &mut cache, true).len(), 1);
    assert_eq!(store.load(&main).get(0, 0), Some(column(5)), "内存里还留着");
    std::fs::create_dir_all(&dir).unwrap();
    assert!(store.save(&main, &mut cache, true).is_empty());
    assert_eq!(names(&dir), ["map.0.0.bin"]);
    std::fs::remove_dir_all(dir).unwrap();
}

/// 前一份写失败、后一份写成时，之后的存盘不能拿前一份去重试。
#[cfg(unix)]
#[test]
fn a_late_failure_never_replaces_newer_content() {
    let (dir, main) = (dir("late"), mw_play::main_dimension_slug());
    let mut store = MapStore::new(Some(dir.clone()));
    let mut cache = MapCache::default();
    // 管道没人读时，打开它写入会一直等，写盘线程停在第一份上。
    let pipe = dir.join("map.0.0.bin.tmp");
    let made = std::process::Command::new("mkfifo").arg(&pipe).status();
    assert!(made.unwrap().success());
    // 整块区域填满，一份超过管道缓冲区：读端开始读之前写盘线程写不完，也就换不了名。
    for x in 0..REGION {
        for z in 0..REGION {
            cache.insert(x, z, column(1));
        }
    }
    assert!(store.save(&main, &mut cache, false).is_empty());
    cache.insert(0, 0, column(2));
    assert!(store.save(&main, &mut cache, false).is_empty());
    // 先删掉管道名再读完：第一份刷盘或换名必然失败（各系统对管道刷盘的结果不同），第二份写成。
    let mut reader = std::fs::File::open(&pipe).unwrap();
    std::fs::remove_file(&pipe).unwrap();
    std::io::copy(&mut reader, &mut std::io::sink()).unwrap();
    for _ in 0..2 {
        assert!(store.save(&main, &mut cache, true).is_empty());
        assert_eq!(store.load(&main).get(0, 0), Some(column(2)));
    }
    drop(store);
    std::fs::remove_dir_all(dir).unwrap();
}

/// 自动存档没写成、随后的存盘补写成功时，不再报错（否则退出时会跳过备份）。
#[test]
fn a_successful_retry_reports_nothing() {
    let (dir, main) = (dir("healed"), mw_play::main_dimension_slug());
    let mut store = MapStore::new(Some(dir.clone()));
    let mut cache = MapCache::default();
    std::fs::remove_dir_all(&dir).unwrap();
    cache.insert(0, 0, column(5));
    assert!(store.save(&main, &mut cache, false).is_empty());
    store.collect(true);
    std::fs::create_dir_all(&dir).unwrap();
    assert!(store.save(&main, &mut cache, true).is_empty());
    assert_eq!(names(&dir), ["map.0.0.bin"]);
    std::fs::remove_dir_all(dir).unwrap();
}
