//! 方块外观与染色后期组：8 色染色属性、涂色刷、荧光刷，以及新增建材的外观清单。
//!
//! 外观（look）与染色（tint）、发光（glow）互相正交：三者各存一处，改一项不动另两项。
//! 染色随挖下的物品保留，写在物品附加数据的 [`TINT_KEY`] 里；放回时读出。
//! 纯逻辑、整数运算，不依赖时间以外的任何运行期状态。

use crate::item::{ItemRegistry, ItemStack};

/// 物品附加数据中存放染色序号的键（1 字节，对应 [`Color8::ALL`] 下标）。
pub const TINT_KEY: &str = "block.tint";
/// 荧光刷给方块加的亮度。
pub const GLOW_LEVEL: u8 = 6;
/// 涂色刷刷一个方块耗的涂料点数。
pub const PAINT_PER_BLOCK: u32 = 1;

/// 染色属性的 8 种颜色。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Color8 {
    /// 白。
    White,
    /// 黑。
    Black,
    /// 红。
    Red,
    /// 橙。
    Orange,
    /// 黄。
    Yellow,
    /// 绿。
    Green,
    /// 蓝。
    Blue,
    /// 紫。
    Purple,
}

impl Color8 {
    /// 全部 8 色，顺序与登记册一致。
    pub const ALL: [Color8; 8] = [
        Color8::White,
        Color8::Black,
        Color8::Red,
        Color8::Orange,
        Color8::Yellow,
        Color8::Green,
        Color8::Blue,
        Color8::Purple,
    ];

    /// 登记册里的染色属性标识，如 `base:tint_red`。
    pub fn key(self) -> &'static str {
        const KEYS: [&str; 8] = [
            "base:tint_white",
            "base:tint_black",
            "base:tint_red",
            "base:tint_orange",
            "base:tint_yellow",
            "base:tint_green",
            "base:tint_blue",
            "base:tint_purple",
        ];
        KEYS[self as usize]
    }

    /// 由标识反查颜色。
    pub fn from_key(key: &str) -> Option<Color8> {
        Self::ALL.into_iter().find(|c| c.key() == key)
    }
}

/// 可染色的方块类别：混凝土、砖、瓷砖、木板、地毯。
pub fn is_tintable(base_key: &str) -> bool {
    matches!(
        base_key,
        "base:concrete" | "base:brick" | "base:ceramic_tile" | "base:planks"
    ) || base_key.starts_with("base:carpet")
}

/// 本组新增外观所属的基础建材族。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookFamily {
    /// 瓷砖，底为 `base:ceramic_tile`。
    Ceramic,
    /// 金属块。
    Metal,
    /// 大理石。
    Marble,
    /// 沙块。
    Sand,
    /// 泥土块。
    Dirt,
    /// 石头。
    Stone,
    /// 混凝土（路面外观）。
    Concrete,
    /// 玻璃。
    Glass,
    /// 木板。
    Planks,
}

impl LookFamily {
    /// 全部族。
    pub const ALL: [LookFamily; 9] = [
        LookFamily::Ceramic,
        LookFamily::Metal,
        LookFamily::Marble,
        LookFamily::Sand,
        LookFamily::Dirt,
        LookFamily::Stone,
        LookFamily::Concrete,
        LookFamily::Glass,
        LookFamily::Planks,
    ];

