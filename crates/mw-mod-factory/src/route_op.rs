//! 调度节点的设置文本：`route:` 开头的一行，设置落在管件上，经 `Kind::Configure` 走联机与重放。
//!
//! | 文本 | 作用 |
//! | --- | --- |
//! | `route:clear` | 清空模块、扩位件和下单 |
//! | `route:kits:<0..2>` | 扩位件数，每件多一个模块位 |
//! | `route:add:receive:<键或*>:<优先级>` | 收货模块，`*` 收任何物品 |
//! | `route:add:supply:<键,键或*>:<保留量>` | 供货模块，`*` 列出全部物品 |
//! | `route:add:maintain:<键>:<目标件数>` | 维持模块 |
//! | `route:add:desk` | 请求台模块 |
//! | `route:add:extract:<档位0..2>:<键,键或*>` | 抽出模块 |
//! | `route:add:sweep` / `route:add:terminus:<容量>` | 清扫模块 / 兜底模块 |
//! | `route:del:<序号>` | 拆第几个模块（从 0 数） |
//! | `route:order:<键>:<件数>` | 向网络下单，要有请求台模块 |

/// 调度节点设置的前缀。
pub const ROUTE_PREFIX: &str = "route:";

/// 要装的模块，物品是登记键，还没解析成编号。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RouteAdd<'a> {
    /// 收货：物品键（`None` 收任何物品）、优先级。
    Receive(Option<&'a str>, u32),
    /// 供货：名单（空为全部）、保留量。
    Supply(Vec<&'a str>, u32),
    /// 维持：物品键、目标件数。
    Maintain(&'a str, u32),
    /// 请求台。
    Desk,
    /// 抽出：档位、名单（空为全部）。
    Extract(u8, Vec<&'a str>),
    /// 清扫。
    Sweep,
    /// 兜底：容量。
    Terminus(u32),
}

/// 一条调度节点设置。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RouteOp<'a> {
    /// 清空。
    Clear,
    /// 设扩位件数。
    Kits(u8),
    /// 装模块。
    Add(RouteAdd<'a>),
    /// 拆模块。
    Del(usize),
    /// 下单：物品键、件数。
    Order(&'a str, u32),
}

fn keys(s: &str) -> Vec<&str> {
    s.split(',')
        .filter(|k| !k.is_empty() && *k != "*")
        .collect()
}

/// 解析一行设置；不是 `route:` 开头或格式不对为 `None`。
pub fn parse_route(spec: &str) -> Option<RouteOp<'_>> {
    let rest = spec.strip_prefix(ROUTE_PREFIX)?;
    let parts: Vec<&str> = rest.split(':').collect();
    Some(match parts.as_slice() {
        ["clear"] => RouteOp::Clear,
        ["kits", n] => RouteOp::Kits(n.parse().ok()?),
        ["del", i] => RouteOp::Del(i.parse().ok()?),
        ["order", item, n] if !item.is_empty() => RouteOp::Order(item, n.parse().ok()?),
        ["add", "desk"] => RouteOp::Add(RouteAdd::Desk),
        ["add", "sweep"] => RouteOp::Add(RouteAdd::Sweep),
        ["add", "terminus", cap] => RouteOp::Add(RouteAdd::Terminus(cap.parse().ok()?)),
        ["add", "receive", item, prio] => {
            let item = (*item != "*" && !item.is_empty()).then_some(*item);
            RouteOp::Add(RouteAdd::Receive(item, prio.parse().ok()?))
        }
        ["add", "supply", list, reserve] => {
            RouteOp::Add(RouteAdd::Supply(keys(list), reserve.parse().ok()?))
        }
        ["add", "maintain", item, target] if !item.is_empty() => {
            RouteOp::Add(RouteAdd::Maintain(item, target.parse().ok()?))
        }
        ["add", "extract", tier, list] => {
            RouteOp::Add(RouteAdd::Extract(tier.parse().ok()?, keys(list)))
        }
        _ => return None,
    })
}

/// 名单写回文本：空名单写 `*`。
pub fn route_keys(keys: &[String]) -> String {
    if keys.is_empty() {
        "*".to_owned()
    } else {
        keys.join(",")
    }
}
