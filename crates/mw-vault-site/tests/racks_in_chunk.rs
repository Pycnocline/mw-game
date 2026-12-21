//! 按区块查盘架位置，与逐个过滤全部盘架的结果比对。

use mw_vault::media::{disk_limits, Medium, Store};
use mw_vault_site::Racks;
use mw_world::{BlockPos, ChunkPos};

#[test]
fn positions_in_a_chunk_match_filtering_every_rack() {
    let disk = Store::new(Medium::Item, disk_limits(Medium::Item, 1).unwrap());
    // 0 稀疏散布，1 沿 z 排成长线，2 填满原点附近的区块。
    for layout in 0..3 {
        let mut racks = Racks::new();
        let mut put = |x, y, z| {
            racks
                .insert(BlockPos::new(x, y, z), 0, disk.clone())
                .unwrap()
        };
        match layout {
            0 => (0..600).for_each(|i| put(i * 37 % 71 - 35, i * 53 % 67 - 33, i * 29 % 73 - 36)),
            1 => (-300..300).for_each(|z| (0..3).for_each(|y| put(-1, y * 15, z))),
            _ => (0..16 * 16 * 16).for_each(|i| put(i & 15, (i >> 4) & 15, i >> 8)),
        }
        let all = racks.positions();
        for x in -3..3 {
            for y in -3..3 {
                for z in -20..20 {
                    let chunk = ChunkPos::new(x, y, z);
                    let want: Vec<_> = all.iter().copied().filter(|p| p.chunk() == chunk).collect();
                    let got: Vec<_> = racks.positions_in(chunk).collect();
                    assert_eq!(got, want, "{layout} {chunk:?}");
                }
            }
        }
    }
}