    /// 该族的基础方块标识。
    pub fn base_key(self) -> &'static str {
        match self {
            LookFamily::Ceramic => "base:ceramic_tile",
            LookFamily::Metal => "base:metal_block",
            LookFamily::Marble => "base:marble",
            LookFamily::Sand => "base:sand",
            LookFamily::Dirt => "base:dirt",
            LookFamily::Stone => "base:stone",
            LookFamily::Concrete => "base:concrete",
            LookFamily::Glass => "base:glass",
            LookFamily::Planks => "base:planks",
        }
    }

    /// 本组新增的外观后缀；完整标识是 `base:look_<族>_<后缀>`。
    pub fn suffixes(self) -> &'static [&'static str] {
        match self {
            LookFamily::Ceramic => &["white", "checker", "mosaic", "subway", "glazed"],
            LookFamily::Metal => &["plate", "rivet", "grate", "vent", "ribbed", "diamond"],
            LookFamily::Marble => &["polished", "brick", "pillar", "tile", "carved"],
            LookFamily::Sand => &["smooth", "brick", "pillar", "carved"],
            LookFamily::Dirt => &["packed", "brick", "tile"],
            LookFamily::Stone => &["pitted", "fluted", "runic", "inlay"],
            LookFamily::Concrete => &["asphalt", "paving"],
            LookFamily::Glass => &["paneled"],
            LookFamily::Planks => &["tiled"],
        }
    }

    fn name(self) -> &'static str {
        match self {
            LookFamily::Ceramic => "ceramic",
            LookFamily::Metal => "metal",
            LookFamily::Marble => "marble",
            LookFamily::Sand => "sand",
            LookFamily::Dirt => "dirt",
            LookFamily::Stone => "stone",
            LookFamily::Concrete => "concrete",
            LookFamily::Glass => "glass",
            LookFamily::Planks => "planks",
        }
    }

    /// 该族全部新增外观的完整标识。
    pub fn look_keys(self) -> Vec<String> {
        let n = self.name();
        self.suffixes()
            .iter()
            .map(|s| format!("base:look_{n}_{s}"))
            .collect()
    }

    /// 由外观标识反查所属族。
    pub fn of_look(key: &str) -> Option<LookFamily> {
        Self::ALL
            .into_iter()
            .find(|f| f.look_keys().iter().any(|k| k == key))
    }
}

/// 本组新增的全部外观标识（共 31 条）。
pub fn all_look_keys() -> Vec<String> {
    LookFamily::ALL
        .into_iter()
        .flat_map(|f| f.look_keys())
        .collect()
}

/// 一个方块上的涂装：染色与发光，与外观互不影响。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Paint {
    /// 染色，`None` 为未染色。
    pub tint: Option<Color8>,
    /// 荧光刷加上的亮度，0 为没有。
    pub glow: u8,
}

impl Paint {
    /// 该方块实际发光亮度：取自带亮度与涂上的亮度中较大者，不带颜色。
    pub fn light_level(self, base_light: u8) -> u8 {
        base_light.max(self.glow)
    }
}

/// 涂装失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaintError {
    /// 该方块不属于可染色类别。
    NotTintable,
    /// 涂料不足。
    OutOfPaint,
}

/// 涂色刷：带一个涂料点数池，每刷一个方块耗 [`PAINT_PER_BLOCK`] 点。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaintBrush {
    /// 剩余涂料点数。
    pub paint: u32,
}

impl PaintBrush {
    /// 刷一个方块；成功后该方块染成 `color`，耗 1 点涂料。
    pub fn paint_block(
        &mut self,
        base_key: &str,
        paint: &mut Paint,
        color: Color8,
    ) -> Result<(), PaintError> {
        if !is_tintable(base_key) {
            return Err(PaintError::NotTintable);
        }
        if self.paint < PAINT_PER_BLOCK {
            return Err(PaintError::OutOfPaint);
        }
        self.paint -= PAINT_PER_BLOCK;
        paint.tint = Some(color);
        Ok(())
    }

    /// 连续刷同种方块：从第一个起，遇到不同种方块或涂料用完即停，返回已刷个数。
    pub fn paint_run(&mut self, blocks: &mut [(&str, Paint)], color: Color8) -> usize {
        let Some(first) = blocks.first().map(|b| b.0) else {
            return 0;
        };
        let mut done = 0;
        for (key, paint) in blocks.iter_mut() {
            if *key != first || self.paint_block(key, paint, color).is_err() {
                break;
            }
            done += 1;
        }
        done
    }
}

/// 荧光刷涂一个方块：亮度设为 [`GLOW_LEVEL`]，不改染色。
pub fn apply_glow(paint: &mut Paint) {
    paint.glow = GLOW_LEVEL;
}

/// 刮刀去掉发光，返回原来是否有发光；不动染色。
pub fn scrape_glow(paint: &mut Paint) -> bool {
    std::mem::take(&mut paint.glow) != 0
}

/// 挖下方块时生成掉落物：保留染色，其余回到基础块（发光不保留）。
pub fn drop_stack(reg: &ItemRegistry, base: ItemStack, paint: Paint) -> ItemStack {
    let value = paint.tint.map(|c| vec![c as u8]);
    reg.with_entry(base, TINT_KEY, value)
}

/// 放回方块时读出物品上保留的染色。
pub fn placed_paint(reg: &ItemRegistry, stack: ItemStack) -> Paint {
    let tint = reg
        .entry(stack, TINT_KEY)
        .and_then(|v| v.first().copied())
        .and_then(|i| Color8::ALL.get(i as usize).copied());
    Paint { tint, glow: 0 }
}
