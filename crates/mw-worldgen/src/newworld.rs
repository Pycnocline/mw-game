//! 新建与恢复世界：出生点、保底记录和生成器一次备好。
//! 保存时只需存下种子、出生点和保底记录，重载用 [`restore_world`] 复用，不重新搜索。

use crate::dispatch::{SerialDispatch, WorkDispatch};
use crate::generator::WorldGen;
use crate::guarantee::{find_spawn_guaranteed_with, GuaranteePreset};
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
    new_world_with(seed, palette, spawn, guarantee, 1, &SerialDispatch)
}

/// 从种子新建世界，并由宿主派发出生点搜索。全部候选失败时返回失败原因。
pub fn new_world_with(
    seed: i64,
    palette: Palette,
    spawn: &SpawnPreset,
    guarantee: &GuaranteePreset,
    batch_size: usize,
    dispatch: &impl WorkDispatch,
) -> Result<NewWorld, SpawnFailure> {
    let base = WorldGen::standard(seed, palette);
    let (spawn, overrides) =
        find_spawn_guaranteed_with(&base, spawn, guarantee, batch_size, dispatch)?;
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

/// 保底记录写成文本，每条一行 `特产序号 x z`，供存档的记录字段保存。
pub fn encode_overrides(list: &[Override]) -> String {
    use std::fmt::Write;
    list.iter().fold(String::new(), |mut s, o| {
        let _ = writeln!(s, "{} {} {}", o.specialty, o.x, o.z);
        s
    })
}

/// [`encode_overrides`] 的逆。格式不对时返回 `None`，不猜。
pub fn decode_overrides(text: &str) -> Option<Vec<Override>> {
    text.lines()
        .map(|line| {
            let mut it = line.split(' ');
            let o = Override {
                specialty: it.next()?.parse().ok()?,
                x: it.next()?.parse().ok()?,
                z: it.next()?.parse().ok()?,
            };
            it.next().is_none().then_some(o)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::Coord;
    use mw_world::{ChunkPos, Registry};

    fn palette() -> Palette {
        Palette::register(&mut Registry::new()).unwrap()
    }

    #[test]
    fn restored_world_matches_new_world() {
        // 种子 2 需要保底改一块地貌，所以有保底记录。
        let g = GuaranteePreset::default();
        let w = new_world(2, palette(), &SpawnPreset::default(), &g).unwrap();
        assert!(!w.overrides.is_empty());
        let again = restore_world(2, palette(), w.overrides.clone());
        for o in &w.overrides {
            let c = mw_world::BlockPos::new(o.x as Coord, 64, o.z as Coord).chunk();
            for cy in 3..6 {
                let p = ChunkPos::new(c.x, cy, c.z);
                assert_eq!(w.gen.chunk(p), again.chunk(p));
            }
        }
        assert_eq!(w.gen.stage_names(), again.stage_names());
    }

    /// 要求附近有锡时，每个种子的出生点旁边都真有锡露头；默认不作要求。
    #[test]
    fn required_ore_crops_out_near_the_spawn() {
        use crate::guarantee::NearOre;
        let near = NearOre {
            block: "base:ore_tin".to_owned(),
            radius: 192,
        };
        let g = GuaranteePreset {
            near_ores: vec![near],
            ..GuaranteePreset::default()
        };
        for seed in 1..=6 {
            let w = new_world(seed, palette(), &SpawnPreset::default(), &g).unwrap();
            let tin = w.gen.palette.ore[3];
            let kinds = w.gen.deposits.kinds();
            let (x, z) = (w.spawn.x, w.spawn.z);
            let found = w
                .gen
                .deposits
                .anchors_in(seed, &*w.gen.height, x - 200, z - 200, x + 200, z + 200)
                .iter()
                .filter(|d| kinds[d.kind].main.0 == tin)
                .flat_map(|d| d.columns(seed, &*w.gen.height, kinds))
                .any(|(a, b)| (a - x).pow(2) + (b - z).pow(2) <= 192 * 192);
            assert!(found, "种子 {seed}");
        }
        let unknown = GuaranteePreset {
            near_ores: vec![NearOre {
                block: "base:stone".to_owned(),
                radius: 192,
            }],
            ..GuaranteePreset::default()
        };
        assert!(new_world(1, palette(), &SpawnPreset::default(), &unknown).is_err());
    }
}
