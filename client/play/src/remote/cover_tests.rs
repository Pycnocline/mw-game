//! 联机手持面件右键：认出宿主，别的格不接。

use super::tests::remote;
use crate::survival::{Mode, Survival};
use glam::IVec3;
use mw_items::{ItemStack, PlayerInv};
use mw_player::{Hit, UseAction};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos};

#[test]
fn holding_a_cover_targets_the_clicked_face_of_a_remote_host() {
    let mut game = remote();
    let chest = game.registry.lookup("base:chest").unwrap();
    let stone = game.registry.lookup("base:stone").unwrap();
    let (at, plain) = (BlockPos::new(4, 3, 3), BlockPos::new(6, 3, 3));
    let mut chunk = Chunk::default();
    chunk.set(at.local(), chest);
    chunk.set(plain.local(), stone);
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), chunk);
    let items = game.dim.simulation.state().base.items.clone();
    let cover = items.id("cover_push_t1").unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv.set(0, Some(ItemStack::new(cover, 1)));
    inv.select(0);
    let survival = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let mut click = |p: BlockPos| {
        let cell = IVec3::new(p.x, p.y, p.z);
        let hit = Hit {
            cell,
            normal: IVec3::X,
            distance: 2.0,
        };
        game.pick_cover(Some(UseAction::Use(cell)), Some(hit), Some(&survival))
    };
    let target = click(at).unwrap();
    assert_eq!((target.pos, target.face), (at, 0));
    assert_eq!(target.item, "cover_push_t1");
    assert_eq!(click(plain), None);
}
