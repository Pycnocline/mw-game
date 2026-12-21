//! 分页系统在代文件存档里只重写改过的页，读档得到完整的一代（#1239）。

mod paged_common;
use mw_runtime::{StateStore, World};
use paged_common::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

const PAGE_2: &str = "pg--base-records--0000000000000002";

#[test]
fn only_changed_pages_are_encoded_and_everything_reloads() {
    let encoded = Arc::new(AtomicUsize::new(0));
    let mut w = world(&encoded);
    let mut store = Gens::default();
    for id in 0..40 {
        set(&mut w, id, id + 1);
    }
    let count = |w: &World, store: &mut Gens| {
        let before = encoded.load(Ordering::SeqCst);
        w.save(store).unwrap();
        encoded.load(Ordering::SeqCst) - before
    };
    assert_eq!(count(&w, &mut store), 10);
    store.writes.clear();
    assert_eq!(count(&w, &mut store), 0);
    assert!(!store.writes.iter().any(|d| d.starts_with("pg--")));
    set(&mut w, 5, 99);
    assert_eq!(count(&w, &mut store), 1);
    // 删空一页，再在同一页键重建。
    for id in 8..12 {
        set(&mut w, id, 0);
    }
    assert_eq!(count(&w, &mut store), 0);
    assert!(!store.data.contains_key(PAGE_2));
    set(&mut w, 9, 7);
    assert_eq!(count(&w, &mut store), 1);

    let want = values(&w);
    let mut loaded = world(&encoded);
    loaded.load(&mut store).unwrap();
    assert_eq!(values(&loaded), want);
    assert_eq!(count(&loaded, &mut store), 0);
    set(&mut loaded, 1, 100);
    assert_eq!(count(&loaded, &mut store), 1);
}

#[test]
fn abandoned_group_is_rewritten_next_time() {
    let encoded = Arc::new(AtomicUsize::new(0));
    let mut w = world(&encoded);
    let mut store = Gens::default();
    set(&mut w, 1, 1);
    w.save(&mut store).unwrap();
    set(&mut w, 1, 2);
    let opened = store.begin_group();
    w.save(&mut store).unwrap();
    store.end_group(opened, false).unwrap();
    w.save(&mut store).unwrap();
    let mut loaded = world(&encoded);
    loaded.load(&mut store).unwrap();
    assert_eq!(values(&loaded), vec![(1, 2)]);
}

#[test]
fn missing_or_swapped_page_refuses_to_load() {
    let encoded = Arc::new(AtomicUsize::new(0));
    let mut w = world(&encoded);
    let mut store = Gens::default();
    set(&mut w, 8, 1);
    set(&mut w, 0, 1);
    w.save(&mut store).unwrap();
    let page = store.data[PAGE_2].clone();
    for damaged in [
        None,
        Some(store.data["pg--base-records--0000000000000000"].clone()),
    ] {
        match damaged {
            Some(other) => store.data.insert(PAGE_2.into(), other),
            None => store.data.remove(PAGE_2),
        };
        assert!(world(&encoded).load(&mut store).is_err());
    }
    store.data.insert(PAGE_2.into(), page);
    world(&encoded).load(&mut store).unwrap();
}

#[test]
fn disabled_paged_system_keeps_its_pages_until_enabled_again() {
    let encoded = Arc::new(AtomicUsize::new(0));
    let mut w = world(&encoded);
    let mut store = Gens::default();
    for id in 0..12 {
        set(&mut w, id, id + 1);
    }
    w.save(&mut store).unwrap();
    let want = values(&w);
    let before = store.data.clone();
    let mut off = bare_world();
    assert_eq!(off.load(&mut store).unwrap().kept_domains, ["base:records"]);
    off.save(&mut store).unwrap();
    for (name, bytes) in before.iter().filter(|(n, _)| n.contains("records")) {
        assert_eq!(store.data.get(name), Some(bytes), "{name}");
    }
    let mut back = world(&encoded);
    back.load(&mut store).unwrap();
    assert_eq!(values(&back), want);
}
