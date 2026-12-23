//! 砂床的单机接线：右键打开砂床，挖槽，用背包里的铜锭和锡矿浇一炉。规则在 `mw-casting`。
//!
//! 砂床按维度各存一份；手艺跟着玩家走，换维度时一起带过去。砂床旁边要有篝火才化得开铜。
//! 联机时的接线在 `remote/casting.rs`，料和铸件由服务端办。

use crate::game::VoxelGame;
use crate::saving::Saving;
use crate::survival::{Mode, Survival};
pub use mw_casting as rules;
use mw_casting::{Bed, Beds, Cell, Pour, COPPER, DOMAIN, MAX_TIN, TIN};
use mw_items::{ItemRegistry, ItemStack};
use mw_sandbox::campfire::is_campfire;
use mw_sandbox::casting_bed::CASTING_BED;
use mw_save::StateStore;
use mw_world::{BlockPos, BlockRegistry, Registry, WorldEvent};

/// 玩家在砂床窗口里做的一件事。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CastingEdit {
    /// 挖开或填回一格。
    Dig(Cell, bool),
    /// 换一套铸模。
    Layout(usize),
    /// 每炉放几份锡。
    Tin(u32),
    /// 抹平。
    Smooth,
    /// 照手艺簿摆好当前这套铸模。
    Recall,
}

/// 开不了炉的原因，值是提示的语言键。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CastingBlock {
    /// 旁边没有篝火。
    NoFire,
    /// 铜或锡不够。
    NoMetal,
}

fn key(p: BlockPos) -> [i32; 3] {
    [p.x, p.y, p.z]
}

/// 读本维度的砂床；读不出时记一行，从平的开始。
pub(crate) fn open(saving: Option<&Saving>) -> Beds {
    let read = saving.map(|s| s.with_store(|st| st.read_state(DOMAIN)));
    let beds = match read {
        Some(Ok(Some(bytes))) => Beds::decode(&bytes),
        Some(Err(e)) => Err(e.to_string()),
        _ => Ok(Beds::default()),
    };
    beds.unwrap_or_else(|e| {
        eprintln!("存档里的砂床读不出：{e}，从平的砂床开始");
        Beds::default()
    })
}

/// 写本维度的砂床，什么都没有就删掉这个域。
pub(crate) fn save(beds: &Beds, store: &mut dyn StateStore) -> Result<(), String> {
    if beds.is_empty() {
        store.remove_state(DOMAIN)
    } else {
        store.write_state(DOMAIN, &beds.encode())
    }
    .map_err(|e| e.to_string())
}

/// 砂床被拆掉，挖好的槽跟着没了。
pub(crate) fn on_events(beds: &mut Beds, registry: &Registry, events: &[WorldEvent]) {
    if beds.is_empty() {
        return;
    }
    let bed = registry.lookup(CASTING_BED);
    for e in events {
        if let WorldEvent::BlockChanged { pos, old, new } = *e {
            if Some(old) == bed && old != new {
                beds.remove(key(pos));
            }
        }
    }
}

/// 背包里能给一炉用的铜和锡，各几份。
fn stock(items: &ItemRegistry, s: &Survival<'_>) -> [u32; 2] {
    [COPPER, TIN].map(|k| items.id(k).map_or(0, |id| s.inv.inv.count(id)))
}

impl VoxelGame {
    /// 当前游戏时刻，毫秒。
    pub fn clock_ms(&self) -> u64 {
        self.dim.simulation.now_ms()
    }

    /// 取走本帧右键打开的砂床位置。
    pub fn take_casting_request(&mut self) -> Option<BlockPos> {
        self.utility.casting.take()
    }

    /// `at` 是不是砂床。
    pub fn is_casting_bed(&self, at: BlockPos) -> bool {
        self.block(at)
            .is_some_and(|id| self.registry().lookup(CASTING_BED) == Some(id))
    }

    /// `at` 处的砂床。
    pub fn casting_bed(&self, at: BlockPos) -> Bed {
        self.dim.casting.get(key(at))
    }

    /// 会不会照手艺簿摆这套铸模。
    pub fn casting_learned(&self, layout: usize) -> bool {
        self.dim.casting.learned(layout).is_some()
    }

    /// 改砂床。没有变化时返回假。
    pub fn edit_casting(&mut self, at: BlockPos, edit: CastingEdit) -> bool {
        if !self.is_casting_bed(at) {
            return false;
        }
        let mut bed = self.casting_bed(at);
        let old = bed.clone();
        match edit {
            CastingEdit::Dig(cell, open) => {
                bed.dig(cell, open);
            }
            CastingEdit::Layout(i) => {
                bed.select(i);
            }
            CastingEdit::Tin(n) => bed.tin = n.min(MAX_TIN),
            CastingEdit::Smooth => bed.smooth(),
            CastingEdit::Recall => {
                return self.dim.casting.recall(key(at), bed.layout_index())
                    && self.casting_bed(at) != old
            }
        }
        let changed = bed != old;
        self.dim.casting.set(key(at), bed);
        changed
    }

    /// 现在为什么开不了炉；能开返回 `None`。
    pub fn casting_block(&self, at: BlockPos, s: &Survival<'_>) -> Option<CastingBlock> {
        let near = (-1..=1).flat_map(|x| (-1..=1).map(move |z| [x, 0, z]));
        let fire = near.map(|d| at.offset(d)).any(|p| {
            self.block(p)
                .and_then(|id| self.registry().def(id))
                .is_some_and(|d| is_campfire(&d.name))
        });
        if !fire {
            return Some(CastingBlock::NoFire);
        }
        let bed = self.casting_bed(at);
        let [copper, tin] = stock(s.items, s);
        let short = copper < bed.layout().copper || tin < bed.tin;
        (short && s.mode != Mode::Creative).then_some(CastingBlock::NoMetal)
    }

    /// 开炉。铸成才扣铜锡、发铸件并记住手艺；没铸成全部回炉，背包不变。
    pub fn pour_casting(
        &mut self,
        at: BlockPos,
        s: &mut Survival<'_>,
    ) -> Result<Pour, CastingBlock> {
        if let Some(why) = self.casting_block(at, s) {
            return Err(why);
        }
        let bed = self.casting_bed(at);
        let out = self.dim.casting.pour(key(at));
        // 联机时料和铸件由服务端办，本机只照同一套规则播结果。
        if self.is_remote_casting() {
            self.send_casting(at, true);
            return Ok(out);
        }
        if !out.done() {
            return Ok(out);
        }
        if s.mode != Mode::Creative {
            for (item, n) in [(COPPER, bed.layout().copper), (TIN, bed.tin)] {
                if let Some(id) = s.items.id(item) {
                    s.inv.inv.remove(id, n);
                }
            }
        }
        for item in bed.layout().molds.iter().filter_map(|m| m.item) {
            let Some(id) = s.items.id(item) else { continue };
            if let Some(left) = s.inv.give(s.items, ItemStack::new(id, 1)) {
                let p = self.player.body.pos;
                let max = s.items.max_stack(left.item);
                self.drop_item(
                    (p + glam::DVec3::Y * 0.5).as_vec3().to_array(),
                    left,
                    max,
                    0.5,
                );
            }
        }
        Ok(out)
    }
}
