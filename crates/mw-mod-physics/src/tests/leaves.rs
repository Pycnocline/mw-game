//! 树叶原木支撑与分批自然枯萎的单元测试。

use crate::cells::bp;
use crate::{decode_v1, encode_v1, PhysicsRead, PhysicsState, Pos, FALL_STEP_MS};
use mw_world::{
    coord, BlockAccess, BlockDef, BlockId, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR,
};
use std::collections::BTreeSet;

struct TreeHost {
    world: World,
    reg: Registry,
    stone: BlockId,
    planks: BlockId,
    log: BlockId,
    leaves: BlockId,
    vine: BlockId,
}

impl PhysicsRead for TreeHost {
    fn block(&self, pos: Pos) -> Option<BlockId> {
        self.world.block(bp(pos))
    }

    fn registry(&self) -> &dyn BlockRegistry {
        &self.reg
    }

    fn chunk_blocks(&self, chunk: Pos) -> Option<Vec<BlockId>> {
        let at = ChunkPos::new(chunk[0], chunk[1], chunk[2]);
        self.world.chunk(at).map(|c| c.palette().to_vec())
    }
}

impl TreeHost {
    fn new(chunks_x: std::ops::RangeInclusive<i32>) -> Self {
        let mut reg = Registry::new();
        let stone = reg.register(BlockDef::solid("base:stone", 1)).unwrap();
        let planks = reg.register(BlockDef::solid("base:planks", 2)).unwrap();
        let log = reg.register(BlockDef::solid("base:log", 3)).unwrap();
        let mut leaf_def = BlockDef::solid("base:leaves", 4);
        leaf_def.opaque = false;
        let leaves = reg.register(leaf_def).unwrap();
        let mut vine_def = BlockDef::solid("base:leaf_vine", 5);
        vine_def.solid = false;
        vine_def.opaque = false;
        let vine = reg.register(vine_def).unwrap();
        let mut world = World::new();
        for x in chunks_x {
            world.insert_chunk(ChunkPos::new(coord(x), 0, 0), Chunk::default());
        }
        Self {
            world,
            reg,
            stone,
            planks,
            log,
            leaves,
            vine,
        }
    }

    fn set(&mut self, state: &mut PhysicsState, pos: Pos, id: BlockId) {
        self.world.set_block(bp(pos), id);
        state.notify_changed(self, pos);
    }

    /// 地形生成或长成的树叶：直接写进世界，不经玩家摆放。
    fn grow(&mut self, pos: Pos, id: BlockId) {
        self.world.set_block(bp(pos), id);
    }

    fn get(&self, pos: Pos) -> Option<BlockId> {
        self.world.block(bp(pos))
    }

    fn step_to(&mut self, state: &mut PhysicsState, until_ms: u64) -> Vec<(Pos, BlockId)> {
        let mut decayed = Vec::new();
        let mut target = (state.now_ms() + FALL_STEP_MS).min(until_ms);
        loop {
            let p = state.advance(self, target);
            for (pos, id) in p.sets {
                self.world.set_block(bp(pos), id);
            }
            decayed.extend(p.decayed);
            if state.now_ms() >= until_ms && p.wakes.first().is_none_or(|&w| w > until_ms) {
                break;
            }
            target = (state.now_ms() + FALL_STEP_MS).min(until_ms);
        }
        decayed
    }
}

fn covers(w: i32, r: i32, dx: i32, dz: i32) -> bool {
    let ex = (-dx).max(dx - (w - 1)).max(0);
    let ez = (-dz).max(dz - (w - 1)).max(0);
    r < 2 || ex * ex + ez * ez <= r * r + r / 2
}

