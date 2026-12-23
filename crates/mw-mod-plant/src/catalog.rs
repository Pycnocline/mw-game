//! 方块到厂房部件的对照表。名称与数值由内容层决定。

use std::collections::{BTreeMap, BTreeSet};

use mw_enclosure::Shell;
use mw_machine::Recipe;
use mw_plant_hall::{Capability, HallType};
use mw_plant_line::Res;
use mw_plant_parts::{Module, Piece, Rigs, Role, Span};
use mw_world::{BlockId, BlockPos};

use crate::view::PortKind;

/// 一种厂内设备；由组件拼成时，这里说的是它的工位。
#[derive(Clone, Debug)]
pub struct DeviceSpec {
    /// 属于哪种厂房，值是 [`Catalog::halls`] 的下标；放在别种厂房里不算数。
    pub hall: usize,
    /// 设备型号，同型号同配方合成一组。
    pub model: String,
    /// 配方；速度取第 0 档。
    pub recipe: Recipe,
    /// 首个产出是否按开工时的洁净度定片数。
    pub graded: bool,
    /// 旁边要挨着哪些配套组件才开工；空着表示这一块就是整台。
    pub modules: Vec<Module>,
}

/// 一个方块在厂房里的作用。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// 外壳：墙、顶、地板。
    Wall,
    /// 门，开关两种外观各是一个方块。
    Door {
        /// 是否开着。
        open: bool,
    },
    /// 厂房终端，放在厂房内部；值是 [`Catalog::halls`] 的下标。
    Terminal(usize),
    /// 提供能力点。`shell` 为真表示本身也是外壳（如过滤单元）。
    Provider {
        /// 能力。
        capability: Capability,
        /// 点数。
        amount: u64,
        /// 是否算外壳。
        shell: bool,
    },
    /// 嵌在外壳里的出入口或能量口。
    Port(PortKind),
    /// 内部设备；值是 [`Catalog::devices`] 的下标。
    Device(usize),
    /// 设备的配套组件，各种厂房共用。
    Module(Module),
}

/// 宿主装配好的对照表。
#[derive(Clone, Debug, Default)]
pub struct Catalog {
    /// 方块到部件。
    pub parts: BTreeMap<BlockId, Part>,
    /// 厂房类型。
    pub halls: Vec<HallType>,
    /// 设备表。
    pub devices: Vec<DeviceSpec>,
    /// 占多格的设备与组件各占多大，每个朝向一项；没列的按一格算。
    pub spans: BTreeMap<BlockId, Span>,
    /// 废水一类的产物：厂里没有收它的出料口时直接排掉，不耽误设备；装了出料口就得接走。
    pub drains: BTreeSet<Res>,
}

impl Catalog {
    /// 方块的部件；普通方块返回 `None`。
    pub fn part(&self, block: BlockId) -> Option<Part> {
        self.parts.get(&block).copied()
    }

    /// 给这些设备和配套分组；`off` 是关着的控制柜。
    pub(crate) fn rigs(
        &self,
        pieces: &BTreeMap<BlockPos, BlockId>,
        off: &BTreeSet<BlockPos>,
    ) -> Rigs {
        let piece = |(&pos, block): (&BlockPos, &BlockId)| {
            let role = match self.part(*block)? {
                Part::Device(tag) => Role::Station {
                    tag,
                    needs: self.devices.get(tag).map_or(&[], |d| &d.modules),
                },
                Part::Module(kind) => Role::Module(kind),
                _ => return None,
            };
            let span = self.spans.get(block).copied().unwrap_or_default();
            Some((pos, Piece { span, role }))
        };
        Rigs::assemble(pieces.iter().filter_map(piece), off)
    }

    /// 成形检测用的分类。
    pub fn shell(&self, block: BlockId) -> Shell {
        match self.part(block) {
            Some(Part::Wall | Part::Port(_) | Part::Provider { shell: true, .. }) => Shell::Wall,
            Some(Part::Door { .. }) => Shell::Door,
            _ => Shell::Open,
        }
    }
}
