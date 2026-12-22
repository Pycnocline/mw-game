//! 控制器已经拆掉的环什么时候收走：上面还有玩家放的方块、或者还有人站着，就留着。
use crate::{furnish, wrap};
use mw_space_store::{Space, SpaceKey, Spaces};
use mw_world::{BlockRegistry, AIR};
use std::collections::BTreeMap;

/// 等着收走的环。值是上面有没有玩家放的方块，还没看过时为空。
#[derive(Debug, Default)]
pub struct Orphans(BTreeMap<SpaceKey, Option<bool>>);

impl Orphans {
    /// 现在没有控制器的是这些。重新有了控制器的不再等。
    pub fn set(&mut self, keys: impl IntoIterator<Item = SpaceKey>) {
        let old = std::mem::take(&mut self.0);
        let kept = |key| (key, old.get(&key).copied().flatten());
        self.0 = keys.into_iter().map(kept).collect();
    }

    /// 没有等着收走的。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// `key` 上的方块变了，下次重新看。
    pub fn touched(&mut self, key: SpaceKey) {
        if let Some(seen) = self.0.get_mut(&key) {
            *seen = None;
        }
    }

    /// 取出现在可以收走的。`ridden` 回答环上有没有人。每帧都可以调用，没变化时不重看方块。
    pub fn take_due(
        &mut self,
        spaces: &Spaces,
        registry: &dyn BlockRegistry,
        ridden: impl Fn(SpaceKey) -> bool,
    ) -> Vec<SpaceKey> {
        let mut due = Vec::new();
        self.0.retain(|&key, seen| {
            let built =
                *seen.get_or_insert_with(|| spaces.get(key).is_some_and(|s| built_on(s, registry)));
            let go = !built && !ridden(key);
            if go {
                due.push(key);
            }
            !go
        });
        due
    }
}

/// 环上有没有原来铺面以外的方块。只被挖过的不算。
fn built_on(space: &Space, registry: &dyn BlockRegistry) -> bool {
    let Some(mut fresh) = wrap().map(Space::looped) else {
        return true;
    };
    // 认不出原来的样子时宁可留着。
    if furnish(&mut fresh, registry).is_err() {
        return true;
    }
    let cells = space.cells();
    cells.iter().any(|&(p, b)| b != AIR && fresh.get(p) != b)
}
