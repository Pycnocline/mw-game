//! 背包界面：主背包、快捷栏和合成格。合成格为 2×2（随身）或 3×3（工作台）。

use std::cell::Cell;

use mw_items::player::{HOTBAR, PLAYER_SLOTS};
use mw_items::transfer::quick_move_within;
use mw_items::{Cursor, Inventory, ItemId, ItemRegistry, ItemStack, PlayerInv, RecipeRegistry};

use crate::action::UiAction;
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::inventory_layout::layout;
use crate::slots::{Containers, Region, SlotEvent, SlotPanel, Target};
use crate::ui_audio::UiSound;
use crate::Data;

pub struct InventoryScreen {
    pub panel: SlotPanel,
    /// 手柄/键盘当前聚焦的格子下标（对应 `panel.slots`）。
    pub focus: Option<usize>,
    /// 上一次排版的外框。画的时候也更新：打开后还没有任何输入时，查询栏要靠它让位。
    rect: Cell<Rect>,
    size: (f32, f32),
    dim: usize,
    key: (usize, usize),
    title: &'static str,
    sounds: Vec<UiSound>,
}

struct Ctx<'a> {
    reg: &'a ItemRegistry,
    spill: Vec<ItemStack>,
    player: &'a mut PlayerInv,
    /// 合成格边长，2 或 3。
    dim: usize,
    recipes: &'a RecipeRegistry,
}

