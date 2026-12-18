//! 世界里的库网摆放：记住哪些位置是线缆、控制核和设备，交给 `mw-vault` 算通道。
//!
//! 本模块只读世界事件，不改世界；通道结果按位置给出，供界面和玩法层使用。

use std::collections::BTreeMap;

use std::collections::BTreeSet;

use mw_vault::channels::{DeviceKind, Layout, Verdict};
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
        self.set_role(pos, self.roles.get(&block).copied());
    }

    /// 直接按库网角色更新某格摆放，便于无方块表宿主或读档重建布局。
    pub fn set_role(&mut self, pos: BlockPos, role: Option<Role>) {
        match role {
            Some(role) => {
                if self.placed.insert(pos, role) != Some(role) {
                    self.ids.remove(&pos);
                }
                if matches!(role, Role::Device(_)) && !self.ids.contains_key(&pos) {
                    if self.next_id == 0 {
                        self.next_id = 1;
                    }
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

    /// 遍历已登记的库网方块位置及角色，按位置升序。
    pub fn placed(&self) -> impl Iterator<Item = (BlockPos, Role)> + '_ {
        self.placed.iter().map(|(&pos, &role)| (pos, role))
    }

    /// 清空并按位置升序重建全部库网角色与设备编号。
    pub fn restore_roles(&mut self, entries: impl IntoIterator<Item = (BlockPos, Role)>) {
        self.placed.clear();
        self.ids.clear();
        self.next_id = 1;
        let mut ordered: Vec<(BlockPos, Role)> = entries.into_iter().collect();
        ordered.sort_by_key(|(pos, _)| *pos);
        for (pos, role) in ordered {
            self.set_role(pos, Some(role));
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

    /// 终端所在网络里在线的盘架，按位置排序。终端自己不在线时为空。
    pub fn racks_for(&self, terminal: BlockPos) -> Vec<BlockPos> {
        let verdicts = self.verdicts();
        let is_term = matches!(
            self.placed.get(&terminal),
            Some(Role::Device(DeviceKind::Terminal))
        );
        if !is_term || !verdicts.get(&terminal).is_some_and(Verdict::online) {
            return Vec::new();
        }
        let conducts =
            |p: BlockPos| matches!(self.placed.get(&p), Some(Role::Line(_) | Role::Core));
        let around = |p: BlockPos| {
            [
                [-1, 0, 0],
                [1, 0, 0],
                [0, -1, 0],
                [0, 1, 0],
                [0, 0, -1],
                [0, 0, 1],
            ]
            .map(|d| BlockPos::new(p.x + d[0], p.y + d[1], p.z + d[2]))
        };
        let mut comp: BTreeSet<BlockPos> = BTreeSet::new();
        let mut stack: Vec<BlockPos> = around(terminal)
            .into_iter()
            .filter(|&p| conducts(p))
            .collect();
        while let Some(c) = stack.pop() {
            if comp.insert(c) {
                stack.extend(around(c).into_iter().filter(|&p| conducts(p)));
            }
        }
        let mut racks: BTreeSet<BlockPos> = BTreeSet::new();
        for &c in &comp {
            for n in around(c) {
                let is_rack = matches!(self.placed.get(&n), Some(Role::Device(DeviceKind::Rack)));
                if is_rack && verdicts.get(&n).is_some_and(Verdict::online) {
                    racks.insert(n);
                }
            }
        }
        racks.into_iter().collect()
    }

    pub fn online(&self, pos: BlockPos) -> bool {
        self.verdicts().get(&pos).is_some_and(Verdict::online)
    }
}
