//! 存档体检：归类、重写量与真正变化量。

use mw_save::generation::{DirIo, GenStore};
use mw_save::inspect::{inspect, BLOCK};
use std::path::PathBuf;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mw-inspect-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn groups_pages_and_separates_rewritten_from_changed() {
    let dir = temp("groups");
    let mut big = vec![7u8; BLOCK * 3];
    let mut store = GenStore::open(DirIo::new(&dir).unwrap()).unwrap();
    let mut tx = store.begin_commit();
    tx.set_meta(b"meta".to_vec());
    tx.put_region([0, 0, 0], vec![1; 100]);
    tx.put_domain("sites", big.clone());
    tx.put_domain("wires", vec![2; 10]);
    tx.put_domain("pg--wires--0000000000000001", vec![3; 20]);
    tx.commit(0).unwrap();

    let first = inspect(&dir).unwrap();
    assert_eq!(first.previous, None);
    assert_eq!(first.total().written, 0);
    let wires = first.parts["wires"];
    assert_eq!((wires.files, wires.bytes), (2, 30));
    assert_eq!(first.parts["地形"].bytes, 100);

    // 大域只改一个字节，却整份重写；页整份是新的；地形没动。
    big[BLOCK + 5] = 8;
    let mut tx = store.begin_commit();
    tx.put_domain("sites", big);
    tx.put_domain("pg--wires--0000000000000002", vec![4; 30]);
    tx.commit(0).unwrap();

    let second = inspect(&dir).unwrap();
    assert_eq!(second.previous, Some(first.generation));
    let sites = second.parts["sites"];
    assert_eq!(sites.written, BLOCK as u64 * 3);
    assert_eq!(sites.changed, BLOCK as u64);
    let wires = second.parts["wires"];
    assert_eq!(
        (wires.written_files, wires.written, wires.changed),
        (1, 30, 30)
    );
    assert_eq!(second.parts["地形"].written, 0);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn refuses_a_directory_without_generations() {
    let dir = temp("empty");
    assert!(inspect(&dir).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}
