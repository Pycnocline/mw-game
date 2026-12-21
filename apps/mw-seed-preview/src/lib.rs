//! Seed previewer for the browser. Compiles to WebAssembly (`wasm32-unknown-unknown`)
//! and returns top-down map tiles for a world seed, in the same byte format the
//! gateway serves (`mw-maptile`), so the page decodes both with one code path.
//!
//! Nothing here touches files, threads or the network. The host calls
//! [`mwp_tile`], then reads [`mwp_out_len`] bytes at [`mwp_out_ptr`], valid until
//! the next call.
#![warn(missing_docs)]

mod preview;

use preview::Preview;
use std::cell::RefCell;

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

#[derive(Default)]
struct State {
    preview: Option<(i64, Preview)>,
    out: Vec<u8>,
}

/// Builds the level-0 tile `(tx, tz)` of the world with seed `seed_hi:seed_lo`.
/// Returns 0 on success, 1 if the tile coordinates are out of range.
#[no_mangle]
pub extern "C" fn mwp_tile(seed_lo: u32, seed_hi: u32, tx: i32, tz: i32) -> u32 {
    let seed = (i64::from(seed_hi) << 32) | i64::from(seed_lo);
    if tx.unsigned_abs() > 1 << 16 || tz.unsigned_abs() > 1 << 16 {
        return 1;
    }
    STATE.with_borrow_mut(|s| {
        if s.preview.as_ref().is_none_or(|(old, _)| *old != seed) {
            s.preview = Some((seed, Preview::new(seed)));
        }
        let bytes = s
            .preview
            .as_mut()
            .expect("just set")
            .1
            .tile(tx, tz)
            .encode();
        s.out = bytes;
    });
    0
}

/// Start of the last result.
#[no_mangle]
pub extern "C" fn mwp_out_ptr() -> *const u8 {
    STATE.with_borrow(|s| s.out.as_ptr())
}

/// Length of the last result in bytes.
#[no_mangle]
pub extern "C" fn mwp_out_len() -> usize {
    STATE.with_borrow(|s| s.out.len())
}

/// Chunks generated for the current seed so far, for timing reports.
#[no_mangle]
pub extern "C" fn mwp_chunks_generated() -> u32 {
    STATE.with_borrow(|s| s.preview.as_ref().map_or(0, |(_, p)| p.generated()))
}
