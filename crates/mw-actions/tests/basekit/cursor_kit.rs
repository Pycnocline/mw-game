//! 光标与箱格的测试辅助。

use super::World;
use mw_mod_containers::Intent as BoxIntent;
use mw_runtime::action::ResKey;

impl World {
    /// 光标上放入物品（`n` 为 0 清空），当前模式背包。
    pub fn set_cursor(&mut self, id: u64, item: &str, n: u32) {
        let mut core = self.players.core(id).unwrap().clone();
        core.active_mut().cursor.0 = (n > 0).then(|| self.stack(item, n));
        self.players.insert(id, core, 0);
    }

    /// 光标内容：物品名与件数。
    pub fn cursor(&self, id: u64) -> Option<(String, u32)> {
        let c = self.players.core(id)?.active().cursor.0?;
        Some((self.reg.get(c.item).key.clone(), c.count))
    }

    /// 把箱子某格直接设成指定内容（`n` 为 0 清空），不走账。
    pub fn set_chest_slot(&mut self, pos: [i32; 3], slot: u32, item: &str, n: u32) {
        let now = self.chests.get(pos).unwrap().keyed()[slot as usize].clone();
        let to = (n > 0).then(|| (ResKey::plain(item), n));
        self.apply_box(BoxIntent::Swap {
            pos,
            slot,
            from: now,
            to,
            expect: None,
        });
    }

    /// 箱子某格内容：物品名与件数。
    pub fn chest_slot(&self, pos: [i32; 3], slot: usize) -> Option<(String, u32)> {
        let s = self.chests.get(pos)?.slots()[slot]?;
        Some((self.reg.get(s.item).key.clone(), s.count))
    }
}
