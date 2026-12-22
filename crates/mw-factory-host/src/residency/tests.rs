use super::*;

fn root() -> Vec<u8> {
    Writer::new().u8(VERSION).u64(77).finish()
}

fn decode(root: &[u8], pages: &[&[u8]]) -> Result<Index, String> {
    Index::decode(root, pages.iter().copied())
}

#[test]
fn rejects_future_version_invalid_kind_repeated_cells_and_truncation() {
    let p = BlockPos::new(-16, 65, 0);
    let panel = Writer::new().pos(p).u8(PANEL).u64(1 << 63).finish();
    let index = decode(&root(), &[&panel]).unwrap();
    assert_eq!(index.at, 77);
    assert_eq!(index.shades, [(p, 1 << 63)]);
    for n in 1..panel.len() {
        assert!(decode(&root(), &[&panel[..n]]).is_err());
    }
    for n in 0..root().len() {
        assert!(decode(&root()[..n], &[]).is_err());
    }
    assert!(decode(&[root(), vec![1]].concat(), &[]).is_err());
    let future = Writer::new().u8(VERSION + 1).u64(77).finish();
    assert!(decode(&future, &[]).is_err());
    let unknown = Writer::new().pos(p).u8(4).finish();
    assert!(decode(&root(), &[&unknown]).is_err());
    let device = Writer::new().pos(p).u8(DEVICE).finish();
    assert!(decode(&root(), &[&device, &panel]).is_err());
}

#[test]
fn keeps_attachment_order_and_sorts_wires() {
    let at = |x| BlockPos::new(x, 65, 0);
    let one = |x, kind| Writer::new().pos(at(x)).u8(kind).finish();
    let (late, early) = (one(9, DEVICE), one(3, DEVICE));
    let (far, near) = (one(40, WIRE), one(-40, WIRE));
    let index = decode(&root(), &[&late, &early, &far, &near]).unwrap();
    assert_eq!(index.positions, [at(9), at(3), at(-40), at(40)]);
    assert!(decode(&root(), &[&far, &late]).is_err());
}

#[test]
fn page_keys_of_the_three_kinds_never_meet() {
    // 空间页键最高只用到第 62 位，和电缆标记不重叠。
    assert_eq!(page_of(BlockPos::new(-1, -1, -1)) & WIRE_PAGES, 0);
    assert_eq!((u64::from(u32::MAX) / RUN) & (POWER_PAGES | WIRE_PAGES), 0);
}
