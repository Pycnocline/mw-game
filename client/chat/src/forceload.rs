//! `/forceload` 强制加载指令的数据结构、解析与补全辅助。

use crate::command::Command;

/// `/forceload remove` 的目标。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForceloadRemove {
    /// 按票据编号撤销。
    Id(u64),
    /// 撤销中心位于指定区块坐标的指令票。
    At([i32; 3]),
    /// 撤销中心位于当前所在区块的指令票。
    Here,
    /// 撤销全部指令票。
    All,
}

/// `/forceload` 子命令。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForceloadOp {
    /// 添加永久强制加载票（`center` 为 `None` 时取当前所在区块）。
    Add {
        /// 目标中心区块坐标。
        center: Option<[i32; 3]>,
        /// 水平半径（区块）。
        radius_h: u8,
        /// 垂直半径（区块，默认 `1`）。
        radius_v: u8,
    },
    /// 移除指令加载票。
    Remove(ForceloadRemove),
    /// 列出全部加载票与预算占用。
    List,
    /// 查询覆盖指定区块（默认当前区块）的加载票。
    Query {
        /// 目标区块坐标。
        center: Option<[i32; 3]>,
    },
}

/// `/forceload` 补全候选。
pub(crate) const SUBCMDS: &[&str] = &["add", "remove", "list", "query"];

/// 解析 `/forceload` 的参数列表。
pub(crate) fn parse_forceload(args: &[&str]) -> Option<Command> {
    let op = match args {
        ["add"] => ForceloadOp::Add {
            center: None,
            radius_h: 0,
            radius_v: 1,
        },
        ["add", rh] => ForceloadOp::Add {
            center: None,
            radius_h: parse_radius(rh)?,
            radius_v: 1,
        },
        ["add", rh, rv] => ForceloadOp::Add {
            center: None,
            radius_h: parse_radius(rh)?,
            radius_v: parse_radius(rv)?,
        },
        ["add", x, y, z] => ForceloadOp::Add {
            center: Some([x.parse().ok()?, y.parse().ok()?, z.parse().ok()?]),
            radius_h: 0,
            radius_v: 1,
        },
        ["add", x, y, z, rh] => ForceloadOp::Add {
            center: Some([x.parse().ok()?, y.parse().ok()?, z.parse().ok()?]),
            radius_h: parse_radius(rh)?,
            radius_v: 1,
        },
        ["add", x, y, z, rh, rv] => ForceloadOp::Add {
            center: Some([x.parse().ok()?, y.parse().ok()?, z.parse().ok()?]),
            radius_h: parse_radius(rh)?,
            radius_v: parse_radius(rv)?,
        },
        ["remove"] => ForceloadOp::Remove(ForceloadRemove::Here),
        ["remove", "all"] => ForceloadOp::Remove(ForceloadRemove::All),
        ["remove", id] => ForceloadOp::Remove(ForceloadRemove::Id(id.parse().ok()?)),
        ["remove", x, y, z] => ForceloadOp::Remove(ForceloadRemove::At([
            x.parse().ok()?,
            y.parse().ok()?,
            z.parse().ok()?,
        ])),
        ["list"] => ForceloadOp::List,
        ["query"] => ForceloadOp::Query { center: None },
        ["query", x, y, z] => ForceloadOp::Query {
            center: Some([x.parse().ok()?, y.parse().ok()?, z.parse().ok()?]),
        },
        _ => return None,
    };
    Some(Command::Forceload(op))
}

/// 与底座 `mw_world::MAX_TICKET_RADIUS` 保持一致（`mw-chat` 不直接依赖 `mw-world`）。
const MAX_RADIUS: u8 = 16;

fn parse_radius(raw: &str) -> Option<u8> {
    let r: u8 = raw.parse().ok()?;
    (r <= MAX_RADIUS).then_some(r)
}
