//! 背包界面：主背包、快捷栏和合成格。合成格为 2×2（随身）或 3×3（工作台）。

use mw_items::player::{HOTBAR, PLAYER_SLOTS};
use mw_items::transfer::quick_move_within;
use mw_items::{
    Cursor, Grid, Inventory, ItemId, ItemRegistry, ItemStack, PlayerInv, RecipeRegistry,
};

use crate::action::UiAction;
use crate::draw::{Align, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::slot_view::{draw_pointer, draw_slots};
use crate::slots::{Containers, Region, SlotEvent, SlotPanel, Target};
use crate::theme::*;
use crate::widgets::{grid_rects, grid_width, panel};
use crate::Data;

pub struct InventoryScreen {
    pub grid: Grid,
    pub panel: SlotPanel,
    rect: Rect,
    size: (f32, f32),
    title: &'static str,
}

struct Ctx<'a> {
    player: &'a mut PlayerInv,
    grid: &'a mut Grid,
    recipes: &'a RecipeRegistry,
}

impl Containers for Ctx<'_> {
    fn parts(&mut self, region: Region) -> Option<(&mut Inventory, &mut Cursor)> {
        match region {
            Region::Player => Some((&mut self.player.inv, &mut self.player.cursor)),
            Region::Grid => Some((&mut self.grid.cells, &mut self.player.cursor)),
            _ => None,
        }
    }

    fn cursor(&mut self) -> &mut Cursor {
        &mut self.player.cursor
    }

    fn allows(&self, t: Target, _item: ItemId) -> bool {
        t.region != Region::Result
    }

    fn quick_move(&mut self, reg: &ItemRegistry, t: Target) {
        match t.region {
            Region::Player => {
                let to = if t.index < HOTBAR {
                    HOTBAR..PLAYER_SLOTS
                } else {
                    0..HOTBAR
                };
                quick_move_within(reg, &mut self.player.inv, t.index, to);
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
        let step = SLOT_SIZE + SLOT_GAP;
        let w = grid_width(9) + 2.0 * PAD;
        let h = 28.0 + dim as f32 * step + 14.0 + 3.0 * step + 8.0 + SLOT_SIZE + PAD + 4.0;
        let rect = Rect::new(
            ((size.0 - w) / 2.0).floor(),
            ((size.1 - h) / 2.0).floor(),
            w,
            h,
        );
        let (x, craft_y) = (rect.x + PAD, rect.y + 28.0);
        let main_y = craft_y + dim as f32 * step + 14.0;
        let mut slots = Vec::new();
        for (i, r) in grid_rects(x, main_y, 9, 3).into_iter().enumerate() {
            slots.push((
                r,
                Target {
                    region: Region::Player,
                    index: HOTBAR + i,
                },
            ));
        }
        for (i, r) in grid_rects(x, main_y + 3.0 * step + 8.0, 9, 1)
            .into_iter()
            .enumerate()
        {
            slots.push((
                r,
                Target {
                    region: Region::Player,
                    index: i,
                },
            ));
        }
        let craft_x = x + 2.0 * step;
        for (i, r) in grid_rects(craft_x, craft_y, dim, dim)
            .into_iter()
            .enumerate()
        {
            slots.push((
                r,
                Target {
                    region: Region::Grid,
                    index: i,
                },
            ));
        }
        let result_y = craft_y + (dim as f32 * step - SLOT_SIZE) / 2.0;
        let result_x = craft_x + dim as f32 * step + 2.0 * step;
        let result = Rect::new(result_x, result_y, SLOT_SIZE, SLOT_SIZE);
        slots.push((
            result,
            Target {
                region: Region::Result,
                index: 0,
            },
        ));
        Self {
            grid: Grid::new(dim, dim),
            panel: SlotPanel::new(slots),
            rect,
            size,
            title: if dim == 2 { "随身" } else { "工作台" },
        }
    }

    pub fn event(&mut self, ev: &UiEvent, data: &Data, player: &mut PlayerInv) -> Vec<UiAction> {
        if matches!(ev, UiEvent::Key(Key::Inventory | Key::Escape)) {
            let mut actions = self.close(data.items, player);
            actions.push(UiAction::Closed);
            return actions;
        }
        let mut ctx = Ctx {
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
                _ => {}
            }
        }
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
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        panel(out, self.rect, self.title);
        let step = SLOT_SIZE + SLOT_GAP;
        let rx = self.panel.slots[self.panel.slots.len() - 1].0.x;
        out.text(
            rx - step * 1.5,
            self.rect.y + 28.0 + step * 0.5 + 4.0,
            "→",
            TITLE_SIZE,
            TEXT_DIM,
            Align::Center,
        );
        let preview = self.grid.preview(data.recipes);
        let stack_at = |t: Target| match t.region {
            Region::Player => player.inv.get(t.index),
            Region::Grid => self.grid.cells.get(t.index),
            Region::Result => preview,
            Region::Machine => None,
        };
        draw_slots(out, reg, &self.panel, &stack_at, &|t| {
            t.region == Region::Player && t.index == player.selected
        });
        draw_pointer(out, reg, &self.panel, player.cursor, &stack_at, self.size);
    }
}
