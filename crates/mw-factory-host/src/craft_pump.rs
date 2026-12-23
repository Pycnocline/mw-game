//! 箱子泵：把站点排出的取料出货（见 `mw_runtime::sites::craft_link`）在箱子里原子地办掉。
//! 单机与服务端共用：单机箱子就是存档箱子；服务端在刷新之后、写回之前调用。

use crate::{FactoryState, SiteHost};
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_mod_logistics::site::ChestAccess;
use mw_runtime::sites::craft_link::{BesideChest, CraftRequest, CraftRequests, FedByChest};
use mw_runtime::sites::SiteViews;
use mw_world::{BlockPos, World};

/// 登记过的取料出货来源。
#[derive(Clone, Copy)]
pub(crate) struct CraftWatch {
    requests: fn(&SiteHost) -> Vec<CraftRequest>,
    target: &'static str,
}

fn requests<V: CraftRequests + Send + Sync + 'static>(host: &SiteHost) -> Vec<CraftRequest> {
    host.snapshot::<V>()
        .map(CraftRequests::craft_requests)
        .unwrap_or_default()
}

fn beside<V: BesideChest + Send + Sync + 'static>(host: &SiteHost) -> Vec<CraftRequest> {
    let Some(views) = host.snapshot::<SiteViews<V>>() else {
        return Vec::new();
    };
    let at = |x, y, z| mw_runtime::BlockPos::new(x, y, z);
    views
        .iter()
        .filter_map(|(p, v)| Some((p, v.chest_order()?)))
        .flat_map(|(p, (inputs, output, batch))| {
            [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|(dx, dz)| CraftRequest {
                pos: at(p.x, p.y, p.z),
                chest: at(p.x + dx, p.y, p.z + dz),
                inputs: inputs.clone(),
                output: output.clone(),
                batch,
            })
        })
        .collect()
}

/// 一个从箱子收料的站点模块。
#[derive(Clone, Copy)]
pub(crate) struct FeedWatch {
    wants: fn(&SiteHost) -> Vec<Want>,
    target: &'static str,
}

type Want = (BlockPos, Vec<(&'static str, u32)>);

fn wants<V: FedByChest + Send + Sync + 'static>(host: &SiteHost) -> Vec<Want> {
    let Some(views) = host.snapshot::<SiteViews<V>>() else {
        return Vec::new();
    };
    views
        .iter()
        .map(|(p, v)| (BlockPos::new(p.x, p.y, p.z), v.wanted()))
        .filter(|(_, w)| !w.is_empty())
        .collect()
}

/// 取出至多 `n` 件 `item`，返回实际取到的件数。
fn take(store: &mut dyn ItemStore, item: u32, n: u32) -> u32 {
    let mut got = 0;
    while got < n {
        match store.take(n - got, &|i| i == item) {
            Some(s) if s.count > 0 => got += s.count,
            _ => break,
        }
    }
    got
}

fn give(store: &mut dyn ItemStore, item: u32, n: u32) -> u32 {
    let mut put = 0;
    while put < n {
        let m = store.give(Stack {
            item,
            count: n - put,
        });
        if m == 0 {
            break;
        }
        put += m;
    }
    put
}

/// 料齐且产物放得下才动箱子，否则原样退回。返回是否办成。
fn exchange(store: &mut dyn ItemStore, inputs: &[(u32, u32)], output: (u32, u32)) -> bool {
    let mut taken = Vec::new();
    for &(item, n) in inputs {
        let got = take(store, item, n);
        taken.push((item, got));
        if got < n {
            for (item, got) in taken {
                give(store, item, got);
            }
            return false;
        }
    }
    let put = give(store, output.0, output.1);
    if put < output.1 {
        take(store, output.0, put);
        for (item, got) in taken {
            give(store, item, got);
        }
        return false;
    }
    true
}

impl SiteHost {
    /// 登记 `target` 站点系统（视图类型 `V`）的取料出货请求。
    pub fn watch_crafts<V: CraftRequests + Send + Sync + 'static>(&mut self, target: &'static str) {
        self.crafts.push(CraftWatch {
            requests: requests::<V>,
            target,
        });
    }

    /// 登记 `target` 站点（视图类型 `V`）从四面或上方的箱子收料。
    pub fn watch_fed_by_chest<V: FedByChest + Send + Sync + 'static>(
        &mut self,
        target: &'static str,
    ) {
        self.feeds.push(FeedWatch {
            wants: wants::<V>,
            target,
        });
    }

    /// 登记 `target` 站点（视图类型 `V`）向贴着它的箱子取料出货。
    pub fn watch_beside_chest<V: BesideChest + Send + Sync + 'static>(
        &mut self,
        target: &'static str,
    ) {
        self.crafts.push(CraftWatch {
            requests: beside::<V>,
            target,
        });
    }
}

