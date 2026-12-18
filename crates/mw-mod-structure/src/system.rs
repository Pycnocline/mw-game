//! 多方块结构运行系统：增量复检结构成形状态、发布阶段事件并按稳定方块名持久化。

use crate::STRUCTURE_ID;
use mw_runtime::{Context, Reader, Stage, System, Wake, Writer};
use mw_structure::{Blueprint, Check, StructureEvent, Structures};
use mw_world::{
    BlockPos, BlockRegistry, Chunk, Registry as WorldRegistry, World as VoxelWorld, AIR,
};
use std::collections::BTreeMap;
use std::sync::Arc;

/// 本步结构状态发生变化后向同刻后续阶段发出的事件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StructureChanged {
    /// 当前处于完整成形状态的多方块结构数量。
    pub formed: usize,
    /// 当前正在追踪的控制器数量。
    pub tracked: usize,
}

/// 可跨线程读取的多方块结构只读快照。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StructureSnapshot {
    /// 当前已成形的多方块结构数量。
    pub formed: usize,
    /// 当前正在追踪的控制器数量。
    pub tracked: usize,
    /// 自建局或读档以来累计执行的完整结构检查次数。
    pub checks_run: u64,
    /// 当前通过结构系统写入的非空气方块数量。
    pub blocks: usize,
}

/// 持有方块世界副本、稳定方块名表与多方块追踪器的运行时系统。
pub struct StructureSystem {
    reg: Arc<WorldRegistry>,
    blueprints: Vec<Blueprint>,
    world: VoxelWorld,
    structures: Structures,
    placed: BTreeMap<BlockPos, String>,
    formed: usize,
    tracked: usize,
    pending_emit: bool,
}

impl StructureSystem {
    pub(crate) fn new(reg: Arc<WorldRegistry>, blueprints: Vec<Blueprint>) -> Self {
        let mut structures = Structures::default();
        for bp in &blueprints {
            structures.add_blueprint(bp.clone());
        }
        Self {
            reg,
            blueprints,
            world: VoxelWorld::new(),
            structures,
            placed: BTreeMap::new(),
            formed: 0,
            tracked: 0,
            pending_emit: false,
        }
    }

    fn count_formed(structures: &Structures) -> usize {
        structures
            .controllers()
            .filter(|&c| matches!(structures.state(c), Some(Check::Formed(_))))
            .count()
    }

    fn apply_block(
        &mut self,
        pos: BlockPos,
        block_name: Option<&str>,
    ) -> Result<Vec<StructureEvent>, String> {
        let id = match block_name {
            Some(name) => self
                .reg
                .lookup(name)
                .ok_or_else(|| format!("未登记的方块标识: {name}"))?,
            None => AIR,
        };
        let chunk = pos.chunk();
        if !self.world.is_loaded(chunk) {
            self.world.insert_chunk(chunk, Chunk::filled(AIR));
        }
        self.world.set_block(pos, id);
        match block_name {
            Some(name) if id != AIR => {
                self.placed.insert(pos, name.to_owned());
            }
            _ => {
                self.placed.remove(&pos);
            }
        }
        let world_events = self.world.drain_events();
        let struct_events = self.structures.on_events(&self.world, &world_events);
        self.formed = Self::count_formed(&self.structures);
        self.tracked = self.structures.controllers().count();
        if !struct_events.is_empty() {
            self.pending_emit = true;
        }
        Ok(struct_events)
    }
}

impl System for StructureSystem {
    type Snapshot = StructureSnapshot;

    fn name(&self) -> &'static str {
        STRUCTURE_ID
    }

    fn stage(&self) -> Stage {
        Stage::PreSim
    }

    fn first_wake(&self) -> Wake {
        Wake::Idle
    }

    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        if self.pending_emit {
            self.pending_emit = false;
            ctx.emit(StructureChanged {
                formed: self.formed,
                tracked: self.tracked,
            });
            ctx.changed();
        }
        Wake::Idle
    }

    fn command(&mut self, _now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let text = std::str::from_utf8(payload).map_err(|_| "结构命令须为 UTF-8")?;
        let mut parts = text.split_ascii_whitespace();
        let op = parts.next().ok_or("缺少操作类型")?;
        let mut coord = || -> Result<i32, String> {
            parts
                .next()
                .and_then(|s| s.parse().ok())
                .ok_or_else(|| "坐标须为整数".to_owned())
        };
        let pos = BlockPos::new(coord()?, coord()?, coord()?);
        let events = match op {
            "place" => {
                let block = parts.next().ok_or("缺少方块名称")?;
                if parts.next().is_some() {
                    return Err("place 命令参数过多".into());
                }
                self.apply_block(pos, Some(block))?
            }
            "remove" => {
                if parts.next().is_some() {
                    return Err("remove 命令参数过多".into());
                }
                self.apply_block(pos, None)?
            }
            _ => return Err(format!("未知结构命令: {op}")),
        };
        let mut w = Writer::new();
        w.u32(self.formed as u32)
            .u32(self.tracked as u32)
            .u32(events.len() as u32);
        Ok(w.finish())
    }

    fn snapshot(&self) -> StructureSnapshot {
        StructureSnapshot {
            formed: self.formed,
            tracked: self.tracked,
            checks_run: self.structures.checks_run(),
            blocks: self.placed.len(),
        }
    }

    fn save(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u8(u8::from(self.pending_emit))
            .u32(self.placed.len() as u32);
        for (pos, name) in &self.placed {
            w.i32(pos.x).i32(pos.y).i32(pos.z).str(name);
        }
        w.finish()
    }

    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != self.version() {
            return Err(format!("不支持的结构域版本 {version}"));
        }
        let mut r = Reader::new(bytes);
        let pending_flag = r.u8()?;
        let pending_emit = match pending_flag {
            0 => false,
            1 => true,
            _ => return Err("pending_emit 标记非法".into()),
        };
        let count = r.u32()? as usize;
        let mut next = Self::new(Arc::clone(&self.reg), self.blueprints.clone());
        for _ in 0..count {
            let x = r.i32()?;
            let y = r.i32()?;
            let z = r.i32()?;
            let name = r.str()?.to_owned();
            next.apply_block(BlockPos::new(x, y, z), Some(&name))?;
        }
        if !r.is_empty() {
            return Err("结构存档末尾有多余字节".into());
        }
        next.pending_emit = pending_emit;
        Ok(next)
    }
}
