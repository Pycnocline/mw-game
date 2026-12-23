//! 相邻站点的动作：每次推进后，动手的站点对贴着它的受动站点做一下。接口见 `mw_runtime::sites::supply_link`。

use crate::SiteHost;
use mw_runtime::sites::supply_link::{Hand, Hands};
use mw_runtime::sites::SiteViews;
use mw_world::BlockPos;

/// 一个登记了动手或受动的站点模块。
#[derive(Clone, Copy)]
pub(crate) enum HandWatch {
    Hands(&'static str, fn(&SiteHost) -> Vec<(BlockPos, Hand)>),
    Handled(&'static str, fn(&SiteHost, BlockPos) -> bool),
}

fn hands<V: Hands + Send + Sync + 'static>(host: &SiteHost) -> Vec<(BlockPos, Hand)> {
    let Some(views) = host.snapshot::<SiteViews<V>>() else {
        return Vec::new();
    };
    views
        .iter()
        .filter_map(|(p, v)| Some((BlockPos::new(p.x, p.y, p.z), v.hand()?)))
        .collect()
}

fn present<V: Send + Sync + 'static>(host: &SiteHost, pos: BlockPos) -> bool {
    let at = mw_runtime::BlockPos::new(pos.x, pos.y, pos.z);
    host.snapshot::<SiteViews<V>>()
        .is_some_and(|views| views.get(&at).is_some())
}

impl SiteHost {
    /// 登记 `target` 站点（视图类型 `V`）会对邻格站点动手。
    pub fn watch_hands<V: Hands + Send + Sync + 'static>(&mut self, target: &'static str) {
        self.hands.push(HandWatch::Hands(target, hands::<V>));
    }

    /// 登记 `target` 站点（视图类型 `V`）接受邻格站点的动作。
    pub fn watch_handled<V: Send + Sync + 'static>(&mut self, target: &'static str) {
        self.hands.push(HandWatch::Handled(target, present::<V>));
    }

    /// 按动手站点位置升序、邻格固定顺序各做一下。
    pub(crate) fn pump_hands(&mut self) -> Result<(), String> {
        const AROUND: [[i32; 3]; 6] = [
            [1, 0, 0],
            [-1, 0, 0],
            [0, 1, 0],
            [0, -1, 0],
            [0, 0, 1],
            [0, 0, -1],
        ];
        let watches = self.hands.clone();
        for w in &watches {
            let HandWatch::Hands(source, list) = *w else {
                continue;
            };
            'arm: for (pos, hand) in list(self) {
                let (op, args) = match &hand {
                    Hand::Put(item) => ("store", format!("{item} 1")),
                    Hand::Start(recipe) => ("infuse", recipe.clone()),
                };
                for d in AROUND {
                    let at = pos.offset(d);
                    for other in &watches {
                        let HandWatch::Handled(target, has) = *other else {
                            continue;
                        };
                        // 受动方拒绝（忙、放不下）不改状态，留着下次再试。
                        if has(self, at) && self.command(target, op, at, &args).is_ok() {
                            self.command(source, "done", pos, "")?;
                            continue 'arm;
                        }
                    }
                }
            }
        }
        Ok(())
    }
}
