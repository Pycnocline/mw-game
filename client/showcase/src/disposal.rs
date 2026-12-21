//! 弃物槽展示区。只放置方块，销毁须由玩家亲自确认。
use crate::{
    ctx::{goto, put, revive, settle},
    ZoneReport,
};
use mw_play::VoxelGame;
use mw_world::{BlockPos, BlockRegistry};

const SINK: BlockPos = BlockPos::new(425, 65, 0);
const BIN: BlockPos = BlockPos::new(410, 65, 0);

/// 在空中悬停时也能从正上方使用。
pub fn build(game: &mut VoxelGame) -> Result<ZoneReport, String> {
    revive(game);
    goto(game, BIN)?;
    let id = game
        .registry()
        .lookup("base:disposal_bin")
        .ok_or("缺少弃物槽")?;
    put(game, BIN, id)?;
    settle(game, 4);
    if !game.is_disposal(BIN) || game.chest_at(BIN).is_some() {
        return Err("弃物槽不能作为普通箱子使用".into());
    }
    Ok(ZoneReport {
        id: "disposal_bin".into(),
        center: [BIN.x, BIN.y, BIN.z],
        title: "弃物槽".into(),
        lines: vec!["手持一堆物品右键，确认销毁后可在 60 游戏秒内再次右键取回。".into()],
    })
}

/// 弃液区以带回空桶和取回时扣空桶展示交换规则。
pub fn sink(game: &mut VoxelGame) -> Result<ZoneReport, String> {
    revive(game);
    goto(game, SINK)?;
    let id = game
        .registry()
        .lookup("base:disposal_sink")
        .ok_or("缺少弃液槽")?;
    put(game, SINK, id)?;
    settle(game, 4);
    if !game.is_sink(SINK) || game.chest_at(SINK).is_some() {
        return Err("弃液槽不能作为普通箱子使用".into());
    }
    Ok(ZoneReport {
        id: "disposal_sink".into(),
        center: [SINK.x, SINK.y, SINK.z],
        title: "弃液槽".into(),
        lines: vec!["用水桶或熔岩桶确认倒入一桶，再用空桶取回，观察净销毁量。".into()],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_items::{ItemStack, PlayerInv};
    use mw_play::{
        disposal::{confirm_bin, confirm_sink, RECOVER_BIN, RECOVER_SINK},
        Action, ContainerOp, Mode, Survival, WorldProfile,
    };
    use mw_stream::StreamConfig;
    use mw_worldgen::FLAT_PRESET;
    use std::path::Path;

    fn open(dir: &Path) -> VoxelGame {
        let cfg = StreamConfig {
            radius_h: 1,
            radius_v: 1,
            threads: 1,
            ..Default::default()
        };
        let mut g = VoxelGame::open_with_preset(
            &Default::default(),
            Some(dir.to_owned()),
            3,
            cfg,
            WorldProfile::stable(),
            Default::default(),
            FLAT_PRESET,
        )
        .unwrap();
        crate::ctx::hover(&mut g);
        g
    }
    fn run(g: &mut VoxelGame, s: &mut Survival<'_>, pos: BlockPos, op: ContainerOp) {
        let action = Action::Container {
            pos: [pos.x, pos.y, pos.z],
            op,
        };
        g.queue_action(action);
        g.frame_with(&Default::default(), 1. / 30., s);
        g.take_action_results()
            .into_iter()
            .find(|a| a.action == action)
            .unwrap()
            .outcome
            .unwrap();
    }

    #[test]
    fn bin_recover_after_save() {
        let dir = std::env::temp_dir().join(format!("mw-bin-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let mut g = open(&dir);
        build(&mut g).unwrap();
        let items = g.shared_catalog().0;
        let item = ItemStack::new(items.id("dirt").unwrap(), 5);
        let mut inv = PlayerInv::new();
        inv.inv.set(0, Some(item));
        let op = confirm_bin(&items, &inv).unwrap();
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        run(&mut g, &mut s, BIN, op);
        assert!(s.inv.held().is_none());
        assert_eq!(g.disposal_summary(BIN).stacks, 1);
        g.save().unwrap();
        drop(g);
        let mut g = open(&dir);
        goto(&mut g, BIN).unwrap();
        assert_eq!(g.disposal_summary(BIN).stacks, 1);
        run(&mut g, &mut s, BIN, RECOVER_BIN);
        assert_eq!(s.inv.held(), Some(item));
        assert_eq!(g.disposal_summary(BIN).stacks, 0);
        g.save().unwrap();
        drop(g);
        let mut g = open(&dir);
        goto(&mut g, BIN).unwrap();
        assert_eq!(g.disposal_summary(BIN).stacks, 0);
        drop(g);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn sink_recover_after_save() {
        let dir = std::env::temp_dir().join(format!("mw-sink-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let mut g = open(&dir);
        sink(&mut g).unwrap();
        let items = g.shared_catalog().0;
        let item = ItemStack::new(items.id("bucket_water").unwrap(), 1);
        let mut inv = PlayerInv::new();
        inv.inv.set(0, Some(item));
        let op = confirm_sink(&items, &inv).unwrap();
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        run(&mut g, &mut s, SINK, op);
        assert_eq!(s.inv.held().unwrap().item, items.id("bucket").unwrap());
        assert_eq!(g.disposal_summary(SINK).lost, [1000, 0]);
        g.save().unwrap();
        drop(g);
        let mut g = open(&dir);
        goto(&mut g, SINK).unwrap();
        assert_eq!(g.disposal_summary(SINK).lost, [1000, 0]);
        run(&mut g, &mut s, SINK, RECOVER_SINK);
        assert_eq!(s.inv.held(), Some(item));
        assert_eq!(g.disposal_summary(SINK).lost, [0, 0]);
        drop(g);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
