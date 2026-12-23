//! 区块写时复制（COW）单元测试：验证克隆共享逐格数据、写入与收拢互不污染。

use super::*;

fn layered_chunk() -> Chunk {
    let mut c = Chunk::default();
    for y in 0..8u8 {
        for z in 0..16u8 {
            for x in 0..16u8 {
                c.set(LocalPos::new(x, y, z), BlockId(1));
            }
        }
    }
    c
}

#[test]
fn clone_shares_cells_until_mutated() {
    let orig = layered_chunk();
    let mut copy = orig.clone();
    assert!(orig.shares_cells_with(&copy));
    assert_eq!(orig, copy);

    // 写入已有调色板项（不触发升位宽），确保直接走到 `Arc::make_mut` 分支。
    let rev = orig.revision();
    let p_same_palette = LocalPos::new(3, 9, 4);
    assert_eq!(copy.set(p_same_palette, BlockId(1)), AIR);
    assert!(!orig.shares_cells_with(&copy));
    assert_eq!(orig.revision(), rev);
    assert_eq!(orig.get(p_same_palette), AIR);
    assert_eq!(copy.get(p_same_palette), BlockId(1));
    assert_ne!(orig, copy);

    // 再次克隆后写入新调色板项（触发升位宽），同样隔离。
    let mut copy2 = orig.clone();
    assert!(orig.shares_cells_with(&copy2));
    let p_upgrade = LocalPos::new(2, 10, 5);
    assert_eq!(copy2.set(p_upgrade, BlockId(2)), AIR);
    assert!(!orig.shares_cells_with(&copy2));
    assert_eq!(orig.revision(), rev);
    assert_eq!(orig.get(p_upgrade), AIR);
    assert_eq!(copy2.get(p_upgrade), BlockId(2));
}

#[test]
fn condense_and_write_on_shared_chunk_do_not_affect_other() {
    let orig = layered_chunk();
    let mut copy = orig.clone();
    assert!(orig.shares_cells_with(&copy));
    assert!(copy.condense());
    assert!(copy.is_condensed());
    assert!(!orig.is_condensed());
    assert!(!orig.shares_cells_with(&copy));
    assert_eq!(orig, copy);

    // 已收拢且共享的区块写入时展开，不污染原收拢区块。
    let mut condensed_copy = copy.clone();
    assert!(copy.shares_cells_with(&condensed_copy));
    assert!(condensed_copy.is_condensed());
    let p = LocalPos::new(1, 9, 2);
    assert_eq!(condensed_copy.set(p, BlockId(1)), AIR);
    assert!(!copy.shares_cells_with(&condensed_copy));
    assert!(copy.is_condensed());
    assert!(!condensed_copy.is_condensed());
    assert_eq!(copy.get(p), AIR);
    assert_eq!(condensed_copy.get(p), BlockId(1));
}
