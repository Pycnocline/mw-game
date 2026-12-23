//! 玩家按维度的元数据记录：各维度的上次位置与带维度的重生点。
//!
//! 都写在世界元数据的记录里，随维度表同一批提交，且只在用到时才有：
//! - `player.at.<FileSlug>`：玩家不在该维度时，上次离开它的脚底位置（`x y z`）；
//! - `respawn.dimension`：个人重生点所在维度，只有不在主维度时才写，旧存档没有它就是主维度。
//!
//! 只有主维度的存档不碰这些记录，字节与旧版相同。

use crate::game::VoxelGame;
use crate::saving_meta::{parse_vec, SaveNotice};
use mw_save::WorldMeta;
use mw_worldgen::dimension::DimensionId;
use std::collections::BTreeMap;

/// 重生点所在维度的记录键。
pub const RESPAWN_DIMENSION: &str = "respawn.dimension";
const AT_PREFIX: &str = "player.at.";

/// 写记录所需的玩家状态。
pub(crate) struct PlayerDims<'a> {
    pub respawn: &'a DimensionId,
    pub last: &'a BTreeMap<DimensionId, [f64; 3]>,
}

/// 写入或清除这两类记录。`active` 的位置就是 `player` 记录，不重复写。
pub(crate) fn write(meta: &mut WorldMeta, active: &DimensionId, p: &PlayerDims<'_>) {
    meta.records.retain(|k, _| !k.starts_with(AT_PREFIX));
    for (id, at) in p.last.iter().filter(|(id, _)| *id != active) {
        meta.records.insert(
            format!("{AT_PREFIX}{}", id.file_slug()),
            format!("{} {} {}", at[0], at[1], at[2]),
        );
    }
    if p.respawn.is_main() {
        meta.records.remove(RESPAWN_DIMENSION);
    } else {
        meta.records
            .insert(RESPAWN_DIMENSION.into(), p.respawn.as_str().into());
    }
}

impl VoxelGame {
    /// 读档后恢复各维度的上次位置与重生点所在维度。维度表已登记完。
    /// 重生点指向不存在的维度时，重生点作废、回到出生点，并给出读档提示。
    pub(crate) fn restore_player_dims(&mut self, meta: &WorldMeta) {
        for (key, text) in &meta.records {
            let Some(slug) = key.strip_prefix(AT_PREFIX) else {
                continue;
            };
            let id = DimensionId::parse(&slug.replacen('-', ":", 1));
            match (id, parse_vec(text)) {
                (Ok(id), Some(at)) if self.dims.contains(&id) => {
                    self.dims.travel.last.insert(id, at.to_array());
                }
                _ => self.note_read_problem(format!("records.{key} = {text:?}")),
            }
        }
        let Some(text) = meta.records.get(RESPAWN_DIMENSION) else {
            return;
        };
        match DimensionId::parse(text) {
            Ok(id) if self.dims.contains(&id) => self.life.respawn_dim = id,
            _ => {
                self.life.respawn = None;
                self.life.respawn_bed = None;
                self.note_read_problem(format!("records.{RESPAWN_DIMENSION} = {text:?}"));
            }
        }
    }

    fn note_read_problem(&mut self, note: String) {
        if let Some(s) = self.saving.as_mut() {
            s.pending.push(SaveNotice::ReadProblem(note));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DVec3;
    use mw_stream::StreamConfig;

    fn game() -> VoxelGame {
        let cfg = StreamConfig {
            radius_h: 1,
            radius_v: 1,
            threads: 2,
            ..StreamConfig::default()
        };
        VoxelGame::new(1, cfg).expect("open")
    }

    #[test]
    fn respawn_bound_to_a_missing_dimension_falls_back_to_the_main_spawn() {
        let mut g = game();
        g.set_respawn(Some(DVec3::new(5.5, 70.0, 5.5)));
        let mut meta = WorldMeta::default();
        meta.records
            .insert(RESPAWN_DIMENSION.into(), "base:gone".into());
        meta.records
            .insert(format!("{AT_PREFIX}base-gone"), "1 2 3".into());
        g.restore_player_dims(&meta);
        assert_eq!(g.respawn_dimension(), &DimensionId::main());
        assert_eq!(g.respawn_override(), None);
        assert_eq!(g.respawn_point(), g.spawn());
        assert!(g
            .last_position(&DimensionId::parse("base:gone").unwrap())
            .is_none());
    }

    #[test]
    fn records_are_written_only_for_non_main_state_and_skip_the_active_dimension() {
        let nether = DimensionId::parse("base:nether").unwrap();
        let mut last = BTreeMap::new();
        last.insert(DimensionId::main(), [1.0, 2.0, 3.0]);
        last.insert(nether.clone(), [4.5, 5.0, 6.0]);
        let mut meta = WorldMeta::default();
        let main = DimensionId::main();
        write(
            &mut meta,
            &nether,
            &PlayerDims {
                respawn: &nether,
                last: &last,
            },
        );
        assert_eq!(
            meta.records.get(RESPAWN_DIMENSION).map(String::as_str),
            Some("base:nether")
        );
        assert_eq!(
            meta.records
                .get("player.at.base-overworld")
                .map(String::as_str),
            Some("1 2 3")
        );
        assert!(!meta.records.contains_key("player.at.base-nether"));
        write(
            &mut meta,
            &main,
            &PlayerDims {
                respawn: &main,
                last: &last,
            },
        );
        assert!(!meta.records.contains_key(RESPAWN_DIMENSION));
        assert!(!meta.records.contains_key("player.at.base-overworld"));
        assert_eq!(
            meta.records
                .get("player.at.base-nether")
                .map(String::as_str),
            Some("4.5 5 6")
        );
    }
}
