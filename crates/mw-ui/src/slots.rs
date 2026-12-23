//! 格子交互：点击、拖动分配、Shift 快速移动。背包、合成台、机器界面共用。

use mw_items::transfer::collect_to_cursor;
use mw_items::{Cursor, Inventory, ItemId, ItemRegistry, ItemStack};

use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::slot_click::{click, finish_drag, held_count};
pub use crate::slot_ops::SlotOp;
use crate::slot_ops::{
    record, record_n, KIND_CLICK, KIND_CRAFT, KIND_LOCK, KIND_QUICK, KIND_SORT, KIND_SWAP,
    KIND_THROW,
};
use crate::ui_audio::UiSound;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    Player,
    Grid,
    Machine,
    /// 背带与增容核的升级槽。
    Upgrade,
    /// 背部槽，放收纳包。
    Back,
    /// 收纳包里的格子。
    Pack,
    /// 副手格。
    Off,
    /// 饰品槽，一格一件。
    Trinket,
    /// 护甲槽，一格一件（头盔、胸甲、护腿、靴子）。
    Armor,
    /// 合成成品格，只能取。
    Result,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub region: Region,
    pub index: usize,
}

/// 界面背后的容器。具体界面实现它，把格子映射到真实的物品容器。
pub trait Containers {
    fn parts(&mut self, region: Region) -> Option<(&mut Inventory, &mut Cursor)>;
    fn cursor(&mut self) -> &mut Cursor;
    /// 玩家能否把该物品放进这一格。输出格返回 false。
    fn allows(&self, t: Target, _item: ItemId) -> bool {
        t.region != Region::Result
    }
    /// 自带放取规则的格子在这里处理点击并返回 `true`，其余走通用的堆叠逻辑。
    fn click_slot(&mut self, _reg: &ItemRegistry, _t: Target) -> bool {
        false
    }
    /// Shift 加左键的去向。
    fn quick_move(&mut self, reg: &ItemRegistry, t: Target);
    /// 点击成品格。`all` 为真时尽量连续制作。
    fn take_result(&mut self, reg: &ItemRegistry, all: bool);
    /// 内容变化后的钩子，例如重算合成结果。
    fn changed(&mut self) {}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotEvent {
    Changed,
    /// 在面板外点击，丢出光标上的物品。
    Dropped(ItemStack),
    /// 中键点击，请求整理主背包。
    Sort,
    /// 中键点击背包格，切换该格的锁定（整理时不动）。
    ToggleLock(usize),
}

#[derive(Clone, Debug)]
pub(crate) struct Drag {
    pub(crate) button: Button,
    pub(crate) cells: Vec<Target>,
}

#[derive(Clone, Debug, Default)]
pub struct SlotPanel {
    pub slots: Vec<(Rect, Target)>,
    pub pointer: (f32, f32),
    drag: Option<Drag>,
    /// 自上次取走以来对主背包做过的操作，按发生顺序。
    pub ops: Vec<SlotOp>,
    sounds: Vec<UiSound>,
}

impl SlotPanel {
    pub fn new(slots: Vec<(Rect, Target)>) -> Self {
        Self {
            slots,
            ..Self::default()
        }
    }

    /// 取出并清空待播放的格子交互音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    pub fn hit(&self) -> Option<Target> {
        self.slots
            .iter()
            .find(|(r, _)| r.contains(self.pointer.0, self.pointer.1))
            .map(|&(_, t)| t)
    }

    /// 正在拖动分配的格子，供界面高亮。
    pub fn dragging(&self) -> &[Target] {
        self.drag.as_ref().map_or(&[], |d| &d.cells)
    }

