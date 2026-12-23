//! 权威服务普通世界掉落物真实碰撞场。
//!
//! 无论是否安装玩法包，普通世界掉落物都通过 [`ServerDropField`] 采样真实地形区块，
//! 绝不回退到默认 `Y=0` 平面。

use super::block_table::BlockTable;
use super::terrain::TerrainSnapshot;
use mw_mod_drops::Field;
use mw_world::{BlockId, Chunk, ChunkPos, LocalPos, CHUNK_SIZE};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

/// 普通世界真实地形与流体碰撞场快照（由模拟线程在地形变动时同步）。
struct GridState {
    rev: u64,
    chunks: BTreeMap<ChunkPos, Chunk>,
    table: Option<Arc<BlockTable>>,
    solid_names: Vec<String>,
    physics: Arc<mw_physics::PhysicsRegistry>,
}

/// 跨 `World` 系统边界共享的普通世界掉落物碰撞场。
#[derive(Clone)]
pub(in crate::authority) struct ServerDropField(Arc<RwLock<GridState>>);

impl Default for ServerDropField {
    fn default() -> Self {
        Self(Arc::new(RwLock::new(GridState {
            rev: u64::MAX,
            chunks: BTreeMap::new(),
            table: None,
            solid_names: Vec::new(),
            physics: Arc::new(mw_physics::PhysicsRegistry::with_defaults()),
        })))
    }
}

impl ServerDropField {
    /// 创建带方块表的碰撞场。
    pub(super) fn with_table(table: Arc<BlockTable>) -> Self {
        Self(Arc::new(RwLock::new(GridState {
            rev: u64::MAX,
            chunks: BTreeMap::new(),
            table: Some(table),
            solid_names: Vec::new(),
            physics: Arc::new(mw_physics::PhysicsRegistry::with_defaults()),
        })))
    }

    /// 绑定规则表（开服读完玩法包方块后调用）。
    pub(super) fn set_table(&self, table: Arc<BlockTable>) {
        if let Ok(mut g) = self.0.write() {
            g.table = Some(table);
            g.rev = u64::MAX;
        }
    }

    /// 绑定启动时冻结的物理注册表（与单机同源）。
    pub(super) fn set_physics(&self, physics: Arc<mw_physics::PhysicsRegistry>) {
        if let Ok(mut g) = self.0.write() {
            g.physics = physics;
        }
    }

    /// 绑定初始方块名列表（开服前未建规则表时兜底判定非空气方块为实心）。
    pub(super) fn set_names(&self, names: Vec<String>) {
        if let Ok(mut g) = self.0.write() {
            g.solid_names = names;
            g.rev = u64::MAX;
        }
    }

    /// 仅在地形修订号变化时同步当前已驻留区块副本。
    pub(super) fn sync(&self, rev: u64, snap: &TerrainSnapshot) {
        if let Ok(mut g) = self.0.write() {
            if g.rev == rev && g.chunks.len() == snap.chunks.len() {
                return;
            }
            g.chunks.clone_from(&snap.chunks);
            g.rev = rev;
        }
    }
}

fn is_solid_in(g: &GridState, id: BlockId) -> bool {
    if let Some(table) = &g.table {
        return table.is_solid(id);
    }
    if id.0 == 0 {
        return false;
    }
    g.solid_names
        .get(id.0 as usize)
        .is_none_or(|name| name != "base:air" && !name.contains("water"))
}

fn is_wet_in(g: &GridState, id: BlockId) -> bool {
    if let Some(table) = &g.table {
        return table
            .name(id)
            .is_some_and(|name| name == "base:water" || name.ends_with(":water"))
            || table.submerged_in(id).is_some();
    }
    g.solid_names
        .get(id.0 as usize)
        .is_some_and(|name| name == "base:water" || name.ends_with(":water"))
}

fn block_at(g: &GridState, cell: [i32; 3]) -> Option<BlockId> {
    let pos = ChunkPos::new(
        cell[0].div_euclid(CHUNK_SIZE),
        cell[1].div_euclid(CHUNK_SIZE),
        cell[2].div_euclid(CHUNK_SIZE),
    );
    let chunk = g.chunks.get(&pos)?;
    let local = LocalPos::new(
        cell[0].rem_euclid(CHUNK_SIZE) as u8,
        cell[1].rem_euclid(CHUNK_SIZE) as u8,
        cell[2].rem_euclid(CHUNK_SIZE) as u8,
    );
    Some(chunk.get(local))
}

impl Field for ServerDropField {
    fn solid(&self, cell: [i32; 3]) -> bool {
        let Ok(g) = self.0.read() else {
            return false;
        };
        block_at(&g, cell).is_some_and(|id| is_solid_in(&g, id))
    }

    fn wet(&self, cell: [i32; 3]) -> bool {
        let Ok(g) = self.0.read() else {
            return false;
        };
        block_at(&g, cell).is_some_and(|id| is_wet_in(&g, id))
    }

    fn flow(&self, _cell: [i32; 3]) -> [f32; 2] {
        [0.0; 2]
    }

    fn material_id(&self, cell: [i32; 3]) -> mw_mod_drops::MaterialId {
        let Ok(g) = self.0.read() else {
            return mw_mod_drops::MaterialId(mw_physics::DEFAULT_MATERIAL_ID.to_owned());
        };
        let name = block_at(&g, cell)
            .and_then(|id| {
                g.table
                    .as_ref()
                    .and_then(|t| t.name(id))
                    .or_else(|| g.solid_names.get(id.0 as usize).map(String::as_str))
            })
            .unwrap_or("");
        super::forces::block_material(&g.physics, name).0
    }

    fn material(&self, cell: [i32; 3]) -> mw_mod_drops::MaterialDef {
        let Ok(g) = self.0.read() else {
            return mw_physics::PhysicsRegistry::with_defaults().material_or_default(
                &mw_physics::MaterialId(mw_physics::DEFAULT_MATERIAL_ID.to_owned()),
            );
        };
        let name = block_at(&g, cell)
            .and_then(|id| {
                g.table
                    .as_ref()
                    .and_then(|t| t.name(id))
                    .or_else(|| g.solid_names.get(id.0 as usize).map(String::as_str))
            })
            .unwrap_or("");
        super::forces::block_material(&g.physics, name).1
    }
}
