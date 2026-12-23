use crate::inventory::Inventory;
use crate::item::{ItemRegistry, ItemStack};
use crate::sort::sort_range;
use crate::transfer::Cursor;

/// 快捷栏格数。背包前 9 格是快捷栏，其后是主背包。
pub const HOTBAR: usize = 9;
/// 不装背带时的背包格数。
pub const PLAYER_SLOTS: usize = 36;
/// 合成格格数。固定 3×3，随身只用左上 2×2（行宽 3 的下标 0、1、3、4）。
pub const GRID_SLOTS: usize = 9;
/// 玩家状态里合成格的行宽。
pub const GRID_ROW: usize = 3;

/// 玩家随身的物品状态：背包、指针上的物品和当前手持格。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerInv {
    /// 主背包，前 HOTBAR 格为快捷栏。
    pub inv: Inventory,
    /// 鼠标指针上抓着的物品。
    pub cursor: Cursor,
    /// 当前手持的快捷栏格，取值 0 至 HOTBAR-1。
    pub selected: usize,
    /// 不参与整理的格。
    pub locked: Vec<usize>,
    /// 升级槽：前 `STRAP_SLOTS` 格放背带，其后放增容核。
    pub upgrades: Inventory,
    /// 背部槽，放一件收纳包。
    pub back: Inventory,
    /// 收纳包里的物品，格数跟随背部槽里的包。
    pub pack: Inventory,
    /// 副手格：放什么都行，主手没有放置动作时才用它。
    pub off: Inventory,
    /// 合成格：窗口里摆的材料，关窗时退回背包。
    pub grid: Inventory,
    /// 饰品槽，见 `player_trinkets`。死亡不掉落。
    pub trinkets: Inventory,
    /// 护甲槽，四格固定对应头盔、胸甲、护腿、靴子，见 `player_armor`。死亡不掉落。
    pub armor: Inventory,
}

impl Default for PlayerInv {
    fn default() -> Self {
        Self::new()
    }
}

impl PlayerInv {
    /// 创建一名空手的玩家，各槽位按常量设定格数。
    pub fn new() -> Self {
        Self {
            inv: Inventory::new(PLAYER_SLOTS),
            cursor: Cursor::default(),
            selected: 0,
            locked: Vec::new(),
            upgrades: Inventory::new(crate::expand::UPGRADE_SLOTS),
            back: Inventory::new(1),
            pack: Inventory::new(0),
            off: Inventory::new(1),
            grid: Inventory::new(GRID_SLOTS),
            trinkets: Inventory::new(crate::player_trinkets::TRINKET_SLOTS),
            armor: Inventory::new(crate::armor::ARMOR_SLOTS),
        }
    }

    /// 合成格的 `dim`×`dim` 视图（2 或 3），从玩家状态里行宽 3 的格取。
    pub fn grid_view(&self, dim: usize) -> crate::Grid {
        let mut g = crate::Grid::new(dim, dim);
        for y in 0..dim {
            for x in 0..dim {
                g.cells.set(y * dim + x, self.grid.get(y * GRID_ROW + x));
            }
        }
        g
    }

    /// 把视图写回玩家状态里的合成格。
    pub fn set_grid_view(&mut self, g: &crate::Grid) {
        for y in 0..g.h {
            for x in 0..g.w {
                self.grid.set(y * GRID_ROW + x, g.cells.get(y * g.w + x));
            }
        }
    }

    /// 手持格里的物品。
    pub fn held(&self) -> Option<ItemStack> {
        self.inv.get(self.selected)
    }

    /// 副手格里的物品。
    pub fn off_held(&self) -> Option<ItemStack> {
        self.off.get(0)
    }

    /// 主手和副手互换。
    pub fn swap_hands(&mut self) {
        let (main, off) = (self.inv.get(self.selected), self.off.get(0));
        self.inv.set(self.selected, off);
        self.off.set(0, main);
    }

    /// 选择快捷栏格；超出范围时取最后一格。
    pub fn select(&mut self, slot: usize) {
        self.selected = slot.min(HOTBAR - 1);
    }

    /// 滚轮切换手持格，首尾相连。向下滚为正。
    pub fn scroll(&mut self, delta: i32) {
        let n = HOTBAR as i32;
        self.selected = (self.selected as i32 + delta).rem_euclid(n) as usize;
    }

    /// 捡起物品。收纳包里已经有同种物品的，先往包里放（包就是它的过滤名单）；
    /// 其余先进主背包，再进收纳包。返回放不下的部分。
    pub fn give(&mut self, reg: &ItemRegistry, stack: ItemStack) -> Option<ItemStack> {
        let packable = reg.get(stack.item).expand.is_none();
        let stack = if packable && self.pack.count(stack.item) > 0 {
            self.pack.insert(reg, stack)?
        } else {
            stack
        };
        let rest = self.inv.insert(reg, stack)?;
        if reg.get(rest.item).expand.is_some() {
            return Some(rest);
        }
        self.pack.insert(reg, rest)
    }

    /// 切换某格的锁定：锁定的格整理时不动。
    pub fn toggle_lock(&mut self, index: usize) {
        match self.locked.iter().position(|&i| i == index) {
            Some(p) => {
                self.locked.remove(p);
            }
            None => self.locked.push(index),
        }
    }

    /// 把合成格和光标上的东西收回背包，放不下的原样留在原处。死亡结算前用。
    pub fn stow_held(&mut self, reg: &ItemRegistry) {
        for i in 0..self.grid.len() {
            if let Some(stack) = self.grid.take_from(i, u32::MAX) {
                let left = self.give(reg, stack);
                self.grid.set(i, left);
            }
        }
        if let Some(stack) = self.cursor.0.take() {
            self.cursor.0 = self.give(reg, stack);
        }
    }

    /// 整理主背包，快捷栏不动。
    pub fn sort_main(&mut self, reg: &ItemRegistry) {
        let end = self.inv.len();
        sort_range(reg, &mut self.inv, HOTBAR..end, &self.locked);
    }
}
