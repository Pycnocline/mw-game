//! 状态域整域保存与分页保存的对照基准（只出数字，不作验收门槛）。
//!
//! 用法：`cargo run --release -p mw-headless --example page_bench -- DIR [记录数=100000]`
//! 在 `DIR` 下建两份存档，量首存、改十条、全部改动三种保存的耗时与写入量，再量重开读回。
//! 加 `--read` 只做重开读回：先写一遍、清掉系统页缓存后再跑，得到冷读数字。

use mw_save::paged_entries::{read_entries, write_entries};
use mw_save::{encode_entries, ChunkStore, DirStore, StateStore, WorldMeta};
use mw_world::{BlockPos, Registry};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

const DOMAIN: &str = "bench";
const RECORD_BYTES: usize = 64;

/// 设备铺成方阵，相邻隔三格：一页 32×32 的地面约一百台。
fn records(count: usize, value: u8) -> Vec<(BlockPos, Vec<u8>)> {
    let side = (count as f64).sqrt().ceil() as usize;
    (0..count)
        .map(|i| {
            let at = BlockPos::new((i % side * 3) as i32, 64, (i / side * 3) as i32);
            (at, vec![value; RECORD_BYTES])
        })
        .collect()
}

fn files(dir: &Path) -> BTreeMap<String, u64> {
    let entries = std::fs::read_dir(dir).expect("save dir");
    entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            let name = e.file_name().to_string_lossy().into_owned();
            meta.is_file().then_some((name, meta.len()))
        })
        .collect()
}

fn save(dir: &Path, store: &mut DirStore, name: &str, run: impl FnOnce(&mut DirStore) -> usize) {
    let before = files(dir);
    let start = Instant::now();
    store.begin_batch();
    let pages = run(store);
    store.flush().expect("flush");
    let took = start.elapsed();
    let written: u64 = files(dir)
        .iter()
        .filter(|(n, _)| !before.contains_key(*n))
        .map(|(_, len)| len)
        .sum();
    let total = files(dir).len();
    println!("  {name}: {took:?}，重写页 {pages}，新写 {written} 字节，目录内文件 {total}");
}

fn read_back(dir: &Path, count: usize) {
    let start = Instant::now();
    let mut store = DirStore::open(dir, &Registry::new()).expect("open");
    let bytes = read_entries(&mut store, DOMAIN, &mut Default::default());
    let bytes = bytes.expect("read").expect("saved");
    let got = mw_save::decode_entries(&bytes).expect("decode").len();
    println!("  重开读回 {got} 条: {:?}", start.elapsed());
    assert_eq!(got, count);
}

fn run(dir: &Path, paged: bool, count: usize) {
    let mut store =
        DirStore::create(dir, &Registry::new(), WorldMeta::default()).expect("create save");
    let mut ledger = Default::default();
    let mut write = |store: &mut DirStore, list: Vec<(BlockPos, Vec<u8>)>| {
        if paged {
            write_entries(store, DOMAIN, list, &mut ledger).expect("write pages")
        } else {
            let bytes = encode_entries(&list);
            store.write_state(DOMAIN, &bytes).expect("write");
            0
        }
    };
    let mut list = records(count, 1);
    save(dir, &mut store, "首次保存", |s| write(s, list.clone()));
    save(dir, &mut store, "没有改动", |s| write(s, list.clone()));
    for i in 0..10 {
        list[i * count / 10].1[0] = 2;
    }
    save(dir, &mut store, "散改十条", |s| write(s, list.clone()));
    save(dir, &mut store, "全部改动", |s| {
        write(s, records(count, 3))
    });
    drop(store);
    read_back(dir, count);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let read_only = args.iter().any(|a| a == "--read");
    let mut plain = args.iter().filter(|a| !a.starts_with("--"));
    let root = Path::new(plain.next().expect("用法：page_bench DIR [记录数]"));
    let count: usize = plain.next().and_then(|a| a.parse().ok()).unwrap_or(100_000);
    println!("记录 {count} 条，每条 {RECORD_BYTES} 字节");
    for (name, paged) in [("整域", false), ("分页", true)] {
        println!("{name}");
        let dir = root.join(name);
        if read_only {
            read_back(&dir, count);
        } else {
            std::fs::create_dir_all(root).expect("root dir");
            run(&dir, paged, count);
        }
    }
}
