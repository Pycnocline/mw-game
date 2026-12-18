//! 新建与恢复世界：出生点、保底记录和生成器一次备好。
//! 保存时只需存下种子、出生点和保底记录，重载用 [`restore_world`] 复用，不重新搜索。

use crate::generator::WorldGen;
use crate::guarantee::{find_spawn_guaranteed, GuaranteePreset};
use crate::palette::Palette;
use crate::spawn::{Spawn, SpawnFailure, SpawnPreset};
use crate::specialty::Override;

pub struct NewWorld {
    pub gen: WorldGen,
    pub spawn: Spawn,
    pub overrides: Vec<Override>,
}

/// 从种子新建世界。全部候选失败时返回失败原因，不换种子、不扩大搜索。
pub fn new_world(
    seed: i64,
    palette: Palette,
    spawn: &SpawnPreset,
    guarantee: &GuaranteePreset,
) -> Result<NewWorld, SpawnFailure> {
    let base = WorldGen::standard(seed, palette);
    let (spawn, overrides) = find_spawn_guaranteed(&base, spawn, guarantee)?;
    let mut gen = base;
    gen.apply_guarantee(overrides.clone());
    Ok(NewWorld {
        gen,
        spawn,
        overrides,
    })
}

/// 用保存下来的保底记录恢复生成器，与新建时生成的基础地形完全一致。
pub fn restore_world(seed: i64, palette: Palette, overrides: Vec<Override>) -> WorldGen {
    let mut gen = WorldGen::standard(seed, palette);
    gen.apply_guarantee(overrides);
    gen
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{ChunkPos, Registry};

    fn palette() -> Palette {
        Palette::register(&mut Registry::new()).unwrap()
    }

    #[test]
    fn restored_world_matches_new_world() {
        let g = GuaranteePreset {
            radius: 450,
            ..GuaranteePreset::default()
        };
        let w = new_world(5, palette(), &SpawnPreset::default(), &g).unwrap();
        assert!(!w.overrides.is_empty());
        let again = restore_world(5, palette(), w.overrides.clone());
        for o in &w.overrides {
            let c = mw_world::BlockPos::new(o.x as i32, 64, o.z as i32).chunk();
            for cy in 3..6 {
                let p = ChunkPos::new(c.x, cy, c.z);
                assert_eq!(w.gen.chunk(p), again.chunk(p));
            }
        }
        assert_eq!(w.gen.stage_names(), again.stage_names());
    }
}