#[test]
fn canopy_at_dist_6_and_2x2_trunk_stay_stable_while_supported() {
    let mut h = TreeHost::new(-1..=1);
    let mut st = PhysicsState::new();
    let mut leaves = Vec::new();
    // 模拟最宽伞冠树（最大 Manhattan 距离为 6）。
    let top = 8;
    for y in 4..=top {
        h.set(&mut st, [0, y, 0], h.log);
    }
    for (dy, r) in [(-1, 3), (0, 4), (1, 3), (2, 2), (3, 1)] {
        for dz in -r..=r {
            for dx in -r..=r {
                if covers(1, r, dx, dz) {
                    let p = [coord(dx), top + dy, coord(dz)];
                    if h.get(p) == Some(AIR) {
                        h.grow(p, h.leaves);
                        leaves.push(p);
                    }
                }
            }
        }
    }
    // 2×2 巨树干测试。
    let mut giant_leaves = Vec::new();
    for dx in 0..=1 {
        for dz in 0..=1 {
            h.set(&mut st, [10 + dx, 8, dz], h.log);
        }
    }
    for dz in -3..=4 {
        for dx in -3..=4 {
            if covers(2, 3, dx, dz) {
                let p = [coord(10 + dx), 8, coord(dz)];
                if h.get(p) == Some(AIR) {
                    h.grow(p, h.leaves);
                    giant_leaves.push(p);
                }
            }
        }
    }
    let decayed = h.step_to(&mut st, 10_000);
    assert!(decayed.is_empty(), "完整树冠不应枯萎: {decayed:?}");
    for p in leaves.into_iter().chain(giant_leaves) {
        assert_eq!(h.get(p), Some(h.leaves), "保留 {p:?}");
    }
}

#[test]
fn chopping_last_log_decays_gradually_in_multiple_batches() {
    let mut h = TreeHost::new(0..=0);
    let mut st = PhysicsState::new();
    h.set(&mut st, [5, 5, 5], h.log);
    let mut crown = Vec::new();
    for dy in -1..=1 {
        for dx in -2..=2 {
            for dz in -2..=2 {
                if dx == 0 && dy == 0 && dz == 0 {
                    continue;
                }
                let p = [5 + dx, 5 + dy, 5 + dz];
                h.grow(p, h.leaves);
                crown.push(p);
            }
        }
    }
    h.set(&mut st, [5, 5, 5], h.vine); // 垂藤不受枯萎规则影响。
    h.set(&mut st, [5, 5, 5], AIR);
    assert!(st.pending_leaves() > 0);

    let mut batches = BTreeSet::new();
    let mut saw_partial = false;
    let mut total_decayed = 0;
    for t in (60..=4200).step_by(60) {
        let p = st.advance(&h, t);
        for (pos, id) in &p.sets {
            h.world.set_block(bp(*pos), *id);
        }
        if !p.decayed.is_empty() {
            batches.insert(t);
            total_decayed += p.decayed.len();
            let remaining = crown
                .iter()
                .filter(|&&q| h.get(q) == Some(h.leaves))
                .count();
            if remaining > 0 && remaining < crown.len() {
                saw_partial = true;
            }
        }
    }
    assert!(batches.len() >= 3, "应分多批枯萎，实际批次 {batches:?}");
    assert!(saw_partial, "应存在只剩部分叶片的中间时刻");
    assert_eq!(total_decayed, crown.len());
    assert_eq!(st.pending_leaves(), 0);
}

