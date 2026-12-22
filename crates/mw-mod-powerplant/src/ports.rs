//! 口方块的角色，以及口机器的弱句柄。口是普通工场机器：管线像接机器一样接它，设备只持弱句柄，
//! 口被拆走后句柄失效，读写都当作没有。

use mw_machine::Factory;
use mw_machine::Machine;
use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::collections::BTreeMap;
use std::sync::{RwLock, Weak};

/// 口方块在设备里的角色。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Role {
    /// 控制器自己（汽轮机的叶轮放在它的输入里）。
    Controller,
    /// 能量口，带档位 1 至 7。
    Power(u8),
    /// 物料入口。
    ItemIn,
    /// 出料口。
    ItemOut,
    /// 通用流体入口。
    FluidIn,
    /// 通用流体出口，整机机组从这里出温水。
    FluidOut,
    /// 汽轮机进汽口。
    SteamIn,
    /// 汽轮机冷凝水出口。
    Condensate,
    /// 汽轮机进汽阀（功能方块，不是机器）。
    Valve,
    /// 富集堆冷却液口。
    Coolant,
    /// 富集堆增益液口。
    Booster,
    /// 富集堆废液口。
    Waste,
    /// 聚变料入口。
    FusionFuel,
    /// 等离子口。
    Plasma,
    /// 裂变堆芯与池式大堆芯的蒸汽口。
    SteamOut,
}

/// 口方块的登记编号表。方块表里没有的当作没有。
#[derive(Clone, Default)]
pub struct PortBlocks(BTreeMap<BlockId, Role>);

impl PortBlocks {
    /// 按当前世界的登记表解析全部口方块。
    pub fn new(blocks: &dyn BlockRegistry) -> Self {
        use mw_structure::power_plants as p;
        let mut map = BTreeMap::new();
        let mut put = |name: &str, role: Role| {
            if let Some(id) = blocks.lookup(name) {
                map.insert(id, role);
            }
        };
        for t in 1..=7u8 {
            put(&format!("{}_t{t}", p::ENERGY_PORT_PREFIX), Role::Power(t));
        }
        put(p::ITEM_IN_BLOCK, Role::ItemIn);
        put(p::ITEM_OUT_BLOCK, Role::ItemOut);
        for name in p::tiers(p::FLUID_IN_PREFIX) {
            put(&name, Role::FluidIn);
        }
        for name in p::tiers(p::FLUID_OUT_PREFIX) {
            put(&name, Role::FluidOut);
        }
        put(p::INLET_BLOCK, Role::SteamIn);
        put(p::OUTLET_BLOCK, Role::Condensate);
        put(p::VALVE_BLOCK, Role::Valve);
        put(p::COOLANT_BLOCK, Role::Coolant);
        put(p::BOOSTER_BLOCK, Role::Booster);
        put(p::WASTE_BLOCK, Role::Waste);
        put(p::FUEL_PORT_BLOCK, Role::FusionFuel);
        put(p::PLASMA_PORT_BLOCK, Role::Plasma);
        put(p::STEAM_PORT_BLOCK, Role::SteamOut);
        Self(map)
    }

    /// 方块对应的口角色。
    pub fn role(&self, block: BlockId) -> Option<Role> {
        self.0.get(&block).copied()
    }
}

type Handle = Option<Weak<RwLock<Machine>>>;

/// 一座成形设备的口：位置、角色与机器句柄。
#[derive(Clone, Default)]
pub struct Ports(Vec<(Role, BlockPos, Handle)>);

impl Ports {
    pub(crate) fn new(list: Vec<(Role, BlockPos)>) -> Self {
        Self(list.into_iter().map(|(r, p)| (r, p, None)).collect())
    }

