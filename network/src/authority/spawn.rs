//! 在已授权、已挂载的地形中复核出生点。世界元数据存的是脚下方块坐标。

use super::{state::AuthorityState, TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use mw_world::{BlockPos, BlockRegistry, Registry, AIR};
use std::sync::LazyLock;

// 存档只记录名称与编号，服务端重建的只读表把非空气方块一律视为实心。
// 用地形注册表按名称复核，液体、装饰草及未知碰撞形状不能充当出生地面。
static GROUND: LazyLock<Result<Registry, String>> = LazyLock::new(|| {
    let mut registry = Registry::new();
    mw_worldgen::Palette::register(&mut registry)?;
    Ok(registry)
});

/// 玩家入场或换维后的落点：优先回到上次下线或离开该维度的位置，其次是该维度的出生点，
/// 再次是授权块里的安全地面。与单机的落点规则一致。
pub(super) fn landing_feet(st: &AuthorityState, ticket: &[u8; 32]) -> Result<[f32; 3]> {
    if let Some((player, _)) = st.grants.authorize_any(ticket) {
        let remembered = st.players.remembered(player, st.cur_dim.as_str());
        if let Some(feet) = remembered.map(|p| p.map(|v| v as f32)) {
            if super::presence::clear(st, ticket, feet, feet) {
                return Ok(feet);
            }
        }
    }
    let at = find_spawn(st, ticket)?;
    Ok([at.x as f32 + 0.5, at.y as f32, at.z as f32 + 0.5])
}

/// 落点查找只看已驻留的区块：区域模式下先把记住的位置和出生点所在的块补载进来。
pub(super) fn prepare_landing(st: &mut AuthorityState, ticket: &[u8; 32]) {
    let Some((player, _)) = st.grants.authorize_any(ticket) else {
        return;
    };
    let mut cells = Vec::new();
    if let Some(p) = st.players.remembered(player, st.cur_dim.as_str()) {
        if st.grants.approach(player, p.map(|v| v as f32)) && !st.presence.has_lease(player) {
            st.note_approach(player);
        }
        cells.push([
            p[0].floor() as i32,
            p[1].floor() as i32,
            p[2].floor() as i32,
        ]);
    }
    if let Some([x, y, z]) = st
        .spawn_point()
        .filter(|p| p.iter().all(|v| v.unsigned_abs() < 8_000_000))
    {
        // 头一次进额外维度：落脚处可能离玩家原来的位置很远，兴趣范围先挪过去。
        let first = cells.is_empty() && !st.cur_dim.is_main();
        if first
            && st.grants.approach(player, [x as f32, y as f32, z as f32])
            && !st.presence.has_lease(player)
        {
            st.note_approach(player);
        }
        cells.push([x as i32, y as i32, z as i32]);
    }
    for [x, y, z] in cells {
        let chunk = BlockPos::new(x, y, z).chunk();
        if st.grants.authorize(ticket, chunk).is_some() {
            let _ = st.ensure_resident(chunk);
        }
    }
}

pub(super) fn find_spawn(st: &AuthorityState, ticket: &[u8; 32]) -> Result<BlockPos> {
    let (_, terrain) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("missing terrain snapshot")?;
    let ground = GROUND
        .as_ref()
        .map_err(|e| anyhow::anyhow!("spawn palette: {e}"))?;
    let allowed = |p: BlockPos| {
        st.grants.authorize(ticket, p.chunk())?;
        Some(terrain.chunks.get(&p.chunk())?.get(p.local()))
    };
    let safe = |floor: BlockPos| {
        allowed(floor)
            .and_then(|id| st.block_names.get(id.0 as usize))
            .and_then(|name| ground.lookup(name))
            .is_some_and(|id| ground.is_solid(id) && !ground.is_liquid(id))
            && allowed(floor.offset([0, 1, 0])) == Some(AIR)
            && allowed(floor.offset([0, 2, 0])) == Some(AIR)
    };
    if let Some([x, y, z]) = st
        .spawn_point()
        .filter(|p| p.iter().all(|v| v.unsigned_abs() < 8_000_000))
    {
        let at = BlockPos::new(x as i32, y as i32, z as i32);
        // 生成器选出的出生点记的是脚所在的空格，地面在它下面一格；手工存档记的是地面本身。
        if let Some(floor) = [at, at.offset([0, -1, 0])].into_iter().find(|f| safe(*f)) {
            return Ok(floor.offset([0, 1, 0]));
        }
    }
    // 只从开服时已挂载的授权块选地面，绝不为未授权出生请求生成地形。
    let mut best = None;
    for pos in st.grants.positions() {
        if st.grants.authorize(ticket, pos).is_none()
            || [pos.x, pos.y, pos.z]
                .iter()
                .any(|v| v.unsigned_abs() >= 500_000)
        {
            continue;
        }
        let Some(chunk) = terrain.chunks.get(&pos) else {
            continue;
        };
        for (local, id) in chunk.iter() {
            if id == AIR {
                continue;
            }
            let floor = pos
                .origin()
                .offset([local.x.into(), local.y.into(), local.z.into()]);
            let rank = (
                floor.x.unsigned_abs() + floor.z.unsigned_abs(),
                -floor.y,
                floor,
            );
            if best.is_none_or(|prev| rank < prev) && safe(floor) {
                best = Some(rank);
            }
        }
    }
    let (_, _, floor) = best.context("no authorized spawn with ground and headroom")?;
    Ok(floor.offset([0, 1, 0]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::{hash_ticket, TerrainModule};
    use mw_runtime::{ModuleSet, WorldConfig};
    use mw_session::PlayerId;
    use mw_world::{BlockId, Chunk, ChunkPos, LocalPos, NameTable};
    use std::sync::Arc;

    #[test]
    fn stored_spawn_and_fallback_require_real_ground() -> Result<()> {
        let ticket = [41; 32];
        let pos = ChunkPos::new(0, 0, 0);
        // 存档编号有意与生成器不同。前五列都应跳过，最后一列才有落脚点。
        let names = Arc::new(NameTable::from_names(vec![
            "base:air".into(),
            "base:water".into(),
            "base:lava".into(),
            "base:water_flow1".into(),
            "base:lava_flow1".into(),
            "base:grass_tuft".into(),
            "base:stone".into(),
        ]));
        for with_ground in [false, true] {
            let mut chunk = Chunk::default();
            for x in 0..if with_ground { 6 } else { 5 } {
                chunk.set(LocalPos::new(x, 0, 0), BlockId(u32::from(x) + 1));
            }
            let mut modules = ModuleSet::new();
            modules.add(TerrainModule::new((*names).clone(), [(pos, chunk)].into()));
            let mut st = AuthorityState::for_test(
                modules.build(WorldConfig::default()).unwrap(),
                names.clone(),
                names.clone(),
                Default::default(),
                Default::default(),
            );
            st.spawn = Some([0, 0, 0]);
            st.grants.grant(hash_ticket(&ticket), PlayerId(1), 1, pos)?;
            if with_ground {
                assert_eq!(find_spawn(&st, &ticket)?, BlockPos::new(5, 1, 0));
            } else {
                assert!(find_spawn(&st, &ticket).is_err());
            }
        }
        Ok(())
    }
}
