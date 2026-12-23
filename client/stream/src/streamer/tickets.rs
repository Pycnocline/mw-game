//! 加载票保活集合：只保持区块常驻与局部模拟，不在玩家视野或观察点内时不生成网格。
//!
//! 与 [`super::watch`] 的 `set_hold` 区分：`set_hold` 面向正在查看或施工的区块（保活且建网格），
//! 本模块面向加载票区块（保活不建网格；玩家走近进入视野后再自动补建网格，远离期间修改过的
//! 已网格化区块也会记入待重建集合，回到视野后重新生成网格）。

use super::ChunkStreamer;
use mw_coord::{delta, gap_sq, Coord};
use mw_world::ChunkPos;
use std::collections::BTreeSet;

/// `p` 是否在以 `center` 为中心的水平圆和上下层内，半径单位为区块。
pub(super) fn inside(p: ChunkPos, center: ChunkPos, radius_h: i32, radius_v: i32) -> bool {
    let rh = i64::from(radius_h);
    gap_sq(p.x, center.x) + gap_sq(p.z, center.z) <= rh * rh
        && delta(p.y, center.y).abs() <= radius_v
}

#[derive(Default)]
pub(super) struct Tickets {
    forced: BTreeSet<ChunkPos>,
    stale_mesh: BTreeSet<ChunkPos>,
}

impl ChunkStreamer {
    /// 设置当前所有由加载票保活的区块集合（完整替换；空集合即清空）。
    pub fn set_tickets(&mut self, chunks: impl IntoIterator<Item = ChunkPos>) {
        let next: BTreeSet<ChunkPos> = chunks.into_iter().collect();
        if next != self.tickets.forced {
            self.tickets.stale_mesh.retain(|p| next.contains(p));
            self.tickets.forced = next;
            self.planned_at = ChunkPos::new(Coord::MIN, 0, 0);
        }
    }

    /// `p` 是否被加载票保活。
    pub(super) fn is_ticketed(&self, p: ChunkPos) -> bool {
        self.tickets.forced.contains(&p)
    }

    /// 记录被跳过的视野外加载票脏块，待玩家回到可见范围时重新排队网格化。
    pub(super) fn note_stale_ticket_mesh(&mut self, p: ChunkPos) {
        if self.is_ticketed(p) {
            self.tickets.stale_mesh.insert(p);
        }
    }

    /// `p` 是否在玩家自身加载视野圆与垂直层内（不含观察点、工地 `set_hold` 或加载票）。
    pub(super) fn within_view(&self, p: ChunkPos, slack: i32) -> bool {
        inside(
            p,
            self.center,
            self.cfg.radius_h + slack,
            self.cfg.radius_v + slack,
        )
    }

    /// `p` 是否处于需要渲染网格的范围（玩家视野、观察点或 `set_hold` 留住区）。
    pub(super) fn needs_mesh(&self, p: ChunkPos) -> bool {
        let slack = self.loader.hysteresis;
        self.within_view(p, slack) || self.watched(p, slack)
    }

    /// 请求加载尚未驻留的加载票区块（不受玩家视距限制，但不加入网格队列）。
    pub(super) fn request_ticketed(&mut self) {
        let budget = self.max_generating().saturating_sub(self.generating.len());
        if budget == 0 {
            return;
        }
        let waiting: Vec<ChunkPos> = self
            .tickets
            .forced
            .iter()
            .filter(|p| !self.world.is_loaded(**p) && !self.generating.contains(p))
            .take(budget)
            .copied()
            .collect();
        for pos in waiting {
            self.request_chunk(pos);
        }
    }

