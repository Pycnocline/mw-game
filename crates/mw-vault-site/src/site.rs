//! 世界里的库网摆放：记住哪些位置是线缆、控制核和设备，交给 `mw-vault` 算通道。
//!
//! 本模块只读世界事件，不改世界；通道结果按位置给出，供界面和玩法层使用。

use std::collections::BTreeMap;

use mw_vault::channels::Layout;
use mw_vault::channels::Verdict;
use mw_vault::DeviceId;
use mw_world::{
    BlockAccess, BlockId, BlockPos, BlockRegistry, ChunkPos, World, WorldEvent, CHUNK_SIZE,
};

use crate::role::{classify, Role};

#[derive(Clone, Debug, Default)]
pub struct Site {
    roles: BTreeMap<BlockId, Role>,
    placed: BTreeMap<BlockPos, Role>,
    ids: BTreeMap<BlockPos, DeviceId>,
    next_id: DeviceId,
}

fn cell(p: BlockPos) -> [i32; 3] {
    [p.x, p.y, p.z]
}

impl Site {
    pub fn new(reg: &dyn BlockRegistry) -> Self {
        Self {
            roles: classify(reg),
            next_id: 1,
            ..Self::default()
        }
    }

    /// 世界事件入账：放下、拆掉、区块加载。区块卸载不改网络，方块仍在那里。
    pub fn apply(&mut self, world: &World, events: &[WorldEvent]) {
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, new, .. } => self.set(pos, new),
                WorldEvent::ChunkLoaded(c) => self.scan(world, c),
                WorldEvent::ChunkUnloaded(_) => {}
            }
        }
    }

    fn scan(&mut self, world: &World, chunk: ChunkPos) {
        let o = chunk.origin();
        for x in 0..CHUNK_SIZE {
            for y in 0..CHUNK_SIZE {
                for z in 0..CHUNK_SIZE {
                    let pos = o.offset([x, y, z]);
                    if let Some(id) = world.block(pos) {
                        self.set(pos, id);
                    }
                }
            }
        }
    }

    fn set(&mut self, pos: BlockPos, block: BlockId) {
        match self.roles.get(&block).copied() {
            Some(role) => {
                if self.placed.insert(pos, role) != Some(role) {
                    self.ids.remove(&pos);
                }
                if matches!(role, Role::Device(_)) && !self.ids.contains_key(&pos) {
                    self.ids.insert(pos, self.next_id);
                    self.next_id += 1;
                }
            }
            None => {
                self.placed.remove(&pos);
                self.ids.remove(&pos);
            }
        }
    }

    pub fn role_at(&self, pos: BlockPos) -> Option<Role> {
        self.placed.get(&pos).copied()
    }

    pub fn device_id(&self, pos: BlockPos) -> Option<DeviceId> {
        self.ids.get(&pos).copied()
    }

    /// 所有占通道设备的位置，按编号升序。
    pub fn devices(&self) -> Vec<(DeviceId, BlockPos)> {
        let mut v: Vec<_> = self.ids.iter().map(|(&p, &id)| (id, p)).collect();
        v.sort();
        v
    }

    pub fn layout(&self) -> Layout {
        let mut out = Layout::default();
        for (&pos, &role) in &self.placed {
            match role {
                Role::Line(kind) => {
                    out.lines.insert(cell(pos), kind);
                }
                Role::Core => {
                    out.cores.insert(cell(pos));
                }
                Role::Device(kind) => {
                    if let Some(&id) = self.ids.get(&pos) {
                        out.devices.insert(id, (kind, cell(pos)));
                    }
                }
            }
        }
        out
    }

    /// 每台设备的通道结果，按位置。
    pub fn verdicts(&self) -> BTreeMap<BlockPos, Verdict> {
        let by_id: BTreeMap<DeviceId, BlockPos> =
            self.ids.iter().map(|(&p, &id)| (id, p)).collect();
        self.layout()
            .allocate()
            .into_iter()
            .filter_map(|(id, v)| by_id.get(&id).map(|&p| (p, v)))
            .collect()
    }

    pub fn online(&self, pos: BlockPos) -> bool {
        self.verdicts().get(&pos).is_some_and(Verdict::online)
    }
}
