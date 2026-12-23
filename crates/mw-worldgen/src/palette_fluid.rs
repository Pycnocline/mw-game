//! 调色板里的流体登记：水的参数，以及分配贴图编号后登记八个液位。

use crate::palette::{Adder, BlockId};
use mw_world::{BlockRegistry, FluidClass, FluidInfo, FluidSpec, Registry};

/// 水：源方块 `base:water`，流动方块 `base:water_flow1` 到 `flow7`；
/// 蔓延 7 格，每 5 个游戏刻一步，两个相邻的源之间会长出新源。
pub(crate) const WATER: FluidParams = FluidParams {
    name: "base:water",
    class: FluidClass::Water,
    max_flow: 7,
    tick_interval: 5,
    infinite: true,
    translucent: true,
    emission: 0,
};

/// 登记一类流体所需的参数；贴图编号由 [`Adder`] 分配。
pub(crate) struct FluidParams {
    pub name: &'static str,
    pub class: FluidClass,
    pub max_flow: u8,
    pub tick_interval: u32,
    pub infinite: bool,
    pub translucent: bool,
    pub emission: u8,
}

impl Adder {
    /// 登记一类流体，返回（类别编号，源方块）。
    pub(crate) fn fluid(
        &mut self,
        reg: &mut Registry,
        p: FluidParams,
    ) -> Result<(u8, BlockId), String> {
        self.tex += 1;
        let kind = reg.register_fluid(FluidSpec {
            name: p.name.into(),
            texture: self.tex,
            class: p.class,
            max_flow: p.max_flow,
            tick_interval: p.tick_interval,
            infinite: p.infinite,
            translucent: p.translucent,
            emission: p.emission,
            light_filter: 0,
        })?;
        let source = reg
            .fluid_block(kind, FluidInfo::SOURCE)
            .ok_or("流体源没有登记")?;
        Ok((kind, source))
    }
}