impl Containers for Ctx<'_> {
    fn parts(&mut self, region: Region) -> Option<(&mut Inventory, &mut Cursor)> {
        match region {
            Region::Player => Some((&mut self.player.inv, &mut self.player.cursor)),
            Region::Grid => Some((&mut self.player.grid, &mut self.player.cursor)),
            Region::Upgrade => Some((&mut self.player.upgrades, &mut self.player.cursor)),
            Region::Back => Some((&mut self.player.back, &mut self.player.cursor)),
            Region::Off => Some((&mut self.player.off, &mut self.player.cursor)),
            Region::Pack => Some((&mut self.player.pack, &mut self.player.cursor)),
            Region::Trinket => Some((&mut self.player.trinkets, &mut self.player.cursor)),
            Region::Armor => Some((&mut self.player.armor, &mut self.player.cursor)),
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
            Region::Trinket => self.player.trinket_allows(self.reg, t.index, item),
            Region::Armor => self.player.armor_allows(self.reg, t.index, item),
            _ => true,
        }
    }

    fn click_slot(&mut self, reg: &ItemRegistry, t: Target) -> bool {
        match t.region {
            Region::Trinket => {
                self.player.click_trinket(reg, t.index);
                true
            }
            Region::Armor => {
                self.player.click_armor(reg, t.index);
                true
            }
            _ => false,
        }
    }

    fn changed(&mut self) {
        self.spill.extend(self.player.sync(self.reg));
    }

    fn quick_move(&mut self, reg: &ItemRegistry, t: Target) {
        match t.region {
            Region::Player => {
                if self.player.equip(reg, t.index)
                    || self.player.wear_armor(reg, t.index)
                    || self.player.wear_trinket(reg, t.index)
                {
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
            Region::Trinket => self.player.unequip_trinket(reg, t.index),
            Region::Armor => self.player.unequip_armor(reg, t.index),
            Region::Grid => {
                if let Some(s) = self.player.grid.get(t.index) {
                    let rest = self.player.inv.insert(reg, s);
                    self.player.grid.set(t.index, rest);
                }
            }
            _ => {}
        }
    }

    fn take_result(&mut self, reg: &ItemRegistry, all: bool) {
        let mut grid = self.player.grid_view(self.dim);
        if all {
            grid.craft_all_into(reg, self.recipes, &mut self.player.inv);
            self.player.set_grid_view(&grid);
            return;
        }
        let Some(out) = grid.preview(self.recipes) else {
            return;
        };
        let cur = &mut self.player.cursor;
        let fits = match cur.0 {
            None => true,
            Some(c) => c.item == out.item && c.count + out.count <= reg.max_stack(c.item),
        };
        if fits {
            grid.craft_once(self.recipes);
            self.player.set_grid_view(&grid);
            let cur = &mut self.player.cursor;
            cur.0 = Some(ItemStack::new(
                out.item,
                cur.0.map_or(0, |c| c.count) + out.count,
            ));
        }
    }
}

impl InventoryScreen {
    /// 窗口外框，查询栏据此避开它。
    pub(crate) fn panel_rect(&self) -> Rect {
        self.rect.get()
    }

    /// `dim` 为合成格边长，2 或 3。`size` 为界面逻辑尺寸。
    pub fn new(size: (f32, f32), dim: usize) -> Self {
        let dim = dim.clamp(2, 3);
        let l = layout(size, dim, PLAYER_SLOTS, 0);
        Self {
            panel: SlotPanel::new(l.slots),
            focus: None,
            rect: Cell::new(l.rect),
            size,
            dim,
            key: (PLAYER_SLOTS, 0),
            title: if dim == 2 {
                "ui.inv.personal"
            } else {
                "ui.inv.workbench"
            },
            sounds: Vec::new(),
        }
    }

    /// 背带或收纳包变化后重排格子，保留指针和拖动状态。
    fn relayout(&mut self, reg: &ItemRegistry, player: &PlayerInv) {
        let key = (player.capacity(reg), player.pack_slots(reg));
        if key != self.key {
            let l = layout(self.size, self.dim, key.0, key.1);
            self.panel.slots = l.slots;
            self.rect.set(l.rect);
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
            self.sounds.push(UiSound::Back);
            actions.push(UiAction::Closed);
            return actions;
        }
        self.relayout(data.items, player);
        if matches!(ev, UiEvent::Move { .. }) {
            self.focus = None;
        }
        if let Some(actions) = self.nav_event(ev, data, player) {
            return actions;
        }
        let mut ctx = Ctx {
            reg: data.items,
            spill: Vec::new(),
            player,
            dim: self.dim,
            recipes: data.recipes,
        };
        let mut actions = Vec::new();
        let first = self.panel.ops.len();
        let events = self.panel.event(ev, data.items, &mut ctx);
        self.sounds.extend(self.panel.take_sounds());
        // 取成品的记录补上合成格边长，宿主据此翻成 `Craft`。
        let dim = u16::try_from(self.dim).unwrap_or(2);
        for op in self.panel.ops.iter_mut().skip(first) {
            if op.kind == crate::slot_ops::KIND_CRAFT {
                op.slot2 = dim;
            }
        }
        for e in events {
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
                SlotEvent::ToggleLock(i) => {
                    ctx.player.toggle_lock(i);
                    self.sounds
                        .push(UiSound::Toggle(ctx.player.locked.contains(&i)));
                }
                _ => {}
            }
        }
        actions.extend(ctx.spill.into_iter().map(UiAction::Drop));
        actions
    }

    /// 关闭时把合成格和指针上的物品还给背包，放不下的丢出。
    pub fn close(&mut self, reg: &ItemRegistry, player: &mut PlayerInv) -> Vec<UiAction> {
        let mut left = Vec::new();
        if player.grid.slots().iter().any(Option::is_some) || player.cursor.0.is_some() {
            let at = Target {
                region: Region::Grid,
                index: 0,
            };
            crate::slot_ops::record(
                &mut self.panel.ops,
                at,
                crate::slot_ops::KIND_GRID_CLEAR,
                0,
                0,
            );
        }
        for i in 0..player.grid.len() {
            left.extend(player.grid.take_from(i, u32::MAX));
        }
        left.extend(player.cursor.0.take());
        left.into_iter()
            .filter_map(|s| player.give(reg, s))
            .map(UiAction::Drop)
            .collect()
    }
}

mod draw;
mod figure;
pub(crate) mod fill;
mod nav;
