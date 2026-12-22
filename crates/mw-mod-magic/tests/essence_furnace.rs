//! 析谐炉：放原料、通电逐件析出谐质、罐满不扣料、存档往返。

use mw_mod_magic::{EssenceFurnace, FurnaceView, FURNACE_ID};
use mw_runtime::sites::power_link::Powered;
use mw_runtime::sites::Site;

fn run(f: &mut EssenceFurnace, from: u64, to: u64) -> FurnaceView {
    f.advance(from, to, 0);
    f.view()
}

fn edit(f: &mut EssenceFurnace, op: &str, args: &[&str]) -> Vec<u8> {
    f.edit(op, args).unwrap()
}

#[test]
fn dissolves_one_item_per_four_seconds_when_powered() {
    assert_eq!(<EssenceFurnace as Site>::ID, FURNACE_ID);
    let mut f = EssenceFurnace::place(&[]).unwrap();
    edit(&mut f, "store", &["coal", "3"]);
    let v = run(&mut f, 0, 10_000);
    assert_eq!(
        (v.demand_per_s(), v.powered(), v.left_ms),
        (10, false, Some(4000))
    );

    edit(&mut f, "power", &["1"]);
    let v = run(&mut f, 10_000, 19_000);
    assert_eq!(v.tanks[mw_magic::Essence::Heat], 12);
    assert_eq!(v.tanks[mw_magic::Essence::Ash], 4);
    assert_eq!(v.left_ms, Some(3000));
    assert_eq!(edit(&mut f, "drain", &["heat", "5"]), b"heat=5");

    // 同样的时间分多段走，结果一致。
    let mut back = EssenceFurnace::decode(&f.encode()).unwrap();
    assert_eq!(back, f);
    for t in 19_000..22_000 {
        back.advance(t, t + 1, 0);
    }
    f.advance(19_000, 22_000, 0);
    assert_eq!(back, f);
    let v = f.view();
    assert_eq!((v.left_ms, v.powered), (None, false));
}

#[test]
fn full_tank_takes_nothing_and_resumes_after_draining() {
    let mut f = EssenceFurnace::place(&[]).unwrap();
    edit(&mut f, "store", &["coal", "12"]);
    edit(&mut f, "power", &["1"]);
    let v = run(&mut f, 0, 100_000);
    // 炽 6 一件，第 11 件要放第 61–66 格，只剩 4 格。
    assert_eq!(v.tanks[mw_magic::Essence::Heat], 60);
    assert_eq!(v.input, Some(("coal".to_owned(), 2)));
    assert_eq!(v.waiting, Some((mw_magic::Essence::Heat, 2)));
    edit(&mut f, "drain", &["heat", "60"]);
    assert_eq!(f.view().input, Some(("coal".to_owned(), 1)));
    assert!(f.view().left_ms.is_some());
}

#[test]
fn refuses_unknown_items_and_mixed_batches() {
    let mut f = EssenceFurnace::place(&[]).unwrap();
    assert!(f.edit("store", &["circuit", "1"]).is_err());
    edit(&mut f, "store", &["stone", "2"]);
    assert!(f.edit("store", &["coal", "1"]).is_err());
    assert!(f.edit("store", &["stone", "64"]).is_err());
}
