//! 世界里的库网摆放：记住哪些位置是线缆、控制核和设备，交给 `mw-vault` 算通道。
//!
//! 本模块只读世界事件，不改世界；通道结果按位置给出，供界面和玩法层使用。
//! 通道结果和盘架名单算一次后缓存，摆放没有变化就不重算。

use std::collections::BTreeMap;
use std::sync::OnceLock;

use mw_vault::channels::{Layout, NetUsage, Verdict};
use mw_vault::compute::Supply;
use mw_vault::DeviceId;
use mw_world::{
    chunk_may_have, chunk_slab, BlockAccess, BlockId, BlockPos, BlockRegistry, ChunkPos, World,
    WorldEvent, CHUNK_SIZE,
};

use crate::role::{classify, Role};
use crate::topology::{RackList, Topology};

#[derive(Clone, Debug, Default)]
pub struct Site {
    roles: BTreeMap<BlockId, Role>,
    placed: BTreeMap<BlockPos, Role>,
    ids: BTreeMap<BlockPos, DeviceId>,
    next_id: DeviceId,
    revision: u64,
    pub(crate) cuts: BTreeMap<BlockPos, u8>,
    /// 还没写给世界的断面变化。
    pub(crate) cut_changes: Vec<BlockPos>,
    /// 不由方块角色决定的算力来源：格子到（分组，算力）。
    pub(crate) sources: BTreeMap<BlockPos, (BlockPos, Supply)>,
    /// 首次查询时计算，摆放变化时清空。
    topology: OnceLock<Topology>,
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
        // 里面没有库网方块、也没有记着的格子要核对，就不必逐格看。
        let mut known = self.placed.range(chunk_slab(chunk));
        if !chunk_may_have(world, chunk, |b| self.roles.contains_key(&b))
            && !known.any(|(p, _)| p.chunk() == chunk)
        {
            return;
        }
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
        if self.placed.get(&pos).copied() == role {
            return;
        }
        // 读档后第一次扫到方块时保留断面，换掉或拆掉才清除。
        // 线缆换颜色不算换掉，断面保留。
        let repaint = matches!(role, Some(Role::Line(..)))
            && matches!(self.placed.get(&pos), Some(Role::Line(..)));
        if self.placed.contains_key(&pos) && !repaint {
            self.drop_cuts(pos);
        }
        self.touch();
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

    pub(crate) fn touch(&mut self) {
        self.revision += 1;
        self.topology.take();
    }

    /// 换掉外部算力来源（通用机柜）。键是占用的格子，值是分组和整组算力；同组只计一次。
    pub fn set_sources(&mut self, sources: BTreeMap<BlockPos, (BlockPos, Supply)>) {
        if self.sources != sources {
            self.sources = sources;
            self.revision += 1;
        }
    }

    /// 摆放的版本号，每次变化加一。
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub(crate) fn topology(&self) -> &Topology {
        self.topology
            .get_or_init(|| Topology::compute(&self.placed, &self.ids, &self.layout()))
    }

    /// 遍历已登记的库网方块位置及角色，按位置升序。
    pub fn placed(&self) -> impl Iterator<Item = (BlockPos, Role)> + '_ {
        self.placed.iter().map(|(&pos, &role)| (pos, role))
    }

    /// 清空并按位置升序重建全部库网角色与设备编号。
    pub fn restore_roles(&mut self, entries: impl IntoIterator<Item = (BlockPos, Role)>) {
        self.touch();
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
        let mut out = Layout {
            cuts: self.cuts.iter().map(|(&p, &m)| (cell(p), m)).collect(),
            ..Layout::default()
        };
        for (&pos, &role) in &self.placed {
            match role {
                Role::Line(kind, color) => {
                    out.lines.insert(cell(pos), kind);
                    if color != 0 {
                        out.colors.insert(cell(pos), color);
                    }
                }
                Role::Core => {
                    out.cores.insert(cell(pos));
                }
                // 处理核不导电也不占通道。
                Role::Processor(_) | Role::BulkCell => {}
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
    pub fn verdicts(&self) -> &BTreeMap<BlockPos, Verdict> {
        &self.topology().verdicts
    }

    /// 终端所在网络里在线的盘架，按位置排序。终端自己不在线时为空。
    pub fn racks_for(&self, terminal: BlockPos) -> &[BlockPos] {
        self.net_of(terminal).map_or(&[], |list| list)
    }

    /// 同 [`Site::racks_for`]，给出可共用的名单。没有可用盘架时为 `None`。
    pub fn net_of(&self, terminal: BlockPos) -> Option<&RackList> {
        self.topology().nets.get(&terminal)
    }

    /// 全部在线终端的盘架名单，可能重复。
    pub fn nets(&self) -> impl Iterator<Item = &RackList> {
        self.topology().nets.values()
    }

    /// `pos` 所在网络的通道账。线缆和控制核看自己那张网，设备看它归属的那张。
    pub fn usage_at(&self, pos: BlockPos) -> Option<NetUsage> {
        let label = self.label_at(pos)?;
        self.topology().usage.get(label).cloned()
    }

    /// `pos` 归属网络的序号。夹在几张网之间的设备归先发现的那张。
    pub(crate) fn label_at(&self, pos: BlockPos) -> Option<usize> {
        match self.placed.get(&pos)? {
            Role::Device(_) | Role::Processor(_) | Role::BulkCell => self
                .layout()
                .around(cell(pos))
                .filter_map(|n| self.labels().get(&n).copied())
                .min(),
            Role::Line(..) | Role::Core => self.labels().get(&cell(pos)).copied(),
        }
    }

    /// 每个导电格所属网络的序号。
    pub(crate) fn labels(&self) -> &BTreeMap<mw_vault::Cell, usize> {
        &self.topology().labels
    }

    /// 编号对应的设备位置。
    pub fn device_pos(&self, id: DeviceId) -> Option<BlockPos> {
        self.ids.iter().find(|&(_, &i)| i == id).map(|(&p, _)| p)
    }

    pub fn online(&self, pos: BlockPos) -> bool {
        self.verdicts().get(&pos).is_some_and(Verdict::online)
    }
}
