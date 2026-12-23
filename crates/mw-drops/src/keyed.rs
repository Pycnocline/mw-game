//! 带数据号的掉落物：生成、按编号查询与拾取、批量载入。
//!
//! 数据号是调用方给的不透明数字，本包只比较它：数据号不同的掉落物不合并。

use crate::bytes::DecodeError;
use crate::drops::{Drops, ItemDrop};
use crate::loc::DropLocation;
use std::collections::BTreeSet;

impl Drops {
    /// 同 [`Drops::spawn`]，并带数据号（0 为没有）。场上满时最老的先消失，连同它的数据号。
    pub fn spawn_with(
        &mut self,
        pos: [f32; 3],
        vel: [f32; 3],
        item: u32,
        data: u32,
        count: u32,
        delay: f32,
    ) -> Option<u64> {
        if count == 0 {
            return None;
        }
        let id = self.next;
        self.next += 1;
        self.list.push(ItemDrop {
            id,
            pos,
            vel,
            item,
            count,
            age: 0.0,
            delay,
        });
        if data != 0 {
            self.data.insert(id, data);
        }
        if self.list.len() > self.params.cap {
            let oldest = (0..self.list.len())
                .max_by(|&a, &b| self.list[a].age.total_cmp(&self.list[b].age))
                .unwrap_or(0);
            self.list.swap_remove(oldest);
            self.prune();
        }
        Some(id)
    }

    /// 按编号查找。
    pub fn get(&self, id: u64) -> Option<&ItemDrop> {
        self.list.iter().find(|d| d.id == id)
    }

    /// 该掉落物的数据号，没有为 0。
    pub fn data_of(&self, id: u64) -> u32 {
        self.data.get(&id).copied().unwrap_or(0)
    }

    /// 下一个将分配的编号。
    pub fn next_id(&self) -> u64 {
        self.next
    }

    /// 同 [`Drops::spawn_with`]，并显式指定所属维度、附着空间与参考系。
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_with_in(
        &mut self,
        loc: DropLocation,
        pos: [f32; 3],
        vel: [f32; 3],
        item: u32,
        data: u32,
        count: u32,
        delay: f32,
    ) -> Option<u64> {
        let id = self.spawn_with(pos, vel, item, data, count, delay)?;
        if !loc.is_overworld() {
            self.locs.insert(id, loc);
        }
        Some(id)
    }

    /// 同 [`Drops::scatter_with`]，并显式指定所属维度、附着空间与参考系。
    #[allow(clippy::too_many_arguments)]
    pub fn scatter_with_in(
        &mut self,
        loc: DropLocation,
        pos: [f32; 3],
        item: u32,
        data: u32,
        count: u32,
        max_stack: u32,
        delay: f32,
    ) {
        let max = max_stack.max(1);
        let mut left = count;
        while left > 0 {
            let n = left.min(max);
            left -= n;
            let id = self.next;
            let a = (id as f32) * 2.399_963;
            let v = [a.cos() * 1.2, 3.0, a.sin() * 1.2];
            self.spawn_with_in(loc.clone(), pos, v, item, data, n, delay);
        }
    }

    /// 查询掉落物所属位置；未记录时返回普通世界默认位置。
    pub fn location_of(&self, id: u64) -> DropLocation {
        self.locs
            .get(&id)
            .cloned()
            .unwrap_or_else(DropLocation::overworld)
    }

    /// 更新指定掉落物所属位置（交接进出空间时使用）；普通世界默认位置从稀疏表中移除。
    pub fn set_location(&mut self, id: u64, loc: DropLocation) {
        if self.get(id).is_none() {
            return;
        }
        if loc.is_overworld() {
            self.locs.remove(&id);
        } else {
            self.locs.insert(id, loc);
        }
    }

    /// 原子切换掉落物的空间归属、位置与速度，保留稳定编号、数据号、年龄与冷却。
    pub fn transfer_to(
        &mut self,
        id: u64,
        loc: DropLocation,
        pos: [f32; 3],
        vel: [f32; 3],
    ) -> bool {
        if !pos.iter().chain(&vel).all(|v| v.is_finite()) {
            return false;
        }
        let Some(drop) = self.list.iter_mut().find(|d| d.id == id) else {
            return false;
        };
        drop.pos = pos;
        drop.vel = vel;
        if loc.is_overworld() {
            self.locs.remove(&id);
        } else {
            self.locs.insert(id, loc);
        }
        true
    }

    /// 判断两堆掉落物是否处于完全相同的维度、空间与参考系。
    pub fn same_location(&self, a: u64, b: u64) -> bool {
        match (self.locs.get(&a), self.locs.get(&b)) {
            (None, None) => true,
            (Some(la), Some(lb)) => la.same_space(lb),
            (Some(l), None) | (None, Some(l)) => l.is_overworld(),
        }
    }

    /// 判断指定掉落物是否属于给定的维度、空间与参考系。
    pub fn is_in(&self, id: u64, loc: &DropLocation) -> bool {
        match self.locs.get(&id) {
            Some(l) => l.same_space(loc),
            None => loc.is_overworld(),
        }
    }

    /// 判断指定掉落物是否位于普通世界默认空间。
    pub fn is_overworld(&self, id: u64) -> bool {
        self.locs.get(&id).is_none_or(DropLocation::is_overworld)
    }

    /// 从指定编号的掉落物取走至多 `max` 件，不看冷却和距离，由调用方先核对。
    /// 取空则移除。返回实际取走的件数，找不到或 `max` 为零返回 0。
    pub fn take(&mut self, id: u64, max: u32) -> u32 {
        let Some(at) = self.list.iter().position(|d| d.id == id) else {
            return 0;
        };
        let taken = self.list[at].count.min(max);
        self.list[at].count -= taken;
        if self.list[at].count == 0 {
            self.list.swap_remove(at);
            self.data.remove(&id);
            self.locs.remove(&id);
        }
        taken
    }

    /// 整体替换为给定的掉落物及数据号，参数保持不变。
    /// 编号须唯一且小于 `next`，件数非零，数值有限，否则返回错误且不改动现有内容。
    pub fn load(&mut self, entries: Vec<(ItemDrop, u32)>, next: u64) -> Result<(), DecodeError> {
        let mut seen = BTreeSet::new();
        for (d, _) in &entries {
            let finite = d.pos.iter().chain(&d.vel).all(|x| x.is_finite())
                && d.age.is_finite()
                && d.delay.is_finite();
            if d.count == 0 || d.id >= next || !seen.insert(d.id) || !finite {
                return Err(DecodeError("掉落物条目非法"));
            }
        }
        self.data = entries
            .iter()
            .filter(|(_, v)| *v != 0)
            .map(|(d, v)| (d.id, *v))
            .collect();
        self.locs.clear();
        self.list = entries.into_iter().map(|(d, _)| d).collect();
        self.next = next;
        Ok(())
    }

    /// 清掉已不存在的掉落物留下的数据号与空间归属记录。
    pub(crate) fn prune(&mut self) {
        if self.data.is_empty() && self.locs.is_empty() {
            return;
        }
        let live: BTreeSet<u64> = self.list.iter().map(|d| d.id).collect();
        self.data.retain(|id, _| live.contains(id));
        self.locs.retain(|id, _| live.contains(id));
    }
}