#[test]
fn overlapping_canopies_planks_restore_replace_and_same_tick_break() {
    let mut h = TreeHost::new(0..=0);
    let mut st = PhysicsState::new();
    h.set(&mut st, [2, 5, 5], h.log);
    h.set(&mut st, [8, 5, 5], h.log);
    for x in 3..=7 {
        h.grow([x, 5, 5], h.leaves);
    }
    // 普通木板/石头不提供支撑。
    h.set(&mut st, [4, 4, 5], h.planks);
    h.set(&mut st, [5, 4, 5], h.stone);

    // 只砍左边原木：连着右边原木的叶片保留。
    h.set(&mut st, [2, 5, 5], AIR);
    assert!(h.step_to(&mut st, 4000).is_empty());
    assert_eq!(h.get([3, 5, 5]), Some(h.leaves));

    // 再砍右边原木：全部失去支撑；中途补回原木、替换石头、手挖叶片。
    h.set(&mut st, [8, 5, 5], AIR);
    assert!(st.pending_leaves() >= 5);
    h.set(&mut st, [4, 5, 5], h.stone); // 替换为石头
    h.set(&mut st, [5, 5, 5], AIR); // 模拟手挖/剪走（与枯萎并发只结算一次）
    h.set(&mut st, [8, 5, 5], h.log); // 补回右边原木：6、7 仍受支撑，3 也被 5 断开无支撑

    let decayed = h.step_to(&mut st, 8_500);
    let decayed_pos: BTreeSet<Pos> = decayed.into_iter().map(|(p, _)| p).collect();
    assert_eq!(h.get([4, 5, 5]), Some(h.stone), "替换方块保留");
    assert!(!decayed_pos.contains(&[4, 5, 5]), "替换格不结算枯萎");
    assert!(!decayed_pos.contains(&[5, 5, 5]), "已手挖格不重复结算");
    assert_eq!(h.get([6, 5, 5]), Some(h.leaves), "恢复原木的叶片保留");
    assert_eq!(h.get([7, 5, 5]), Some(h.leaves), "恢复原木的叶片保留");
    assert!(decayed_pos.contains(&[3, 5, 5]), "孤立叶片正常枯萎");
}

#[test]
fn cross_chunk_defer_save_roundtrip_and_step_size_parity() {
    let mut h = TreeHost::new(0..=1);
    let mut st = PhysicsState::new();
    h.set(&mut st, [14, 5, 5], h.log);
    h.grow([15, 5, 5], h.leaves);
    h.grow([16, 5, 5], h.leaves);
    // 卸载相邻区块：砍掉原木后不能把未加载区域当作空气而提前枯萎。
    h.world.remove_chunk(ChunkPos::new(1, 0, 0));
    h.set(&mut st, [14, 5, 5], AIR);
    assert!(
        h.step_to(&mut st, 4000).is_empty(),
        "邻区块未加载时延迟复查"
    );
    assert_eq!(h.get([15, 5, 5]), Some(h.leaves));

    // 编码往返保留待枯萎树叶队列。
    let bytes = encode_v1(&st);
    let mut restored = decode_v1(&bytes).unwrap();
    assert_eq!(restored, st);
    assert_eq!(encode_v1(&restored), bytes);
    let mut bad = bytes.clone();
    *bad.last_mut().unwrap() = 2; // 非法 scheduled 标记
    assert!(decode_v1(&bad).is_err());

    // 重新加载邻区块（无原木）：恢复后仍会分批枯萎并清空。
    let mut c1 = Chunk::default();
    c1.set(mw_world::LocalPos::new(0, 5, 5), h.leaves);
    h.world.insert_chunk(ChunkPos::new(1, 0, 0), c1);
    let mut h2 = TreeHost::new(0..=1);
    h2.world.set_block(bp([15, 5, 5]), h2.leaves);
    h2.world.set_block(bp([16, 5, 5]), h2.leaves);

    let d1 = h.step_to(&mut st, 13_000);
    let d2 = h2.step_to(&mut restored, 13_000);
    assert_eq!(d1, d2, "存读档后与连续运行一致");
    assert_eq!(d1.len(), 2);
}

#[test]
fn placed_leaves_stay_and_survive_a_save_until_broken() {
    let mut h = TreeHost::new(0..=0);
    let mut st = PhysicsState::new();
    h.set(&mut st, [5, 5, 5], h.leaves);
    h.set(&mut st, [6, 5, 5], h.leaves);
    assert!(h.step_to(&mut st, 6000).is_empty());
    let mut st = crate::decode_v1(&crate::encode_v1(&st)).unwrap();
    h.set(&mut st, [5, 6, 5], h.leaves);
    h.set(&mut st, [5, 5, 5], AIR);
    assert!(h.step_to(&mut st, 12000).is_empty());
    // 拿掉之后同一格再长出来的树叶照常枯萎。
    h.grow([5, 5, 5], h.leaves);
    // 邻格一变，这片叶子复查支撑。
    h.set(&mut st, [4, 5, 5], AIR);
    assert_eq!(h.step_to(&mut st, 18000).len(), 1);
}
