use mw_vault::media::{Medium, Store};
use mw_vault_site::{decode_disk, encode_disk};

fn name(k: u32) -> Option<String> {
    (k < 100).then(|| format!("thing{k}"))
}

fn key(n: &str) -> Option<u32> {
    n.strip_prefix("thing")?.parse().ok()
}

#[test]
fn a_disk_round_trips_with_its_contents_and_settings() {
    let mut d = Store::disk(Medium::Item, 3).unwrap().with_priority(-2);
    d.insert(5, 1234);
    d.insert(9, 7);
    let bytes = encode_disk(&d, &name);
    let (back, dropped) = decode_disk(&bytes, &key).unwrap();
    assert_eq!(dropped, 0);
    assert_eq!((back.count(5), back.count(9)), (1234, 7));
    assert_eq!((back.priority, back.limits), (-2, d.limits));
}

#[test]
fn unknown_names_are_dropped_and_counted_and_garbage_is_an_error() {
    let mut d = Store::disk(Medium::Item, 1).unwrap();
    d.insert(5, 10);
    let bytes = encode_disk(&d, &name);
    let none = |_: &str| None;
    let (back, dropped) = decode_disk(&bytes, &none).unwrap();
    assert_eq!((back.used(), dropped), (0, 1));
    assert!(decode_disk(&bytes[..3], &key).is_err());
    assert!(decode_disk(&[], &key).is_err());
}

#[test]
fn fluid_keys_are_stored_as_numbers_not_item_names() {
    let mut d = Store::disk(Medium::Fluid, 1).unwrap();
    d.insert(7, 1_234);
    // 液体编号不经过物品名互查，查不到名字也不丢。
    let bytes = encode_disk(&d, &|_| None);
    let (back, dropped) = decode_disk(&bytes, &|_| None).unwrap();
    assert_eq!((back.count(7), dropped), (1_234, 0));
}

#[test]
fn destroy_overflow_survives_a_reload_and_is_off_when_the_item_is_gone() {
    let mut d = Store::disk(Medium::Item, 1).unwrap().with_whitelist([5]);
    d.insert(5, 10);
    d.void_overflow = true;
    let bytes = encode_disk(&d, &name);
    let (back, _) = decode_disk(&bytes, &key).unwrap();
    assert!(back.void_overflow && !back.read_only);
    assert_eq!(back.count(5), 10);
    let (gone, _) = decode_disk(&bytes, &|_| None).unwrap();
    assert!(!gone.void_overflow);
}

#[test]
fn saved_contents_survive_reload_even_when_they_would_not_be_accepted_now() {
    let mut full = Store::disk(Medium::Item, 1).unwrap();
    full.insert(5, 100);
    let mut shrunk = full.clone();
    shrunk.limits.total = 40;
    let mut read_only = full.clone();
    read_only.read_only = true;
    let relisted = full.clone().with_whitelist([9]);
    for disk in [shrunk, read_only, relisted] {
        let (back, _) = decode_disk(&encode_disk(&disk, &name), &key).unwrap();
        assert_eq!((back.count(5), back.used()), (100, 100), "{disk:?}");
    }
}
