//! 只测预热后的准入、窗口替换和回放。调用方已准备好回复体。
use mw_session::{Admit, Digest, LedgerConfig, OpId, OpTable, PlayerId, ReceiptLedger};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;

thread_local! {
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
}

struct Count;

#[global_allocator]
static GLOBAL: Count = Count;

// SAFETY: pass layouts and pointers unchanged to the same allocator. Counting
// uses a const, destructor-free thread-local cell and cannot allocate.
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.with(|n| n.set(n.get().wrapping_add(1)));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[test]
fn steady_windows_only_allocate_the_new_receipt_and_replay_allocates_nothing() {
    const STEPS: u64 = 8192;
    let ledger = ReceiptLedger::new(LedgerConfig::default());
    let p = PlayerId(1);
    let body: Arc<[u8]> = Arc::from(vec![7; 8192]);
    for shared in [true, false] {
        let mut table = OpTable::with_ledger(if shared { 16 } else { 128 }, ledger.clone(), 0);
        let mut submit = |n| {
            assert_eq!(table.admit(p, OpId(n), Digest(n)), Admit::New);
            if shared {
                table
                    .commit_shared(p, OpId(n), Vec::new(), body.clone())
                    .unwrap();
            } else {
                table.commit(p, OpId(n), Vec::new()).unwrap();
            }
        };
        for n in 1..=STEPS {
            submit(n);
        }
        let start = ALLOCS.with(Cell::get);
        for n in STEPS + 1..=2 * STEPS {
            submit(n);
        }
        let end = ALLOCS.with(Cell::get);
        for i in 0..STEPS {
            let n = 2 * STEPS - i % 16;
            assert!(matches!(
                table.admit(p, OpId(n), Digest(n)),
                Admit::Replay(_)
            ));
        }
        let replay = ALLOCS.with(Cell::get) - end;
        eprintln!("shared={shared} new={} replay={replay}", end - start);
        assert!(end - start <= STEPS as usize);
        assert_eq!(replay, 0);
    }
}
