//! 贴墙与摆放类：展示框、护甲架、画框、地图框。

use crate::item::ItemStack;

/// 展示框一圈的旋转步数；说明列只写“可旋转”，步数为暂定。
pub const FRAME_ROTATIONS: u8 = 4;

/// 展示框：贴墙放一件物品，可旋转，只看不存，不对物流开放。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ItemFrame {
    item: Option<ItemStack>,
    rotation: u8,
}

impl ItemFrame {
    /// 登记册里的方块标识。
    pub const KEY: &'static str = "base:display_frame";

    /// 放入一件物品（只取 1 件），框里已有物品时原样退回。
    pub fn place(&mut self, stack: ItemStack) -> Result<(), ItemStack> {
        if self.item.is_some() {
            return Err(stack);
        }
        self.item = Some(stack.with_count(1));
        self.rotation = 0;
        Ok(())
    }

    /// 取出物品。
    pub fn take(&mut self) -> Option<ItemStack> {
        self.item.take()
    }

    /// 当前展示的物品。
    pub fn item(&self) -> Option<ItemStack> {
        self.item
    }

    /// 右键旋转一步，框空时不动；返回当前步数。
    pub fn rotate(&mut self) -> u8 {
        if self.item.is_some() {
            self.rotation = (self.rotation + 1) % FRAME_ROTATIONS;
        }
        self.rotation
    }
}

/// 护甲架的 5 个位置：四件护甲加主手物品。
pub const STAND_SLOTS: usize = 5;

/// 一套装束：头、胸、腿、脚、主手，玩家与护甲架共用。
pub type Outfit = [Option<ItemStack>; STAND_SLOTS];

/// 护甲架：摆一整套护甲与主手物品，右键整体换装。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ArmorStand {
    outfit: Outfit,
}

impl ArmorStand {
    /// 登记册里的方块标识。
    pub const KEY: &'static str = "base:armor_stand";

    /// 架上当前装束。
    pub fn outfit(&self) -> &Outfit {
        &self.outfit
    }

    /// 右键：玩家身上的装束与架上整套互换，没有部分换装。
    pub fn swap_all(&mut self, worn: &mut Outfit) {
        std::mem::swap(&mut self.outfit, worn);
    }
}

/// 画框边框外观数。
pub const BORDER_STYLES: u8 = 5;

/// 画框里嵌的内容。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picture {
    /// 固定图案，值为图案编号。
    Pattern(u16),
    /// 一张地图，值为地图编号，嵌入时的内容不再更新。
    Map(u32),
}

/// 画框的挂法：墙面与立面（落地摆放）都可以。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mount {
    /// 挂墙。
    Wall,
    /// 立在地面或台面上。
    Standing,
}

/// 画框：嵌入固定图案或一张地图，5 种边框外观。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PictureFrame {
    /// 边框外观，0 至 4。
    pub border: u8,
    /// 挂法。
    pub mount: Mount,
    /// 嵌入内容。
    pub picture: Picture,
}

impl PictureFrame {
    /// 登记册里的方块标识。
    pub const KEY: &'static str = "base:picture_frame";

    /// 新画框；边框编号超出 5 种时返回 `None`。
    pub fn new(border: u8, mount: Mount, picture: Picture) -> Option<Self> {
        (border < BORDER_STYLES).then_some(Self {
            border,
            mount,
            picture,
        })
    }
}

/// 地图框：挂上地图后自动随探索更新，不用手持；相邻框拼成整面墙的总览。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MapFrame {
    map: Option<u32>,
    shown_version: u64,
}

impl MapFrame {
    /// 登记册里的方块标识。
    pub const KEY: &'static str = "base:map_frame";

    /// 挂上地图，并立即按当前探索版本显示。
    pub fn hang(&mut self, map: u32, explored_version: u64) {
        self.map = Some(map);
        self.shown_version = explored_version;
    }

    /// 取下地图。
    pub fn unhang(&mut self) -> Option<u32> {
        self.map.take()
    }

    /// 探索推进后调用：版本变化即刷新，返回是否发生了刷新；没挂地图时不动。
    pub fn sync(&mut self, explored_version: u64) -> bool {
        if self.map.is_none() || self.shown_version == explored_version {
            return false;
        }
        self.shown_version = explored_version;
        true
    }

    /// 当前显示的地图。
    pub fn map(&self) -> Option<u32> {
        self.map
    }

    /// 已显示的探索版本。
    pub fn shown_version(&self) -> u64 {
        self.shown_version
    }
}

/// 整面墙拼图：第 `col` 列、第 `row` 行（左上为原点）的框覆盖的世界区域
/// `(x0, z0, x1, z1)`，半开区间；`origin` 是墙左上角框对应区域的起点，
/// `cells_per_map` 是单张地图覆盖的边长。
pub fn mosaic_region(
    origin: (i32, i32),
    cells_per_map: i32,
    col: i32,
    row: i32,
) -> (i32, i32, i32, i32) {
    let x0 = origin.0 + col * cells_per_map;
    let z0 = origin.1 + row * cells_per_map;
    (x0, z0, x0 + cells_per_map, z0 + cells_per_map)
}
