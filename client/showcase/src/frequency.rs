//! 展示两个同频箱与一个可取出的随身袋。建档和读回都走窗口命令。

use crate::ctx::{goto, put, revive, settle};
use crate::ZoneReport;
use mw_items::{ItemStack, PlayerInv};
use mw_play::{Mode, Survival, VoxelGame, POUCH};
use mw_world::{BlockPos, BlockRegistry};

const A: BlockPos = BlockPos::new(416, 65, 32);
const B: BlockPos = BlockPos::new(428, 65, 32);
const KIT: BlockPos = BlockPos::new(426, 65, 32);
const AWAY: BlockPos = BlockPos::new(422, 65, 32);

fn exercise(game: &mut VoxelGame, build: bool) -> Result<String, String> {
    revive(game);
    let (items, _) = game.shared_catalog();
    let id = |name| items.id(name).ok_or_else(|| format!("缺少物品 {name}"));
    let mut inv = PlayerInv::new();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let ore = id("copper_ore")?;
    if build {
        for (at, name) in [(A, "freq_chest"), (B, "freq_chest"), (KIT, "chest")] {
            goto(game, at)?;
            let block = game
                .registry()
                .lookup(&format!("base:{name}"))
                .ok_or("无同频展示方块")?;
            put(game, at, block)?;
            settle(game, 2);
            if at != KIT {
                game.configure_held(&mut s, at, "freq:pair:314")?;
            }
        }
        s.inv.inv.set(0, Some(ItemStack::new(id("freq_pouch")?, 1)));
        s.inv.inv.set(1, Some(ItemStack::new(ore, 12)));
        goto(game, A)?;
        game.configure_held(&mut s, A, "freq:put:314:copper_ore:12")?;
        game.configure_held(&mut s, POUCH, "freq:tune:314")?;
    } else {
        goto(game, KIT)?;
        let kit = game.chest_at(KIT).ok_or("同频袋工具箱丢失")?;
        let mut chest = kit.write().map_err(|_| "工具箱占用")?;
        let pouch = chest.slots()[0].ok_or("展示袋丢失")?;
        chest.set_slot(0, None);
        s.inv.inv.set(0, Some(pouch));
    }
    goto(game, AWAY)?;
    let view = |game: &VoxelGame, inv: &PlayerInv, pos| {
        game.frequency_window(pos, &items, inv.held())
            .ok_or("缺少同频窗口")
    };
    let before = view(game, s.inv, POUCH)?;
    let charge = if build { 16 } else { 15 };
    let mut ok = before.code == 314 && before.charge == Some(charge) && before.stock.is_none();
    game.configure_held(&mut s, POUCH, "freq:open:314")?;
    game.configure_held(&mut s, POUCH, "freq:take:314:copper_ore:4")?;
    let opened = view(game, s.inv, POUCH)?;
    ok &= opened.charge == Some(charge - 1) && s.inv.inv.count(ore) == 4;
    for at in [A, B, POUCH] {
        ok &= view(game, s.inv, at)?.stock == Some(vec![("copper_ore".into(), 8)]);
    }
    game.configure_held(&mut s, POUCH, "freq:put:314:copper_ore:4")?;
    game.configure_held(&mut s, POUCH, "freq:close:314")?;
    ok &= s.inv.inv.count(ore) == 0
        && view(game, s.inv, B)?.stock == Some(vec![("copper_ore".into(), 12)]);
    let kit = game.chest_at(KIT).ok_or("找不到工具箱")?;
    kit.write()
        .map_err(|_| "工具箱占用")?
        .set_slot(0, s.inv.inv.take_from(0, 1));
    Ok(format!(
        "{} {}频码 314，袋取 4 件后两箱各显示 8 件，放回后共 12 件，剩余电荷 {}",
        if ok { "ok" } else { "FAIL" },
        if build { "" } else { "读档后" },
        charge - 1
    ))
}

/// 生成同频箱、工具箱和已设码的随身袋。
pub fn build(game: &mut VoxelGame) -> Result<ZoneReport, String> {
    Ok(ZoneReport {
        id: "frequency".into(),
        center: [AWAY.x, AWAY.y, AWAY.z],
        title: "同频箱：从中间的普通箱取出同频袋，手持右键开袋，与两端的 314 号箱共享库存".into(),
        lines: vec![exercise(game, true)?],
    })
}

/// 从普通箱取回带频码与电荷的同一只袋，再远程存取一次。
pub fn verify(game: &mut VoxelGame) -> Result<String, String> {
    exercise(game, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_play::{PackConfig, WorldProfile};
    use mw_scene::voxel::models::Models;
    use mw_stream::StreamConfig;

    #[test]
    fn frequency_zone_survives_a_world_reload() {
        let dir = std::env::temp_dir().join(format!("mw-showcase-freq-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let open = || {
            let cfg = StreamConfig {
                radius_h: 2,
                radius_v: 1,
                threads: 2,
                ..Default::default()
            };
            let mut g = VoxelGame::open_with_preset(
                &Models::default(),
                Some(dir.clone()),
                1,
                cfg,
                WorldProfile::stable(),
                PackConfig::default(),
                mw_worldgen::FLAT_PRESET,
            )
            .unwrap();
            crate::ctx::hover(&mut g);
            g
        };
        let mut g = open();
        assert!(!build(&mut g).unwrap().failed());
        g.save().unwrap();
        drop(g);
        let mut g = open();
        assert!(verify(&mut g).unwrap().starts_with("ok"));
        drop(g);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