    pub fn event(
        &mut self,
        ev: &UiEvent,
        reg: &ItemRegistry,
        ctx: &mut dyn Containers,
    ) -> Vec<SlotEvent> {
        let mut out = Vec::new();
        match *ev {
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                let hit = self.hit().filter(|t| t.region != Region::Result);
                if let (Some(d), Some(t)) = (&mut self.drag, hit) {
                    if !d.cells.contains(&t) {
                        d.cells.push(t);
                    }
                }
            }
            UiEvent::Press { button, shift } => self.press(button, shift, reg, ctx, &mut out),
            UiEvent::Release { button } => {
                if let Some(d) = self.drag.take().filter(|d| d.button == button) {
                    finish_drag(reg, ctx, &d, &mut self.ops);
                    out.push(SlotEvent::Changed);
                }
            }
            UiEvent::DoubleClick { shift: true } => {
                self.drag = None;
                if let Some(t) = self.hit().filter(|t| t.region != Region::Result) {
                    Self::move_all_same(&self.slots, reg, ctx, t, &mut self.ops);
                    self.sounds.push(UiSound::Click);
                    out.push(SlotEvent::Changed);
                }
            }
            UiEvent::DoubleClick { shift: false } => {
                self.drag = None;
                if let Some(t) = self.hit().filter(|t| {
                    !matches!(t.region, Region::Result | Region::Trinket | Region::Armor)
                }) {
                    if let Some((inv, cur)) = ctx.parts(t.region) {
                        collect_to_cursor(reg, inv, cur);
                        record(&mut self.ops, t, KIND_CLICK, 0, 2);
                        ctx.changed();
                        self.sounds.push(UiSound::Click);
                        out.push(SlotEvent::Changed);
                    }
                }
            }
            UiEvent::Key(Key::Number(n)) if (1..=9).contains(&n) => {
                if let Some(Target {
                    region: Region::Player,
                    index,
                }) = self.hit()
                {
                    if let Some((inv, _)) = ctx.parts(Region::Player) {
                        let (a, b) = (inv.get(index), inv.get(n as usize - 1));
                        inv.set(index, b);
                        inv.set(n as usize - 1, a);
                        record(
                            &mut self.ops,
                            Target {
                                region: Region::Player,
                                index,
                            },
                            KIND_SWAP,
                            n as u16 - 1,
                            0,
                        );
                        self.sounds.push(UiSound::Click);
                        out.push(SlotEvent::Changed);
                    }
                }
            }
            _ => {}
        }
        out
    }

    /// Shift+双击：把同一区域里与被点格相同的物品全部快速转移。
    fn move_all_same(
        slots: &[(Rect, Target)],
        reg: &ItemRegistry,
        ctx: &mut dyn Containers,
        t: Target,
        ops: &mut Vec<SlotOp>,
    ) {
        let Some(item) = ctx.parts(t.region).and_then(|(inv, _)| inv.get(t.index)) else {
            return;
        };
        let same: Vec<Target> = slots
            .iter()
            .map(|&(_, s)| s)
            .filter(|s| s.region == t.region)
            .filter(|s| {
                ctx.parts(s.region)
                    .and_then(|(inv, _)| inv.get(s.index))
                    .is_some_and(|x| x.same_kind(&item))
            })
            .collect();
        for s in same {
            let count = held_count(ctx, s);
            ctx.quick_move(reg, s);
            record_n(ops, s, KIND_QUICK, 0, 0, count);
        }
        ctx.changed();
    }

    fn press(
        &mut self,
        button: Button,
        shift: bool,
        reg: &ItemRegistry,
        ctx: &mut dyn Containers,
        out: &mut Vec<SlotEvent>,
    ) {
        let Some(t) = self.hit() else {
            match (button, ctx.cursor().0) {
                (Button::Middle, _) => {
                    record_n(
                        &mut self.ops,
                        Target {
                            region: Region::Player,
                            index: 0,
                        },
                        KIND_SORT,
                        0,
                        0,
                        0,
                    );
                    self.sounds.push(UiSound::Click);
                    out.push(SlotEvent::Sort)
                }
                (b, Some(c)) if c.data.is_none() => {
                    let n = if b == Button::Right { 1 } else { c.count };
                    ctx.cursor().0 = (c.count > n).then(|| c.with_count(c.count - n));
                    let at = Target {
                        region: Region::Player,
                        index: 0,
                    };
                    record_n(&mut self.ops, at, KIND_THROW, 0, 0, n);
                    self.sounds.push(UiSound::Click);
                    out.push(SlotEvent::Dropped(c.with_count(n)));
                }
                _ => {}
            }
            return;
        };
        if button == Button::Middle {
            if t.region == Region::Player {
                record(&mut self.ops, t, KIND_LOCK, 0, 0);
                out.push(SlotEvent::ToggleLock(t.index));
            }
            return;
        }
        if t.region == Region::Result {
            ctx.take_result(reg, shift);
            record(&mut self.ops, t, KIND_CRAFT, 0, u8::from(shift));
        } else if shift && button == Button::Left {
            let count = held_count(ctx, t);
            ctx.quick_move(reg, t);
            record_n(&mut self.ops, t, KIND_QUICK, 0, 0, count);
        } else if ctx.cursor().0.is_some() {
            // 手里有物品时先不动，松开时再判断是点击还是拖动分配。
            self.drag = Some(Drag {
                button,
                cells: vec![t],
            });
            return;
        } else {
            click(reg, ctx, t, button, &mut self.ops);
        }
        ctx.changed();
        self.sounds.push(UiSound::Click);
        out.push(SlotEvent::Changed);
    }
}
