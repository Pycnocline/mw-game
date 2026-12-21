//! 掉落查找附近的静止箱子。先缩小到区块，再按整数格精确核对，顺序与哈希表无关。

use super::{block, next, Cell, Chest, VacuumSite, PERIOD};
use mw_logistics::logistics_misc_later::VACUUM_RANGE as RANGE;
use mw_world::ChunkPos;

/// 非玩家吸取请求所需的数据，不持有物品。提交时仍需在实际域检查冷却、名单和容量。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VacuumCandidate {
    /// 目标箱子。
    pub chest: Cell,
    /// 掉落的稳定编号。
    pub drop_id: u64,
    /// 该位置的脉冲序号。
    pub pulse: u64,
    /// 脉冲所处的绝对游戏毫秒。
    pub now_ms: u64,
    /// 按格计算的单轴最大距离。
    pub range: i32,
    /// 未插卡时为 None。
    pub allow: Option<std::sync::Arc<[String]>>,
}

impl VacuumSite {
    /// 按时间、坐标、堆编号依次给出截至当前时刻的请求，同时推进已处理时间。
    /// 传入同一时段内不变的掉落位置；若物理或库存会变化，宿主按下一拍切开时段并重新取样。
    pub fn candidates(
        &mut self,
        until_ms: u64,
        drops: impl IntoIterator<Item = (u64, [f32; 3])>,
    ) -> Vec<VacuumCandidate> {
        let mut out = Vec::new();
        if self.next_due_ms().is_none_or(|t| t > until_ms) {
            self.skip_to(until_ms);
            return out;
        }
        let mut drops = drops.into_iter().peekable();
        if drops.peek().is_none() {
            self.skip_to(until_ms);
            return out;
        }
        // 少量箱子时，对紧凑坐标表顺扫比为每个掉落查询最多八个哈希桶便宜。
        let small =
            self.chunks.len() <= 64 && self.chunks.values().map(Vec::len).sum::<usize>() <= 64;
        let mut direct = Vec::new();
        if small {
            for chest in self.chunks.values().flatten() {
                if next(chest.first, self.through).is_some_and(|at| at <= until_ms) {
                    direct.push((chest.pos, chest));
                }
            }
        }
        for (id, point) in drops {
            if !point.iter().all(|v| v.is_finite()) {
                continue;
            }
            let tile = point.map(|v| v.floor() as i64);
            let near =
                |pos: Cell| (0..3).all(|a| tile[a].abs_diff(i64::from(pos[a])) <= RANGE as u64);
            let mut emit = |c: &Chest| {
                let mut due = next(c.first, self.through);
                while let Some(t) = due.filter(|&t| t <= until_ms) {
                    out.push(VacuumCandidate {
                        chest: c.pos,
                        drop_id: id,
                        pulse: t / PERIOD,
                        now_ms: t,
                        range: RANGE,
                        allow: c.allow.clone(),
                    });
                    due = t.checked_add(PERIOD);
                }
            };
            if small {
                for &(pos, c) in &direct {
                    if near(pos) {
                        emit(c);
                    }
                }
                continue;
            }
            // 每轴 13 格最多覆盖两个 16 格区块。用世界的向下取整处理负坐标。
            let p = point.map(|v| v.floor() as i32);
            let lo = block(p.map(|v| v.saturating_sub(RANGE))).chunk();
            let hi = block(p.map(|v| v.saturating_add(RANGE))).chunk();
            for x in lo.x..=hi.x {
                for y in lo.y..=hi.y {
                    for z in lo.z..=hi.z {
                        if let Some(group) = self.chunks.get(&ChunkPos::new(x, y, z)) {
                            for chest in group {
                                if near(chest.pos) {
                                    emit(chest);
                                }
                            }
                        }
                    }
                }
            }
        }
        out.sort_unstable_by_key(|c| (c.now_ms, c.chest, c.drop_id));
        self.skip_to(until_ms);
        out
    }
}