impl FactoryState {
    /// 办掉当前所有办得了的请求，返回办成的单数。箱子还没建句柄时本次只建立，下次再办，
    /// 保证服务端先刷新过内容；上锁不让设备碰的箱子跳过。
    pub fn craft_sites(&mut self, world: &World, chests: &mut impl ChestAccess) -> usize {
        let Some(sites) = &mut self.sites else {
            return 0;
        };
        let mut done = feed(sites, self.industry.items(), world, chests);
        for w in sites.crafts.clone() {
            // 同一座站点可能对几只箱子各排一单，办成一单就够了。
            let mut served = Vec::new();
            for r in (w.requests)(sites) {
                if served.contains(&r.pos) {
                    continue;
                }
                let at = BlockPos::new(r.chest.x, r.chest.y, r.chest.z);
                let device = BlockPos::new(r.pos.x, r.pos.y, r.pos.z);
                if !chests.is_chest_block(world, at) {
                    continue;
                }
                let known = chests.chest_identity(at).is_some();
                let Some((_, store)) = chests.chest_endpoint(world, at) else {
                    continue;
                };
                let locked = chests
                    .ports()
                    .and_then(|p| p.connect(at, device))
                    .is_some_and(|p| !p.allows());
                if !known || locked {
                    continue;
                }
                let items = self.industry.items();
                let id = |key: &str| items.id(key).map(|i| i.0);
                let inputs: Option<Vec<(u32, u32)>> =
                    r.inputs.iter().map(|(k, n)| Some((id(k)?, *n))).collect();
                let (Some(inputs), Some(out)) = (inputs, id(&r.output.0)) else {
                    continue;
                };
                let mut store = store.write().unwrap_or_else(|e| e.into_inner());
                if !exchange(&mut *store, &inputs, (out, r.output.1)) {
                    continue;
                }
                match sites.command(w.target, "crafted", device, &r.batch.to_string()) {
                    Ok(_) => {
                        served.push(r.pos);
                        done += 1;
                    }
                    // 同一调用里刚读到的请求不该被拒；真被拒就把箱子还原，免得白扣料。
                    Err(e) => {
                        eprintln!("工作台答复失败：{e}");
                        take(&mut *store, out, r.output.1);
                        for (item, n) in inputs {
                            give(&mut *store, item, n);
                        }
                    }
                }
            }
        }
        done
    }
}

/// 给收料站点各取一种，一次至多它要的件数。规则同取料出货：句柄刚建的和上锁的箱子跳过。
fn feed(
    sites: &mut SiteHost,
    items: &mw_items::ItemRegistry,
    world: &World,
    chests: &mut impl ChestAccess,
) -> usize {
    const FROM: [[i32; 3]; 5] = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1], [0, 1, 0]];
    let mut done = 0;
    for w in sites.feeds.clone() {
        'site: for (pos, wanted) in (w.wants)(sites) {
            for d in FROM {
                let at = pos.offset(d);
                if !chests.is_chest_block(world, at) {
                    continue;
                }
                let known = chests.chest_identity(at).is_some();
                let Some((_, store)) = chests.chest_endpoint(world, at) else {
                    continue;
                };
                let locked = chests
                    .ports()
                    .and_then(|p| p.connect(at, pos))
                    .is_some_and(|p| !p.allows());
                if !known || locked {
                    continue;
                }
                let mut store = store.write().unwrap_or_else(|e| e.into_inner());
                for &(key, max) in &wanted {
                    let Some(id) = items.id(key) else {
                        continue;
                    };
                    let got = take(&mut *store, id.0, max);
                    if got == 0 {
                        continue;
                    }
                    match sites.command(w.target, "store", pos, &format!("{key} {got}")) {
                        Ok(_) => done += 1,
                        Err(e) => {
                            eprintln!("站点收料失败：{e}");
                            give(&mut *store, id.0, got);
                        }
                    }
                    continue 'site;
                }
            }
        }
    }
    done
}
