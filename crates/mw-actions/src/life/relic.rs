//! 遗物箱的规划：找一个确定的空格，并算出能放进去的物品。

use super::LifeViews;
use crate::base::keys::res_key;
use mw_mod_containers::{ContainersDomain, ContainersRead, ContainersStage, Plan, CHEST_SLOTS};
use mw_runtime::action::{Domain, Reject, ResKey};
use mw_world::{BlockId, AIR};
use std::collections::BTreeMap;

/// 遗物箱名与格数，登记了铁箱就用铁箱，否则退回普通箱。与单机现有遗物一致；
/// 格数须等于宿主对应箱子方块的格数（铁箱 54，普通箱 `CHEST_SLOTS`），否则放不进去。
const RELIC_BLOCKS: [(&str, usize); 2] = [("base:chest_iron", 54), ("base:chest", CHEST_SLOTS)];

/// 一个遗物箱的规划。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelicPlan {
    /// 箱子所在格。
    pub pos: [i32; 3],
    /// 箱子的方块编号。
    pub block: BlockId,
    /// 箱子格数。
    pub slots: u32,
    /// 实际移入箱子的物品，按物品键升序；玩家只扣这些。
    pub moved: Vec<(ResKey, u32)>,
}

impl RelicPlan {
    /// 移入的总件数。
    pub fn total(&self) -> u32 {
        self.moved.iter().fold(0, |n, (_, c)| n.saturating_add(*c))
    }
}

/// 玩家当前背包（主背包加收纳包，合成格和光标上的先收回）里的全部物品，按物品键合并。
fn belongings(v: &LifeViews<'_>, player: u64) -> Result<BTreeMap<ResKey, u32>, Reject> {
    let core = v.base.player.core(player).ok_or(Reject::Missing)?;
    let reg = v.base.player.registry();
    let mut inv = core.active().clone();
    inv.stow_held(reg);
    let mut all = BTreeMap::new();
    for s in [&inv.inv, &inv.pack]
        .into_iter()
        .flat_map(|i| i.slots().iter().flatten())
    {
        let n = all.entry(res_key(reg, *s)).or_insert(0u32);
        *n = n.saturating_add(s.count);
    }
    Ok(all)
}

/// 候选格：脚下格的 3×3×3 邻域，按固定顺序，不含玩家自己占的两格。
fn candidates(home: [i32; 3]) -> impl Iterator<Item = [i32; 3]> {
    (0..27)
        .map(|i| [i % 3 - 1, i / 9, (i / 3) % 3 - 1])
        .filter(|d| !(d[0] == 0 && d[2] == 0 && d[1] < 2))
        .filter_map(move |d| {
            let mut p = home;
            for k in 0..3 {
                p[k] = p[k].checked_add(d[k])?;
            }
            Some(p)
        })
}

/// 在一个空箱的暂存镜像上逐种试放，算出能放下的数量。放不下的整种或部分不计入。
fn fit(
    view: &(dyn ContainersRead + 'static),
    pos: [i32; 3],
    slots: u32,
    want: BTreeMap<ResKey, u32>,
) -> Vec<(ResKey, u32)> {
    let mut stage = ContainersStage::default();
    if ContainersDomain::apply(
        view,
        &mut stage,
        &Plan::Create {
            pos,
            slots,
            furnace: false,
        },
    )
    .is_err()
    {
        return Vec::new();
    }
    let put = |stage: &mut ContainersStage, key: &ResKey, n: u32| {
        let plan = Plan::Put {
            pos,
            stacks: vec![(key.clone(), n)],
        };
        ContainersDomain::apply(view, stage, &plan)
    };
    let mut moved = Vec::new();
    for (key, n) in want {
        match put(&mut stage, &key, n) {
            Ok(()) => moved.push((key, n)),
            Err(Reject::NoSpace { short, .. }) if short < n => {
                if put(&mut stage, &key, n - short).is_ok() {
                    moved.push((key, n - short));
                }
            }
            Err(_) => {}
        }
    }
    moved
}

/// 规划遗物箱。没有可搬的物品、没有空格或没有登记箱子方块时返回 `None`，物品留在身上。
/// 脚下区块未加载返回 `Missing`。
pub(crate) fn plan(v: &LifeViews<'_>, player: u64) -> Result<Option<RelicPlan>, Reject> {
    let want = belongings(v, player)?;
    let feet = v.base.player.core(player).ok_or(Reject::Missing)?.pose.pos;
    let home = feet.map(|c| c.floor() as i32);
    v.base.terrain.block(home).ok_or(Reject::Missing)?;
    let Some((block, slots)) = RELIC_BLOCKS
        .iter()
        .find_map(|(name, slots)| v.base.terrain.block_id(name).map(|b| (b, *slots as u32)))
    else {
        return Ok(None);
    };
    let free = |p: &[i32; 3]| {
        v.base.terrain.block(*p) == Some(AIR)
            && !v.base.terrain.solid(*p)
            && v.base.containers.chest(*p).is_none()
    };
    let Some(pos) = candidates(home).find(free) else {
        return Ok(None);
    };
    let moved = fit(v.base.containers, pos, slots, want);
    if moved.is_empty() {
        return Ok(None);
    }
    Ok(Some(RelicPlan {
        pos,
        block,
        slots,
        moved,
    }))
}
