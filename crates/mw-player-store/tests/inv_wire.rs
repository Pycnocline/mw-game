//! 公开的单套背包编码：往返、跨物品表重排、拒绝坏输入。

use mw_items::{ItemRegistry, ItemStack, PlayerInv};
use mw_player_store::{decode_inv, encode_inv, MAX_INV_BYTES};

fn items(reverse: bool) -> ItemRegistry {
    let mut defs = [
        r#"{"key":"stone","name":"石","category":"material"}"#,
        r#"{"key":"dirt","name":"土","category":"material"}"#,
    ];
    if reverse {
        defs.reverse();
    }
    ItemRegistry::from_json(&format!(r#"{{"items":[{}]}}"#, defs.join(","))).unwrap()
}

fn stack(reg: &ItemRegistry, key: &str, count: u32) -> ItemStack {
    ItemStack::new(reg.id(key).unwrap(), count)
}

#[test]
fn round_trips_across_reordered_registries() {
    let (a, b) = (items(false), items(true));
    let mut inv = PlayerInv::new();
    inv.inv.set(0, Some(stack(&a, "stone", 7)));
    inv.inv.set(3, Some(stack(&a, "dirt", 2)));
    inv.select(3);
    let bytes = encode_inv(&a, &inv).unwrap();
    let back = decode_inv(&b, &bytes).unwrap();
    assert_eq!(back.selected, 3);
    assert_eq!(back.inv.get(0), Some(stack(&b, "stone", 7)));
    assert_eq!(back.inv.get(3), Some(stack(&b, "dirt", 2)));
    // 回写后与原编码逐字节一致。
    assert_eq!(encode_inv(&b, &back).unwrap(), bytes);
}

#[test]
fn rejects_truncated_trailing_unknown_and_oversized_input() {
    let reg = items(false);
    let mut inv = PlayerInv::new();
    inv.inv.set(0, Some(stack(&reg, "stone", 1)));
    let bytes = encode_inv(&reg, &inv).unwrap();
    assert!(decode_inv(&reg, &bytes[..bytes.len() - 1]).is_err());
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(decode_inv(&reg, &extra).is_err());
    let other =
        ItemRegistry::from_json(r#"{"items":[{"key":"gold","name":"金","category":"material"}]}"#)
            .unwrap();
    assert!(decode_inv(&other, &bytes).is_err());
    assert!(decode_inv(&reg, &vec![0; MAX_INV_BYTES + 1]).is_err());
}

#[test]
fn filled_grid_rides_as_a_tail_and_empty_grid_adds_no_bytes() {
    let (a, b) = (items(false), items(true));
    let mut inv = PlayerInv::new();
    inv.inv.set(0, Some(stack(&a, "stone", 7)));
    let plain = encode_inv(&a, &inv).unwrap();
    inv.grid.set(4, Some(stack(&a, "dirt", 3)));
    let with_grid = encode_inv(&a, &inv).unwrap();
    // 尾巴：u32 格数 9，随后 9 个物品堆；空格是 4 字节的空键长度，dirt 堆是键长 4 + 键 4 + 件数 4 + 附加项数 4。
    let tail = with_grid.len() - plain.len();
    assert_eq!(tail, 4 + 8 * 4 + (4 + 4 + 4 + 4));
    assert_eq!(&with_grid[..plain.len()], &plain[..]);
    let back = decode_inv(&b, &with_grid).unwrap();
    assert_eq!(back.grid.get(4), Some(stack(&b, "dirt", 3)));
    assert_eq!(back.inv.get(0), Some(stack(&b, "stone", 7)));
    assert!(decode_inv(&a, &with_grid[..with_grid.len() - 1]).is_err());
    assert!(decode_inv(&a, &plain)
        .unwrap()
        .grid
        .slots()
        .iter()
        .all(Option::is_none));
}