    /// 口的位置与角色，按位置排序。
    pub fn list(&self) -> impl Iterator<Item = (Role, BlockPos)> + '_ {
        self.0.iter().map(|(r, p, _)| (*r, *p))
    }

    /// 某个角色的口数。
    pub fn count(&self, role: Role) -> usize {
        self.0.iter().filter(|(r, ..)| *r == role).count()
    }

    /// 句柄没接上或机器已被换掉的，按位置重新接；返回新接上的口位置与角色，调用方给它们开容量。
    pub(crate) fn relink(&mut self, factory: &Factory) -> Vec<(Role, BlockPos)> {
        let mut fresh = Vec::new();
        for (role, pos, h) in &mut self.0 {
            if h.as_ref().is_some_and(|w| w.strong_count() > 0) {
                continue;
            }
            *h = factory
                .machines
                .machine_at(*pos)
                .and_then(|id| factory.plant.machine_handle(id));
            if h.is_some() {
                fresh.push((*role, *pos));
            }
        }
        fresh
    }

    /// 对某个角色的每个已接上的口机器调用 `f`，按位置顺序。
    pub(crate) fn each(&self, role: Role, mut f: impl FnMut(&mut Machine)) {
        for (r, _, h) in &self.0 {
            if *r != role {
                continue;
            }
            if let Some(cell) = h.as_ref().and_then(Weak::upgrade) {
                f(&mut cell.write().unwrap_or_else(|e| e.into_inner()));
            }
        }
    }

    /// 对某个位置的口机器调用 `f`。
    pub(crate) fn at(&self, pos: BlockPos, f: impl FnOnce(&mut Machine)) {
        let found = self.0.iter().find(|(_, p, _)| *p == pos);
        if let Some(cell) = found.and_then(|(_, _, h)| h.as_ref()?.upgrade()) {
            f(&mut cell.write().unwrap_or_else(|e| e.into_inner()));
        }
    }

    /// 某个角色的入口口里有几件 `item`。
    pub(crate) fn items_in(&self, role: Role, item: u32) -> u32 {
        let mut n = 0u32;
        self.each(role, |m| n = n.saturating_add(m.input.count(item)));
        n
    }

    /// 从某个角色的入口口取走至多 `n` 件物品，返回实取数。
    pub(crate) fn take_items(&self, role: Role, item: u32, n: u32) -> u32 {
        let mut got = 0;
        self.each(role, |m| {
            if got < n {
                got += m.input.extract(item, n - got);
            }
        });
        got
    }

    /// 向某个角色的出口口放 `n` 件物品，返回实放数。
    pub(crate) fn put_items(&self, role: Role, item: u32, n: u32) -> u32 {
        let mut put = 0;
        self.each(role, |m| {
            if put < n {
                put += m.output.insert(item, n - put);
            }
        });
        put
    }

    /// 某个角色的出口口还放得下几件物品。
    pub(crate) fn item_space(&self, role: Role, item: u32) -> u32 {
        let mut space = 0u32;
        self.each(role, |m| space = space.saturating_add(m.output.space(item)));
        space
    }

    /// 某个角色的入口口罐里 `fluid` 的毫升数。
    pub(crate) fn fluid_in(&self, role: Role, fluid: u32) -> u32 {
        let mut ml = 0u32;
        self.each(role, |m| {
            for t in &m.tanks_in {
                let t = t.read().unwrap_or_else(|e| e.into_inner());
                if let Some((f, n)) = t.contents() {
                    if f == fluid {
                        ml = ml.saturating_add(n);
                    }
                }
            }
        });
        ml
    }

    /// 从某个角色的入口口罐里抽走至多 `ml` 毫升 `fluid`，返回实抽数。几个口平均抽，存得少的先抽空。
    pub(crate) fn drain_fluid(&self, role: Role, fluid: u32, ml: u32) -> u32 {
        let mut have = Vec::new();
        self.each(role, |m| {
            for t in &m.tanks_in {
                let held = t.read().unwrap_or_else(|e| e.into_inner()).contents();
                have.push(held.map_or(0, |(f, n)| if f == fluid { n } else { 0 }));
            }
        });
        let mut parts = share(&have, ml).into_iter();
        let mut got = 0;
        self.each(role, |m| {
            for (t, n) in m.tanks_in.iter().zip(&mut parts) {
                if n > 0 {
                    let mut t = t.write().unwrap_or_else(|e| e.into_inner());
                    got += t.drain(n).map_or(0, |(_, n)| n);
                }
            }
        });
        got
    }

    /// 某个角色的出口口罐里还放得下几毫升 `fluid`（罐空或已装同种流体才算）。
    pub(crate) fn fluid_space(&self, role: Role, fluid: u32) -> u32 {
        let mut space = 0u32;
        self.each(role, |m| {
            for t in &m.tanks_out {
                let t = t.read().unwrap_or_else(|e| e.into_inner());
                if t.contents().is_none_or(|(f, _)| f == fluid) {
                    space = space.saturating_add(t.space());
                }
            }
        });
        space
    }

    /// 向某个角色的出口口罐里放 `ml` 毫升 `fluid`，返回实放数。几个口平均放，快满的先放满，
    /// 所以没接管道的口不会把东西全占走。
    pub(crate) fn fill_fluid(&self, role: Role, fluid: u32, ml: u32) -> u32 {
        let mut room = Vec::new();
        self.each(role, |m| {
            for t in &m.tanks_out {
                let t = t.read().unwrap_or_else(|e| e.into_inner());
                let fits = t.contents().is_none_or(|(f, _)| f == fluid);
                room.push(if fits { t.space() } else { 0 });
            }
        });
        let mut parts = share(&room, ml).into_iter();
        let mut put = 0;
        self.each(role, |m| {
            for (t, n) in m.tanks_out.iter().zip(&mut parts) {
                if n > 0 {
                    let mut t = t.write().unwrap_or_else(|e| e.into_inner());
                    put += t.fill(fluid, n).unwrap_or(0);
                }
            }
        });
        put
    }
}

/// 把 `total` 平均分给各个上限为 `limits` 的口：上限小的先给满，余量再平分给其余的；
/// 除不尽的零头归上限最大的口，上限相同时归排在后面的。
fn share(limits: &[u32], total: u32) -> Vec<u32> {
    let mut order: Vec<usize> = (0..limits.len()).collect();
    order.sort_by_key(|&i| limits[i]);
    let mut out = vec![0; limits.len()];
    let mut left = total;
    for (k, &i) in order.iter().enumerate() {
        out[i] = limits[i].min(left / (order.len() - k) as u32);
        left -= out[i];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::share;

    #[test]
    fn ports_share_evenly_and_small_ones_fill_first() {
        assert_eq!(share(&[8_000; 4], 3_200), [800; 4]);
        // 第二个口只剩 10：给满它，其余 90 分给两个口。
        assert_eq!(share(&[100, 10, 100], 100), [45, 10, 45]);
        // 除不尽的零头归最后一个。
        assert_eq!(share(&[9, 9, 9], 10), [3, 3, 4]);
        // 装不下就到上限为止。
        assert_eq!(share(&[5, 0, 7], 100), [5, 0, 7]);
        assert!(share(&[], 5).is_empty());
    }
}
