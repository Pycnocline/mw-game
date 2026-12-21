//! 预演里可以试的改动，和网页指令同一批：下单、选配方、维持库存。

use mw_factory_host::FactoryState;
use mw_world::BlockPos;

/// 一项改动。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// 在请求桌下单。
    Order {
        /// 请求桌坐标。
        desk: [i32; 3],
        /// 物品键。
        item: String,
        /// 件数。
        qty: u32,
    },
    /// 给机器锁定配方，`None` 回到按料自动。
    Recipe {
        /// 机器坐标。
        at: [i32; 3],
        /// 配方编号。
        recipe: Option<u32>,
    },
    /// 在调度节点上维持库存。
    Target {
        /// 节点坐标。
        node: [i32; 3],
        /// 物品键。
        item: String,
        /// 至少保有的件数。
        keep: u32,
    },
}

fn at([x, y, z]: [i32; 3]) -> BlockPos {
    BlockPos::new(x, y, z)
}

impl Change {
    pub(crate) fn apply(&self, state: &mut FactoryState) -> Result<(), String> {
        let industry = &mut state.industry;
        match self {
            Self::Order { desk, item, qty } => {
                industry.configure(at(*desk), &format!("route:order:{item}:{qty}"))
            }
            Self::Recipe { at: pos, recipe } => industry.set_machine_recipe(at(*pos), *recipe),
            Self::Target { node, item, keep } => {
                // 同一种物品已有维持模块时换掉它，和游戏内网页指令一致。
                let node = at(*node);
                let prefix = format!("route:add:maintain:{item}:");
                let old = industry
                    .config_of(node)
                    .into_iter()
                    .filter(|l| l.starts_with("route:add:"))
                    .enumerate()
                    .find(|(_, l)| l.starts_with(&prefix));
                if let Some((i, _)) = &old {
                    industry.configure(node, &format!("route:del:{i}"))?;
                }
                let done = industry.configure(node, &format!("{prefix}{keep}"));
                if let (Err(_), Some((_, line))) = (&done, old) {
                    let _ = industry.configure(node, &line);
                }
                done
            }
        }
    }
}
