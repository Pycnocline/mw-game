//! 带数据号的掉落物：生成、按编号查询与拾取、批量载入。
//!
//! 数据号是调用方给的不透明数字，本包只比较它：数据号不同的掉落物不合并。

use crate::bytes::DecodeError;
use crate::drops::{Drops, ItemDrop};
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
        self.list = entries.into_iter().map(|(d, _)| d).collect();
        self.next = next;
        Ok(())
    }

    /// 清掉已不存在的掉落物留下的数据号。
    pub(crate) fn prune(&mut self) {
        if self.data.is_empty() {
            return;
        }
        let live: BTreeSet<u64> = self.list.iter().map(|d| d.id).collect();
        self.data.retain(|id, _| live.contains(id));
    }
}
