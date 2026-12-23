//! 哪些方块之间画连接臂：管线、栅栏、信号线和库网线缆的分组。

use mw_circuit::Piece;
use mw_world::{BlockRegistry, Registry, Shape};

/// 管线方块的连接组：同组的互相连接。电缆 0，物品管 1，流体管 2，
/// 库网线缆没染色是 3，染色的从 4 起每色一组。信号线每色一组，栅栏自成一组，见 [`link_fences`]。
pub fn conduit_group(name: &str) -> u8 {
    if name.starts_with("base:fence_") || name == "base:pen_fence" {
        return FENCE_GROUP;
    }
    if name.starts_with("base:glass_pane") || name.starts_with("base:sheet_glass_pane") {
        return PANE_GROUP;
    }
    if name.starts_with("base:rail") {
        return RAIL_GROUP;
    }
    if let Some(Piece::Wire(color)) = signal_wire(name) {
        return SIGNAL_GROUP + color;
    }
    #[cfg(feature = "vault")]
    if let Some((_, color)) = mw_vault::channels::line_color(name) {
        return VAULT_GROUP + color;
    }
    if name.contains("fluid_pipe") {
        2
    } else {
        u8::from(name.contains("pipe"))
    }
}

fn signal_wire(name: &str) -> Option<Piece> {
    // 模型表里绝大多数名字与电路无关，先看前缀再逐个比对。
    name.starts_with("base:signal_wire")
        .then(|| Piece::parse(name))
        .flatten()
}

/// 信号线每种颜色一组，占 24 至 27。
const SIGNAL_GROUP: u8 = 24;

/// 开关、灯、元件、门和受控方块接受任何颜色信号线的臂。
pub(super) fn link_signals(registry: &mut Registry) -> Result<(), String> {
    let pieces = mw_circuit::Pieces::of_registry(registry);
    let any = ((1u32 << mw_circuit::COLORS.len()) - 1) << SIGNAL_GROUP;
    for piece in Piece::all().filter(|p| !matches!(p, Piece::Wire(_))) {
        if let Some(id) = pieces.id(piece) {
            registry.update(id, |d| d.link_groups |= any)?;
        }
    }
    Ok(())
}

/// 铁轨自成一组：两种铁轨互相接上。
const RAIL_GROUP: u8 = 29;

/// 栅栏的连接组，避开管线用的低位。
const FENCE_GROUP: u8 = 30;

/// 玻璃板的连接组：各色互相连，也连整格实心方块和整块玻璃。
const PANE_GROUP: u8 = 31;

/// 栅栏和玻璃板除了各自互相连，也连整格实心方块；栅栏另连栅栏门，玻璃板另连整块玻璃。
pub(super) fn link_fences(registry: &mut Registry) -> Result<(), String> {
    for i in 0..registry.len() {
        let id = mw_world::BlockId(i as u32);
        let Some(def) = registry.def(id) else {
            continue;
        };
        let whole = def.solid && matches!(def.shape, Shape::Full);
        let fence = whole && def.opaque || def.name.starts_with("base:fence_gate_");
        let pane = whole && (def.opaque || def.translucent);
        let groups = u32::from(fence) << FENCE_GROUP | u32::from(pane) << PANE_GROUP;
        if groups != 0 {
            registry.update(id, |d| d.link_groups |= groups)?;
        }
    }
    Ok(())
}

#[cfg(feature = "vault")]
const VAULT_GROUP: u8 = 3;
/// 上面全部连接组的掩码。
#[cfg(feature = "factory")]
pub(super) const ALL_GROUPS: u32 = 0b11_1111_1111;

/// 没染色的库网线缆接受任何颜色的臂，染色的另外接受没染色的。
#[cfg(feature = "vault")]
pub fn link_vault_lines(registry: &mut Registry) -> Result<(), String> {
    use mw_vault::channels::{line_color, LINE_COLORS};
    let any_color = ((1u32 << LINE_COLORS.len()) - 1) << (VAULT_GROUP + 1);
    for i in 0..registry.len() {
        let id = mw_world::BlockId(i as u32);
        let Some((_, color)) = registry.def(id).and_then(|d| line_color(&d.name)) else {
            continue;
        };
        let groups = if color == 0 {
            any_color
        } else {
            1 << VAULT_GROUP
        };
        registry.set_link_groups(id, groups)?;
    }
    Ok(())
}

/// 机器壳接受全部连接组的臂：线缆和管道朝相邻机器伸出连接。管线方块自己有臂，不在此列。
#[cfg(feature = "factory")]
pub fn link_machines(
    registry: &mut Registry,
    ranges: &[std::ops::Range<u32>],
) -> Result<(), String> {
    for id in ranges.iter().flat_map(|r| r.clone()) {
        let id = mw_world::BlockId(id);
        let is_machine = match registry.def(id) {
            Some(d) => match &d.shape {
                Shape::Parts(p) => p.arms().is_none(),
                _ => d.solid,
            },
            None => false,
        };
        if is_machine {
            registry.update(id, |def| def.link_groups |= ALL_GROUPS)?;
        }
    }
    Ok(())
}
