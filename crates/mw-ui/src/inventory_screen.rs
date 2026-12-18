//! 背包界面：主背包、快捷栏和合成格。合成格为 2×2（随身）或 3×3（工作台）。

use mw_items::expand::UPGRADE_SLOTS;
use mw_items::player::{HOTBAR, PLAYER_SLOTS};
use mw_items::transfer::quick_move_within;
use mw_items::{
    Cursor, Grid, Inventory, ItemId, ItemRegistry, ItemStack, PlayerInv, RecipeRegistry,
};

use crate::action::UiAction;
use crate::draw::{Align, DrawList, Rect};
use crate::grid_buttons;
use crate::input::{Button, Key, UiEvent};
use crate::inventory_layout::layout;
use crate::slot_view::{draw_locks, draw_pointer, draw_slots};
use crate::slots::{Containers, Region, SlotEvent, SlotPanel, Target};
use crate::theme::*;
use crate::widgets::panel;
use crate::Data;

pub struct InventoryScreen {
    pub grid: Grid,
    pub panel: SlotPanel,
    rect: Rect,
    size: (f32, f32),
    dim: usize,
    key: (usize, usize),
    title: &'static str,
}

struct Ctx<'a> {
    reg: &'a ItemRegistry,
    spill: Vec<ItemStack>,
    player: &'a mut PlayerInv,
    grid: &'a mut Grid,
    recipes: &'a RecipeRegistry,
}

impl Ctx<'_> {
    /// Shift 点击扩容部件时直接装上。装上了返回真。
    fn equip(&mut self, reg: &ItemRegistry, index: usize) -> bool {
        let Some(s) = self.player.inv.get(index) else {
            return false;
        };
        let slots = (0..UPGRADE_SLOTS)
            .filter(|&i| self.player.upgrade_allows(reg, i, s.item))
            .collect::<Vec<_>>();
        let (inv, slots): (&mut Inventory, Vec<usize>) = if !slots.is_empty() {
            (&mut self.player.upgrades, slots)
        } else if self.player.back_allows(reg, s.item) {
            (&mut self.player.back, vec![0])
        } else {
            return false;
        };
        let Some(&free) = slots.iter().find(|&&i| inv.get(i).is_none()) else {
            return false;
        };
        inv.set(free, Some(s.with_count(1)));
        self.player
            .inv
            .set(index, (s.count > 1).then(|| s.with_count(s.count - 1)));
        self.changed();
        true
    }
}

impl Containers for Ctx<'_> {
    fn parts(&mut self, region: Region) -> Option<(&mut Inventory, &mut Cursor)> {
        match region {
            Region::Player => Some((&mut self.player.inv, &mut self.player.cursor)),
            Region::Grid => Some((&mut self.grid.cells, &mut self.player.cursor)),
            Region::Upgrade => Some((&mut self.player.upgrades, &mut self.player.cursor)),
            Region::Back => Some((&mut self.player.back, &mut self.player.cursor)),
            Region::Off => Some((&mut self.player.off, &mut self.player.cursor)),
            Region::Pack => Some((&mut self.player.pack, &mut self.player.cursor)),
            _ => None,
        }
    }

    fn cursor(&mut self) -> &mut Cursor {
        &mut self.player.cursor
    }

    fn allows(&self, t: Target, item: ItemId) -> bool {
        match t.region {
            Region::Result => false,
            Region::Upgrade => self.player.upgrade_allows(self.reg, t.index, item),
            Region::Back => self.player.back_allows(self.reg, item),
            Region::Pack => self.player.pack_allows(self.reg, item),
            _ => true,
        }
    }

    fn changed(&mut self) {
        self.spill.extend(self.player.sync(self.reg));
    }

    fn quick_move(&mut self, reg: &ItemRegistry, t: Target) {
        match t.region {
            Region::Player => {
                if self.equip(reg, t.index) {
                    return;
                }
                let to = if t.index < HOTBAR {
                    HOTBAR..self.player.inv.len()
                } else {
                    0..HOTBAR
                };
                quick_move_within(reg, &mut self.player.inv, t.index, to);
            }
            Region::Upgrade | Region::Back | Region::Pack | Region::Off => {
                let inv = match t.region {
                    Region::Upgrade => &mut self.player.upgrades,
                    Region::Back => &mut self.player.back,
                    Region::Off => &mut self.player.off,
                    _ => &mut self.player.pack,
                };
                if let Some(s) = inv.get(t.index) {
                    let rest = self.player.inv.insert(reg, s);
                    inv.set(t.index, rest);
                }
            }
            Region::Grid => {
                if let Some(s) = self.grid.cells.get(t.index) {
                    let rest = self.player.inv.insert(reg, s);
                    self.grid.cells.set(t.index, rest);
                }
            }
            _ => {}
        }
    }

    fn take_result(&mut self, reg: &ItemRegistry, all: bool) {
        if all {
            self.grid
                .craft_all_into(reg, self.recipes, &mut self.player.inv);
            return;
        }
        let Some(out) = self.grid.preview(self.recipes) else {
            return;
        };
        let cur = &mut self.player.cursor;
        let fits = match cur.0 {
            None => true,
            Some(c) => c.item == out.item && c.count + out.count <= reg.max_stack(c.item),
        };
        if fits {
            self.grid.craft_once(self.recipes);
            cur.0 = Some(ItemStack::new(
                out.item,
                cur.0.map_or(0, |c| c.count) + out.count,
            ));
        }
    }
}

