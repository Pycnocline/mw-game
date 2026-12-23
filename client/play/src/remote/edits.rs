//! 每个待核对格子保留一份权威基线。有序叠加纯显示预测，不写本地背包或生成掉落。
//!
//! 豁免说明（#1398）：远程联机局下 `Host::Remote` 不建本地模拟与地形域状态，这里的
//! `set_block` / `set_block_with` 只维护客户端缓存区块上的临时预测显示与回滚；权威写入
//! 与区块修订全部由远端服务端经地形域提交。

use crate::VoxelGame;
use mw_world::{BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos};
use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroU64,
};

/// 带朝向的放置：服务端按被点击的方块、命中面和放置环境选状态族变体（楼梯、台阶、朝向方块）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RemoteClick {
    /// 被点击方块的世界坐标；放置位置是它 `face` 面的相邻格。
    pub pos: [i32; 3],
    /// 命中面，0 为 +x、1 为 -x、2 为 +y、3 为 -y、4 为 +z、5 为 -z。
    pub face: u8,
    /// 放置环境编码，`Placement::to_code`。
    pub look: u8,
}

struct Predicted {
    click: Option<RemoteClick>,
    key: Option<NonZeroU64>,
    pos: BlockPos,
    block: BlockId,
    awaiting_snapshot: bool,
}

#[derive(Default)]
pub(crate) struct Edits {
    pub(super) collision: Option<BTreeSet<ChunkPos>>,
    baseline: BTreeMap<BlockPos, BlockId>,
    pending: Vec<Predicted>,
    pub(super) sync: super::inv::Sync,
    /// 要原样发给服务端的命令行。
    lines: Vec<String>,
    /// 服务端给的远景取样参数：种子、生成器版本、是否超平坦。
    pub(crate) far: Option<(i64, u32, bool)>,
}

impl Edits {
    pub(super) fn install(&mut self, pos: ChunkPos, chunk: &mut Chunk) {
        if let Some(waiting) = &mut self.collision {
            waiting.remove(&pos);
        }
        self.pending
            .retain(|p| p.pos.chunk() != pos || !p.awaiting_snapshot);
        self.baseline.retain(|p, _| p.chunk() != pos);
        for e in self.pending.iter().filter(|p| p.pos.chunk() == pos) {
            self.baseline
                .entry(e.pos)
                .or_insert_with(|| chunk.get(e.pos.local()));
            chunk.set(e.pos.local(), e.block);
        }
    }

    /// 换维度：旧维度的预测与基线不属于新维度，不能重放到新区块上。
    pub(super) fn clear_scene(&mut self) {
        self.pending.clear();
        self.baseline.clear();
    }

    fn replay(&mut self, pos: BlockPos) -> Option<BlockId> {
        self.pending
            .iter()
            .rev()
            .find(|p| p.pos == pos)
            .map(|p| p.block)
            .or_else(|| self.baseline.remove(&pos))
    }
}

impl VoxelGame {
    pub(crate) fn push_remote_line(&mut self, line: String) {
        if let Some(edits) = self.remote_edits.as_mut() {
            edits.lines.push(line);
        }
    }

    /// 记下服务端给的世界种子，远处地形和俯视地图靠它。
    pub fn set_remote_far(&mut self, far: Option<(i64, u32, bool)>) {
        if let Some(edits) = self.remote_edits.as_mut() {
            edits.far = far;
        }
    }

    /// 取走要发给服务端的命令行。
    pub fn take_remote_lines(&mut self) -> Vec<String> {
        let edits = self.remote_edits.as_mut();
        edits.map_or_else(Vec::new, |e| std::mem::take(&mut e.lines))
    }

    pub(crate) fn predict_remote_edit(&mut self, pos: BlockPos, block: BlockId) -> bool {
        self.predict_remote_place(pos, block, None)
    }

    /// 同 [`Self::predict_remote_edit`]，放置时带上点击信息：有它就发带朝向的 `UseBlock`，否则发 `PlaceBlock`。
    pub(crate) fn predict_remote_place(
        &mut self,
        pos: BlockPos,
        block: BlockId,
        click: Option<RemoteClick>,
    ) -> bool {
        if !self.remote_ready() {
            return false;
        }
        let Some(previous) = self.block(pos) else {
            return false;
        };
        if previous == block {
            return false;
        }
        let Some(edits) = &mut self.remote_edits else {
            return false;
        };
        if edits.pending.len() >= 128 {
            return false;
        }
        edits.baseline.entry(pos).or_insert(previous);
        edits.pending.push(Predicted {
            click,
            key: None,
            pos,
            block,
            awaiting_snapshot: false,
        });
        self.set_block(pos, block);
        self.dim.streamer.mark_interactive(pos);
        true
    }

    /// 按本帧本地操作顺序提交。失败只移除该次显示，保留尚未确认的同格后续操作。
    pub fn send_remote_edits(
        &mut self,
        mut send: impl FnMut(BlockPos, &str, Option<RemoteClick>) -> Option<NonZeroU64>,
    ) {
        let Some(edits) = &mut self.remote_edits else {
            return;
        };
        let mut failed = BTreeSet::new();
        edits.pending.retain_mut(|e| {
            if e.key.is_none() {
                e.key = self
                    .registry
                    .def(e.block)
                    .and_then(|def| send(e.pos, &def.name, e.click));
                if e.key.is_none() {
                    failed.insert(e.pos);
                    return false;
                }
            }
            true
        });
        for pos in failed {
            if let Some(block) = edits.replay(pos) {
                self.dim
                    .streamer
                    .world_mut()
                    .set_block_with(pos, block, &*self.registry);
                self.dim.streamer.mark_interactive(pos);
            }
        }
    }

    /// 成功或结果不明均等待下一份服务端基线，禁止依当前方块猜测操作结论。
    pub fn await_remote_snapshot(&mut self, key: NonZeroU64) {
        if let Some(e) = self
            .remote_edits
            .as_mut()
            .and_then(|s| s.pending.iter_mut().find(|e| e.key == Some(key)))
        {
            e.awaiting_snapshot = true;
        }
    }

    /// 仅供确知未发送或原号未执行的预测。已终结、重复或迟到的通知没有副作用。
    pub fn reject_remote_edit(&mut self, key: NonZeroU64) {
        let Some(edits) = &mut self.remote_edits else {
            return;
        };
        let Some(index) = edits
            .pending
            .iter()
            .position(|e| e.key == Some(key) && !e.awaiting_snapshot)
        else {
            return;
        };
        let pos = edits.pending.remove(index).pos;
        if let Some(block) = edits.replay(pos) {
            self.set_block(pos, block);
            self.dim.streamer.mark_interactive(pos);
        }
    }

    /// 撤权后立即撤销相应碰撞和预测显示。迟到回执不能复活旧格。
    pub fn forget_remote_chunk(&mut self, pos: ChunkPos) {
        let needs = self.remote_collision().contains(&pos);
        let Some(edits) = &mut self.remote_edits else {
            return;
        };
        edits.pending.retain(|e| e.pos.chunk() != pos);
        edits.baseline.retain(|p, _| p.chunk() != pos);
        if let Some(waiting) = &mut edits.collision {
            if needs {
                waiting.insert(pos);
            }
        }
        self.dim.streamer.revoke(pos);
    }
}
