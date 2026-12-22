//! 内容声明份数变多时，登记的分配量应当大致按比例增长。用分配量而不是耗时判断，不受机器快慢影响。

use mw_items::Catalog;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

static BYTES: AtomicU64 = AtomicU64::new(0);

struct Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        BYTES.fetch_add(layout.size() as u64, Relaxed);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

fn declarations(count: usize) -> Vec<(String, String)> {
    (0..count)
        .map(|d| {
            let items: Vec<String> = (0..20)
                .map(|i| format!(r#"{{"key":"k{d}_{i}","name":"n","category":"material"}}"#))
                .collect();
            let recipe =
                format!(r#"{{"id":"r{d}","output":{{"item":"k{d}_0"}},"shapeless":["k{d}_1"]}}"#);
            (
                format!(r#"{{"items":[{}]}}"#, items.join(",")),
                format!(r#"{{"recipes":[{recipe}]}}"#),
            )
        })
        .collect()
}

fn cost(count: usize) -> u64 {
    let declarations = declarations(count);
    let before = BYTES.load(Relaxed);
    let mut catalog = Catalog::default();
    for (items, recipes) in &declarations {
        catalog.append(items, recipes).unwrap();
    }
    catalog.build().unwrap();
    BYTES.load(Relaxed) - before
}

#[test]
fn registering_many_declarations_stays_linear() {
    let (small, large) = (cost(100), cost(400));
    assert!(
        large < small * 8,
        "份数四倍，分配量从 {small} 到 {large} 字节，超过八倍：登记里有重扫全表的步骤"
    );
}

#[test]
fn recipes_cannot_refer_to_items_appended_later() {
    let mut catalog = Catalog::default();
    catalog
        .append(
            r#"{"items":[{"key":"a","name":"n","category":"material"}]}"#,
            r#"{"recipes":[{"id":"r","output":{"item":"a"},"shapeless":["later"]}]}"#,
        )
        .unwrap();
    assert!(catalog.items_so_far().is_err());
}