impl InventoryScreen {
    /// `dim` 为合成格边长，2 或 3。`size` 为界面逻辑尺寸。
    pub fn new(size: (f32, f32), dim: usize) -> Self {
        let dim = dim.clamp(2, 3);
        let l = layout(size, dim, PLAYER_SLOTS, 0);
        Self {
            grid: Grid::new(dim, dim),
            panel: SlotPanel::new(l.slots),
            rect: l.rect,
            size,
            dim,
            key: (PLAYER_SLOTS, 0),
            title: if dim == 2 { "随身" } else { "工作台" },
        }
    }

    /// 背带或收纳包变化后重排格子，保留指针和拖动状态。
    fn relayout(&mut self, reg: &ItemRegistry, player: &PlayerInv) {
        let key = (player.capacity(reg), player.pack_slots(reg));
        if key != self.key {
            let l = layout(self.size, self.dim, key.0, key.1);
            self.panel.slots = l.slots;
            self.rect = l.rect;
            self.key = key;
        }
    }

    pub(crate) fn current_layout(
        &self,
        reg: &ItemRegistry,
        player: &PlayerInv,
    ) -> crate::inventory_layout::Layout {
        layout(
            self.size,
            self.dim,
            player.capacity(reg),
            player.pack_slots(reg),
        )
    }

    pub fn event(&mut self, ev: &UiEvent, data: &Data, player: &mut PlayerInv) -> Vec<UiAction> {
        if matches!(ev, UiEvent::Key(Key::Inventory | Key::Escape)) {
            let mut actions = self.close(data.items, player);
            actions.push(UiAction::Closed);
            return actions;
        }
        self.relayout(data.items, player);
        if let UiEvent::Press {
            button: Button::Left,
            ..
        } = ev
        {
            let l = self.current_layout(data.items, player);
            if let Some(actions) =
                grid_buttons::press(&l, self.panel.pointer, &mut self.grid, data.items, player)
            {
                return actions;
            }
        }
        let mut ctx = Ctx {
            reg: data.items,
            spill: Vec::new(),
            player,
            grid: &mut self.grid,
            recipes: data.recipes,
        };
        let mut actions = Vec::new();
        for e in self.panel.event(ev, data.items, &mut ctx) {
            match e {
                SlotEvent::Dropped(s) => actions.push(UiAction::Drop(s)),
                SlotEvent::Sort
                    if matches!(
                        ev,
                        UiEvent::Press {
                            button: Button::Middle,
                            ..
                        }
                    ) =>
                {
                    ctx.player.sort_main(data.items)
                }
                SlotEvent::ToggleLock(i) => ctx.player.toggle_lock(i),
                _ => {}
            }
        }
        actions.extend(ctx.spill.into_iter().map(UiAction::Drop));
        actions
    }

    /// 关闭时把合成格和指针上的物品还给背包，放不下的丢出。
    pub fn close(&mut self, reg: &ItemRegistry, player: &mut PlayerInv) -> Vec<UiAction> {
        let mut left = Vec::new();
        for i in 0..self.grid.cells.len() {
            left.extend(self.grid.cells.take_from(i, u32::MAX));
        }
        left.extend(player.cursor.0.take());
        left.into_iter()
            .filter_map(|s| player.give(reg, s))
            .map(UiAction::Drop)
            .collect()
    }

    pub fn draw(&self, data: &Data, player: &PlayerInv, out: &mut DrawList) {
        let reg = data.items;
        let l = layout(
            self.size,
            self.dim,
            player.capacity(reg),
            player.pack_slots(reg),
        );
        let mut view = self.panel.clone();
        view.slots = l.slots.clone();
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        panel(out, l.rect, self.title);
        out.text(
            l.arrow.0,
            l.arrow.1,
            "→",
            TITLE_SIZE,
            TEXT_DIM,
            Align::Center,
        );
        grid_buttons::draw(out, &l, self.panel.pointer);
        for (x, y, text) in &l.labels {
            out.text(*x, *y, *text, TITLE_SIZE - 2.0, TEXT_DIM, Align::Left);
        }
        let preview = self.grid.preview(data.recipes);
        let stack_at = |t: Target| match t.region {
            Region::Player => player.inv.get(t.index),
            Region::Grid => self.grid.cells.get(t.index),
            Region::Result => preview,
            Region::Upgrade => player.upgrades.get(t.index),
            Region::Back => player.back.get(t.index),
            Region::Off => player.off.get(t.index),
            Region::Pack => player.pack.get(t.index),
            Region::Machine => None,
        };
        draw_slots(out, reg, &view, &stack_at, &|t| {
            t.region == Region::Player && t.index == player.selected
        });
        draw_locks(out, &view, &player.locked);
        draw_pointer(out, reg, &view, player.cursor, &stack_at, self.size);
    }
}
