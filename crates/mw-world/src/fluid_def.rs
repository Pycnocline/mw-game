//! 流体的登记。每类流体登记 8 个方块：液位 8 为源，7 到 1 为流动，液位越高越满。
//! 液位只是方块编号的一部分，所以区块存储、存档和网格都不需要额外的状态数组。

use crate::block::{BlockDef, BlockId, Registry, UNBREAKABLE};

/// 流体的物理分类，供移动手感、呼吸/伤害和画面叠加读取，不再按方块名称匹配。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FluidClass {
    /// 水类流体。
    #[default]
    Water,
    /// 熔岩类流体。
    Lava,
}

/// 方块所属的流体类别与液位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FluidInfo {
    /// 流体类别编号，即 `Registry::register_fluid` 的返回值。
    pub kind: u8,
    /// 1..=8，8 为源。
    pub level: u8,
}

impl FluidInfo {
    /// 源的液位，即满格。
    pub const SOURCE: u8 = 8;

    /// 是否为源（液位 8）。
    pub fn is_source(self) -> bool {
        self.level == Self::SOURCE
    }
}

/// 登记一类流体所需的参数。
#[derive(Clone, Debug)]
pub struct FluidSpec {
    /// 源方块的名称，流动方块为 `名称_flow1` 到 `名称_flow7`。
    pub name: String,
    /// 源方块的纹理槽位。
    pub texture: u32,
    /// 物理分类（水 / 熔岩）。
    pub class: FluidClass,
    /// 紧邻源或从上方落下的流动方块的液位，决定水平蔓延距离（1..=7）。
    pub max_flow: u8,
    /// 每次更新之间隔多少游戏刻，越大流得越慢。
    pub tick_interval: u32,
    /// 两个相邻的源之间的空位变成源（取之不尽的水）。
    pub infinite: bool,
    /// 半透明绘制（水）；否则按不透明绘制（熔岩）。
    pub translucent: bool,
    /// 自发光等级，0..=15。
    pub emission: u8,
    /// 光穿过时额外损失的等级。
    pub light_filter: u8,
}

/// 两类流体相遇时的结果：本类被另一类接触，源变成 `on_source`，流动变成 `on_flow`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FluidContact {
    /// 另一类流体的类别编号。
    pub other: u8,
    /// 本类源方块接触到另一类流体后变成的方块。
    pub on_source: BlockId,
    /// 本类流动方块接触到另一类流体后变成的方块。
    pub on_flow: BlockId,
}

/// 登记后的流体类别。
#[derive(Clone, Debug)]
pub struct FluidKindDef {
    /// 名称，即源方块的名称。
    pub name: String,
    /// 纹理槽位。
    pub texture: u32,
    /// 物理分类。
    pub class: FluidClass,
    /// 水平蔓延距离，1..=7。
    pub max_flow: u8,
    /// 两次更新之间的游戏刻数。
    pub tick_interval: u32,
    /// 是否取之不尽：两个相邻源夹住的稳固空位会变成源。
    pub infinite: bool,
    /// 是否半透明绘制。
    pub translucent: bool,
    /// 自发光等级，0..=15。
    pub emission: u8,
    /// 光穿过时额外损失的等级。
    pub light_filter: u8,
    /// 与其他流体接触时的结果。
    pub contacts: Vec<FluidContact>,
}

impl Registry {
    /// 登记一类流体，返回它的类别编号。
    pub fn register_fluid(&mut self, spec: FluidSpec) -> Result<u8, String> {
        let kind =
            u8::try_from(self.fluid_kinds.len()).map_err(|_| "流体类别已用尽".to_string())?;
        if !(1..=7).contains(&spec.max_flow) || spec.tick_interval == 0 {
            return Err("max_flow 须在 1..=7，tick_interval 须大于 0".into());
        }
        let mut row = [BlockId(0); 8];
        for level in 1..=8u8 {
            let name = if level == 8 {
                spec.name.clone()
            } else {
                format!("{}_flow{level}", spec.name)
            };
            let def = BlockDef {
                name,
                solid: false,
                opaque: false,
                visible: true,
                textures: [spec.texture; 6],
                liquid: true,
                break_ms: UNBREAKABLE,
                usable: false,
                translucent: spec.translucent,
                waving: false,
                emission: spec.emission,
                emission_color: crate::block::WHITE,
                link_groups: 0,
                light_filter: spec.light_filter,
                fluid: Some(FluidInfo { kind, level }),
                shape: crate::state::Shape::Full,
                state: None,
                falling: false,
                needs_support: false,
                finish: Default::default(),
                body: None,
                hull: None,
                harvest: None,
            };
            row[level as usize - 1] = self.register(def)?;
        }
        self.fluid_kinds.push(FluidKindDef {
            name: spec.name,
            texture: spec.texture,
            class: spec.class,
            max_flow: spec.max_flow,
            tick_interval: spec.tick_interval,
            infinite: spec.infinite,
            translucent: spec.translucent,
            emission: spec.emission,
            light_filter: spec.light_filter,
            contacts: Vec::new(),
        });
        self.fluid_blocks.push(row);
        Ok(kind)
    }

    /// 设定 `kind` 被 `other` 接触时的结果，如熔岩遇水变成岩石。
    pub fn set_fluid_contact(
        &mut self,
        kind: u8,
        other: u8,
        on_source: BlockId,
        on_flow: BlockId,
    ) -> Result<(), String> {
        let def = self
            .fluid_kinds
            .get_mut(kind as usize)
            .ok_or("没有这类流体")?;
        def.contacts.retain(|c| c.other != other);
        def.contacts.push(FluidContact {
            other,
            on_source,
            on_flow,
        });
        Ok(())
    }
}