    /// 玩家移动后，此前仅由加载票保活（未建网格）或远离期间改过脏标的区块重新入队网格化。
    pub(super) fn queue_visible_ticketed(&mut self) {
        if self.tickets.forced.is_empty() && self.tickets.stale_mesh.is_empty() {
            return;
        }
        let mut ready = Vec::new();
        for &p in &self.tickets.forced {
            if !self.world.is_loaded(p) || !self.needs_mesh(p) {
                continue;
            }
            let unmeshed = !self.live.contains(&p) && !self.latest.contains_key(&p);
            let stale = self.tickets.stale_mesh.contains(&p);
            if unmeshed || stale {
                ready.push(p);
            }
        }
        for p in &ready {
            self.tickets.stale_mesh.remove(p);
        }
        self.wanting_mesh.extend(ready);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::StreamConfig;
    use mw_world::{BlockDef, BlockPos, Chunk, ChunkSource, FaceCullMesher, LocalPos, Registry};
    use std::sync::Arc;

    struct SolidSrc;
    impl ChunkSource for SolidSrc {
        fn generate(&self, _pos: ChunkPos) -> Chunk {
            let mut c = Chunk::default();
            c.set(LocalPos::new(1, 1, 1), mw_world::BlockId(1));
            c
        }
    }

    #[test]
    fn ticketed_far_chunk_stays_loaded_without_meshing_until_player_approaches() {
        let mut reg = Registry::new();
        reg.register(BlockDef::solid("base:stone", 1)).unwrap();
        let cfg = StreamConfig {
            threads: 2,
            radius_h: 2,
            radius_v: 1,
            ..StreamConfig::default()
        };
        let mut s = ChunkStreamer::new(
            Arc::new(SolidSrc),
            Arc::new(reg),
            Arc::new(FaceCullMesher),
            cfg,
        );
        let home = BlockPos::new(8, 8, 8);
        let far_chunk = ChunkPos::new(20, 0, 0);
        let far_eye = BlockPos::new(20 * 16 + 8, 8, 8);

        s.set_tickets([far_chunk]);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        let mut loaded = false;
        let mut ever_meshed_far = false;
        while std::time::Instant::now() < deadline {
            let u = s.update(home);
            if u.meshes
                .iter()
                .any(|m| m.key == [i64::from(far_chunk.x), 0, 0])
            {
                ever_meshed_far = true;
            }
            if s.world().is_loaded(far_chunk) && s.is_idle() {
                loaded = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(loaded, "远端加载票区块应保持驻留");
        assert!(!ever_meshed_far, "视野外加载票区块不应生成渲染网格");
        assert!(
            !s.is_chunk_meshed(far_chunk),
            "视野外加载票区块不应标记已网格化"
        );

        // 玩家走近远端票据区块后，自动补建网格。
        let mut first_rev = None;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        let mut meshed = false;
        while std::time::Instant::now() < deadline {
            let u = s.update(far_eye);
            if let Some(m) = u
                .meshes
                .iter()
                .find(|m| m.key == [i64::from(far_chunk.x), 0, 0])
            {
                first_rev = Some(m.revision);
            }
            if s.is_chunk_meshed(far_chunk) && first_rev.is_some() {
                meshed = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(
            meshed,
            "玩家走近后应补建之前保活未建网格的区块 (meshed={}, first_rev={first_rev:?}, stats={:?})",
            s.is_chunk_meshed(far_chunk),
            s.stats()
        );

        // 玩家走远后修改该已网格化票据区块：远离期间不重网格，回来后重新生成新版本网格。
        let mut meshed_while_away = false;
        for _ in 0..20 {
            let u = s.update(home);
            if u.meshes
                .iter()
                .any(|m| m.key == [i64::from(far_chunk.x), 0, 0])
            {
                meshed_while_away = true;
            }
        }
        s.world_mut()
            .set_block(BlockPos::new(20 * 16 + 2, 1, 1), mw_world::BlockId(1));
        for _ in 0..20 {
            std::thread::sleep(std::time::Duration::from_millis(1));
            let u = s.update(home);
            if u.meshes
                .iter()
                .any(|m| m.key == [i64::from(far_chunk.x), 0, 0])
            {
                meshed_while_away = true;
            }
        }
        assert!(!meshed_while_away, "远离期间改动有票区块不应触发网格任务");
        let mut rebuilt_rev = None;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        let mut rebuilt = false;
        while std::time::Instant::now() < deadline {
            let u = s.update(far_eye);
            if let Some(m) = u
                .meshes
                .iter()
                .find(|m| m.key == [i64::from(far_chunk.x), 0, 0])
            {
                rebuilt_rev = Some(m.revision);
            }
            if rebuilt_rev.is_some_and(|r| r > first_rev.unwrap()) {
                rebuilt = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(rebuilt, "回到视野后应重建远离期间被修改的票据区块网格");

        // 撤票并走回出生点，远端区块正常卸载。
        s.set_tickets([]);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        let mut unloaded = false;
        while std::time::Instant::now() < deadline {
            let _ = s.update(home);
            if !s.world().is_loaded(far_chunk) {
                unloaded = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(unloaded, "撤票且离开视野后应正常卸载");
    }
}
