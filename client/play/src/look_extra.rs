//! 准星信息的扩展点和几类内置摘要：箱子、储罐、地上的掉落物。
//!
//! 别的模块想在准星面板里多放几行，不用碰这里的内部：调用
//! [`crate::VoxelGame::add_look_provider`] 登记一个函数，拿到 [`LookTarget`]，
//! 返回 [`LookLine`] 列表即可。

use crate::game::VoxelGame;
use mw_items::ItemId;
use mw_world::BlockPos;

/// 准星指着的方块。
pub struct LookTarget<'a> {
    pub pos: BlockPos,
    /// 完整的方块 id，例如 `base:press`。
    pub id: &'a str,
}

/// 面板上的一行。`detail` 为真的只在按住 Shift 展开时显示。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LookLine {
    pub text: String,
    pub detail: bool,
}

impl LookLine {
    pub fn brief(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            detail: false,
        }
    }

    pub fn detail(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            detail: true,
        }
    }
}

/// 别的模块登记的额外行提供者。
pub type LookProvider = Box<dyn Fn(&LookTarget<'_>) -> Vec<LookLine>>;

/// 登记的提供者，按登记顺序依次调用。
#[derive(Default)]
pub(crate) struct LookRegistry {
    providers: Vec<LookProvider>,
}

impl LookRegistry {
    pub(crate) fn add(&mut self, p: LookProvider) {
        self.providers.push(p);
    }

    pub(crate) fn lines(&self, t: &LookTarget<'_>) -> Vec<LookLine> {
        self.providers.iter().flat_map(|p| p(t)).collect()
    }
}

/// 已登记液体的中文名。
fn fluid_name(key: &str) -> Option<&'static str> {
    Some(match key {
        "water" => "水",
        "hydrogen" => "氢气",
        "oxygen" => "氧气",
        "crude_oil" => "原油",
        "light_gas" => "轻质气体",
        "naphtha" => "石脑油",
        "light_oil" => "轻油",
        "heavy_oil" => "重油",
        "bitumen" => "沥青",
        _ => return None,
    })
}

/// 方块 id 的来源模块，即冒号前面的部分；没有冒号时记作 `base`。
pub(crate) fn module_of(id: &str) -> &str {
    id.split_once(':').map_or("base", |(m, _)| m)
}

impl VoxelGame {
    /// 登记一个准星信息提供者，之后每次看着方块都会调用它。
    pub fn add_look_provider(&mut self, p: LookProvider) {
        self.look.add(p);
    }

    /// 箱子的内容摘要：占用格数，展开时列出数量最多的几种。
    pub(crate) fn chest_lines(&mut self, pos: BlockPos) -> Vec<LookLine> {
        let Some(chest) = self.chest_at(pos) else {
            return Vec::new();
        };
        let chest = chest.read().unwrap_or_else(|e| e.into_inner());
        let slots = chest.slots();
        let used = slots.iter().flatten().count();
        let mut lines = vec![LookLine::brief(format!("容量 {used} / {} 格", slots.len()))];
        let mut totals: Vec<(ItemId, u32)> = Vec::new();
        for s in slots.iter().flatten() {
            match totals.iter_mut().find(|t| t.0 == ItemId(s.item)) {
                Some(t) => t.1 += s.count,
                None => totals.push((ItemId(s.item), s.count)),
            }
        }
        totals.sort_by_key(|t| std::cmp::Reverse(t.1));
        let items = self.simulation.state().industry.items();
        for (item, n) in totals.into_iter().take(5) {
            lines.push(LookLine::detail(format!("{} × {n}", items.get(item).name)));
        }
        lines
    }

    /// 储罐的液体摘要：种类和量。
    pub(crate) fn tank_lines(&mut self, pos: BlockPos) -> Vec<LookLine> {
        let Some(tank) = self.tank_at(pos) else {
            return Vec::new();
        };
        let tank = tank.read().unwrap_or_else(|e| e.into_inner());
        let text = match tank.contents() {
            Some((fluid, n)) => {
                format!("{} {n} / {} 毫升", self.fluid_text(fluid), tank.capacity())
            }
            None => format!("空罐 0 / {} 毫升", tank.capacity()),
        };
        vec![LookLine::brief(text)]
    }

    /// 液体的显示：中文名加完整 id，例如“水（base:water）”。没有中文名时只显示 id。
    pub(crate) fn fluid_text(&self, fluid: u32) -> String {
        let Some(key) = self.simulation.state().industry.fluid_key(fluid) else {
            return format!("液体 #{fluid}");
        };
        match fluid_name(key) {
            Some(name) => format!("{name}（base:{key}）"),
            None => format!("base:{key}"),
        }
    }
}
