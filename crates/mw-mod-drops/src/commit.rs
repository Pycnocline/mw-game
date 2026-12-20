//! 提交：把已核对的差量写进掉落物状态，不可失败。

use crate::{DropCollected, DropsStage, DropsSystem};
use mw_runtime::action::Stage;

/// 提交差量，对已核对的修订不可失败。
///
/// 差量是绝对写入：已不存在的堆、余量不小于现有件数的条目、物品表里找不到的生成都被跳过，
/// 不凭空增加物品。取走先于生成；每个取走发一个 [`DropCollected`]，下个 `tick` 发布。
/// 差量非空则域修订加一。
pub fn commit(sys: &mut DropsSystem, stage: DropsStage, now_ms: u64) {
    if stage.is_empty() {
        return;
    }
    if sys.drops.is_empty() {
        sys.now_ms = now_ms;
    }
    for (id, left) in stage.remaining() {
        let Some(d) = sys.drops.get(id).copied() else {
            continue;
        };
        if left >= d.count {
            continue;
        }
        let taken = sys.drops.take(id, d.count - left);
        sys.total_picked = sys.total_picked.saturating_add(u64::from(taken));
        sys.queued.push(DropCollected {
            item: d.item,
            count: taken,
        });
    }
    for s in stage.spawns() {
        let Some((item, data)) = sys.stack_of(&s.key) else {
            continue;
        };
        let delay = s.delay_ms as f32 / 1000.0;
        if s.scatter {
            let max = sys.max_stack_of(item);
            sys.drops
                .scatter_with(s.pos, item, data, s.count, max, delay);
        } else {
            sys.drops
                .spawn_with(s.pos, s.vel, item, data, s.count, delay);
        }
        sys.total_spawned = sys.total_spawned.saturating_add(u64::from(s.count));
    }
    sys.dirty = true;
    sys.rev += 1;
}
