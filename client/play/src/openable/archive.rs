//! 遗迹档案柜与遗迹罗盘在单机里的接线。挑矿床与方位的规则在 `mw-ruins`。
//!
//! 联机局本机没有世界种子，这里不处理，由服务端读给本人（`network` 的 `ruin_sense`）。

use crate::game::VoxelGame;
use crate::host::Host;
use crate::i18n::{item_def_name, tr, tr_args};
use crate::survival::Survival;
use mw_ruins::{home_archive_at, home_archive_marks, home_compass, ARCHIVE_BLOCK};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, Registry};
use mw_worldgen::terrain::LayeredTerrain;
use mw_worldgen::versioning::DEFAULT_PRESET;
use mw_worldgen::{Palette, WorldGen};

const COMPASS: &str = "ruin_compass";
/// 罗盘方位 0..8（0 正东，逆时针）对应的文字键。
const DIRECTIONS: [&str; 8] = [
    "play.combat.dir_e",
    "play.combat.dir_ne",
    "play.combat.dir_n",
    "play.combat.dir_nw",
    "play.combat.dir_w",
    "play.combat.dir_sw",
    "play.combat.dir_s",
    "play.combat.dir_se",
];

impl VoxelGame {
    /// 只有本机主世界的默认地形里有遗迹。
    fn has_home_ruins(&self) -> bool {
        matches!(self.dim.simulation, Host::Local(_))
            && self.generator().1 == DEFAULT_PRESET
            && self.active_dimension().is_main()
    }

    /// 取走本帧从档案柜里读到的地图标记：（名称，位置）。
    pub fn take_archive_marks(&mut self) -> Vec<(String, [i32; 3])> {
        std::mem::take(&mut self.utility.archive_marks)
    }

    fn ore_name(&self, block: BlockId) -> String {
        match self.bindings().item_of(block) {
            Some(item) => item_def_name(self.dim.simulation.state().base.items.get(item)),
            None => self
                .registry()
                .def(block)
                .map_or_else(String::new, |d| d.name.clone()),
        }
    }

    /// 右键档案柜：把标出的矿床写进提示和地图标记。返回是否点的是档案柜。
    pub(crate) fn use_ruin_archive(&mut self, at: BlockPos, notes: &mut Vec<String>) -> bool {
        let block = self.registry.lookup(ARCHIVE_BLOCK);
        if block.is_none() || self.dim.streamer.world().block(at) != block {
            return false;
        }
        if !self.has_home_ruins() {
            return false;
        }
        let height = LayeredTerrain::default();
        let pos = [at.x, at.y, at.z].map(i64::from);
        let Some((ruin, kind)) = home_archive_at(self.seed(), &height, pos) else {
            notes.push(tr("play.ruin.archive.empty"));
            return true;
        };
        // 与本机世界同一套方块编号：调色板总是最先登记。
        let Ok(palette) = Palette::register(&mut Registry::new()) else {
            return true;
        };
        let gen = WorldGen::standard(self.seed(), palette);
        let marks = home_archive_marks(&gen, kind, ruin);
        if marks.is_empty() {
            notes.push(tr("play.ruin.archive.empty"));
            return true;
        }
        notes.push(tr_args(
            "play.ruin.archive.title",
            &[("count", &marks.len().to_string())],
        ));
        for m in marks {
            let [x, y, z] = m.pos.map(|v| v as i32);
            let ore = self.ore_name(m.main);
            let (xs, ys, zs) = (x.to_string(), y.to_string(), z.to_string());
            let mut line = tr_args(
                "play.ruin.archive.entry",
                &[("ore", &ore), ("x", &xs), ("y", &ys), ("z", &zs)],
            );
            if !m.companions.is_empty() {
                let names: Vec<_> = m.companions.iter().map(|&c| self.ore_name(c)).collect();
                line.push_str(&tr_args(
                    "play.ruin.archive.with",
                    &[("ores", &names.join(" "))],
                ));
            }
            notes.push(line);
            let name = tr_args(
                "play.ruin.archive.mark",
                &[("ore", &ore), ("x", &xs), ("z", &zs)],
            );
            self.utility.archive_marks.push((name, [x, y, z]));
        }
        true
    }

    /// 手持遗迹罗盘按使用键：报最近遗迹的方位。返回是否处理了。
    pub(crate) fn use_ruin_compass(
        &mut self,
        survival: Option<&Survival<'_>>,
        notes: &mut Vec<String>,
    ) -> bool {
        let held = survival.and_then(|s| Some(s.items.get(s.inv.held()?.item)));
        if held.is_none_or(|d| d.key != COMPASS) || !self.has_home_ruins() {
            return false;
        }
        let p = self.player.body.pos;
        let from = [p.x.floor() as i64, p.z.floor() as i64];
        let found = home_compass(self.seed(), &LayeredTerrain::default(), from);
        notes.push(match found {
            Some(b) => tr_args(
                "play.ruin.compass.found",
                &[("dir", &tr(DIRECTIONS[usize::from(b.0 % 8)]))],
            ),
            None => tr("play.ruin.compass.none"),
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use mw_player::FrameInput;
    use mw_ruins::{ruin_anchors_in, RuinConfig};
    use mw_stream::StreamConfig;

    #[test]
    fn a_new_world_has_archive_cabinets_that_mark_the_map() {
        let cfg = StreamConfig {
            radius_h: 2,
            radius_v: 4,
            threads: 2,
            ..StreamConfig::default()
        };
        let mut g = VoxelGame::open(None, 2026, cfg).unwrap();
        let height = LayeredTerrain::default();
        let a = ruin_anchors_in(&RuinConfig::default(), 2026, &height, [-700; 2], [700; 2])[0];
        g.teleport(Vec3::new(
            a.x as f32 + 0.5,
            a.surface as f32 + 2.0,
            a.z as f32 + 0.5,
        ));
        for _ in 0..600 {
            g.frame(&FrameInput::default(), 0.016);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let cabinet = g.registry.lookup(ARCHIVE_BLOCK).unwrap();
        let mut found = Vec::new();
        for y in a.surface - 24..a.surface {
            for x in a.x - 9..=a.x + 9 {
                for z in a.z - 9..=a.z + 9 {
                    let p = BlockPos::new(x as i32, y as i32, z as i32);
                    if g.block(p) == Some(cabinet) {
                        found.push(p);
                    }
                }
            }
        }
        assert_eq!(found.len(), 3, "第 1、3、4 层各一个");
        let mut notes = Vec::new();
        assert!(g.use_state_block(found[2], None, &mut notes));
        assert_eq!(notes.len(), 4, "一行标题加三处矿床：{notes:?}");
        assert_eq!(g.take_archive_marks().len(), 3);
        assert!(g.take_archive_marks().is_empty());
    }
}
