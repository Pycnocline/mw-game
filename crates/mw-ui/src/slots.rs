//! 格子交互：点击、拖动分配、Shift 快速移动。背包、合成台、机器界面共用。

use mw_items::transfer::{click_left, click_right, collect_to_cursor, drag};
use mw_items::{Cursor, Inventory, ItemId, ItemRegistry, ItemStack};

use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
pub use crate::slot_ops::SlotOp;
use crate::slot_ops::{record, record_drag, record_quick};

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
struct Drag {
    button: Button,
    cells: Vec<Target>,
}

#[derive(Clone, Debug, Default)]
pub struct SlotPanel {
    pub slots: Vec<(Rect, Target)>,
    pub pointer: (f32, f32),
    drag: Option<Drag>,
    /// 自上次取走以来对主背包做过的操作，按发生顺序。
    pub ops: Vec<SlotOp>,
}

impl SlotPanel {
    pub fn new(slots: Vec<(Rect, Target)>) -> Self {
        Self {
            slots,
            ..Self::default()
        }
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
                    out.push(SlotEvent::Changed);
                }
            }
            UiEvent::DoubleClick { shift: false } => {
                self.drag = None;
                if let Some(t) = self.hit().filter(|t| t.region != Region::Result) {
                    if let Some((inv, cur)) = ctx.parts(t.region) {
                        collect_to_cursor(reg, inv, cur);
                        record(&mut self.ops, t, 0, 0, 2);
                        ctx.changed();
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
            ctx.quick_move(reg, s);
            record_quick(ops, s);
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
                (Button::Middle, _) => out.push(SlotEvent::Sort),
                (b, Some(c)) if c.data.is_none() => {
                    let n = if b == Button::Right { 1 } else { c.count };
                    ctx.cursor().0 = (c.count > n).then(|| c.with_count(c.count - n));
                    out.push(SlotEvent::Dropped(c.with_count(n)));
                }
                _ => {}
            }
            return;
        };
        if button == Button::Middle {
            if t.region == Region::Player {
                out.push(SlotEvent::ToggleLock(t.index));
            }
            return;
        }
        if t.region == Region::Result {
            ctx.take_result(reg, shift);
        } else if shift && button == Button::Left {
            ctx.quick_move(reg, t);
            record_quick(&mut self.ops, t);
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
        out.push(SlotEvent::Changed);
    }
}

fn finish_drag(reg: &ItemRegistry, ctx: &mut dyn Containers, d: &Drag, ops: &mut Vec<SlotOp>) {
    let region = d.cells[0].region;
    if d.cells.len() == 1 {
        click(reg, ctx, d.cells[0], d.button, ops);
    } else {
        let item = ctx.cursor().0.map(|c| c.item);
        let cells: Vec<usize> = d
            .cells
            .iter()
            .filter(|t| t.region == region && item.is_some_and(|i| ctx.allows(**t, i)))
            .map(|t| t.index)
            .collect();
        if let Some((inv, cur)) = ctx.parts(region) {
            drag(reg, inv, &cells, cur, d.button == Button::Right);
        }
        record_drag(ops, region, &cells, d.button == Button::Right);
    }
    ctx.changed();
}

fn click(
    reg: &ItemRegistry,
    ctx: &mut dyn Containers,
    t: Target,
    button: Button,
    ops: &mut Vec<SlotOp>,
) {
    record(ops, t, 0, 0, u8::from(button == Button::Right));
    let allowed = ctx.cursor().0.is_none_or(|c| ctx.allows(t, c.item));
    let Some((inv, cur)) = ctx.parts(t.region) else {
        return;
    };
    if t.index >= inv.len() {
        return;
    }
    if !allowed {
        // 只能取的格子：空手可取，手里是同种物品时可补满。
        match (cur.0, inv.get(t.index)) {
            (Some(c), Some(s)) if c.same_kind(&s) => {
                let n = reg.max_stack(c.item).saturating_sub(c.count).min(s.count);
                inv.take_from(t.index, n);
                cur.0 = Some(c.with_count(c.count + n));
            }
            _ => {}
        }
        return;
    }
    let slot = inv.slot_mut(t.index);
    match button {
        Button::Right => click_right(reg, slot, cur),
        _ => click_left(reg, slot, cur),
    }
}
