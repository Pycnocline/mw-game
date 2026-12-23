//! 阵列站点：跟踪控制器，按结构识别结果登记或撤掉电网储能，并在改建与失效时保留存量。

use crate::parts::{Part, Parts};
use mw_machine::{Factory, SiteKind, SiteSpec};
use mw_power::{rated_power, ChargeMode, Energy};
use mw_structure::Formed;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, WorldEvent, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};

/// 储能在电网里的优先序号，与储能柜一致。
const PRIORITY: u8 = 2;
/// 本模块在电网端子里的名字，与别的接线模块各管各的端子。
const OWNER: &str = "storage";
/// 毫单位每单位。
const MILLI: u64 = 1000;

/// 一座阵列的全部端子，首项是主口。
type Terminals = Vec<(BlockPos, SiteSpec)>;

/// 储能阵列站点。
pub struct StorageSite {
    parts: Parts,
    tracked: BTreeSet<BlockPos>,
    /// 当前入网的阵列：控制器位置到它的电网端子位置。
    pub(crate) rows: BTreeMap<BlockPos, BlockPos>,
    /// 没有入网的存量（读档后等结构成形，或结构暂时失效），毫单位。
    pub(crate) pending: BTreeMap<BlockPos, Energy>,
    /// 设成“全部来源”的控制器：燃料发电机也给它充电。不在表里的只收富余的免费能量。
    pub(crate) charge_any: BTreeSet<BlockPos>,
    /// 当前入网阵列的端子描述，改设置时照着重新登记。
    specs: BTreeMap<BlockPos, Terminals>,
}

impl StorageSite {
    /// 在方块表里解析部件。
    pub fn new(blocks: &dyn BlockRegistry) -> Self {
        Self {
            parts: Parts::new(blocks),
            tracked: BTreeSet::new(),
            rows: BTreeMap::new(),
            pending: BTreeMap::new(),
            charge_any: BTreeSet::new(),
            specs: BTreeMap::new(),
        }
    }

    /// 蓝图 JSON，方块表缺少任一方块时不给，旧宿主照常运行。
    pub fn blueprint(blocks: &dyn BlockRegistry) -> Option<String> {
        mw_structure::array_blueprint::array_block_names()
            .iter()
            .all(|n| blocks.lookup(n).is_some())
            .then(mw_structure::array_blueprint::array_blueprint_json)
    }

    /// 当前入网的阵列数。
    pub fn count(&self) -> usize {
        self.rows.len()
    }

    /// 这座阵列收不收燃料发电机的电；不是入网的阵列为 `None`。
    pub fn charges_from_any(&self, controller: BlockPos) -> Option<bool> {
        self.rows
            .contains_key(&controller)
            .then(|| self.charge_any.contains(&controller))
    }

    /// 设定充电来源：`any` 为真时燃料发电机也为充电运行，否则只收富余的免费能量（默认）。
    /// 存量不变。不是入网的阵列返回 `false`。
    pub fn set_charge_from_any(
        &mut self,
        factory: &mut Factory,
        controller: BlockPos,
        any: bool,
    ) -> bool {
        let Some(old) = self.charges_from_any(controller) else {
            return false;
        };
        if old == any {
            return true;
        }
        if any {
            self.charge_any.insert(controller);
        } else {
            self.charge_any.remove(&controller);
        }
        let mut next = self.specs.clone();
        if let Some(SiteKind::Store { charge, .. }) = next
            .get_mut(&controller)
            .and_then(|t| t.first_mut())
            .map(|(_, s)| &mut s.kind)
        {
            *charge = mode(any);
        }
        self.install(factory, next);
        true
    }

    fn observe(&mut self, pos: BlockPos, block: mw_world::BlockId) {
        if Some(block) == self.parts.controller {
            self.tracked.insert(pos);
        }
    }

    /// 在结构复检完成后更新阵列。`formed` 回答某个控制器位置当前成形的结构。
    pub fn apply(
        &mut self,
        factory: &mut Factory,
        world: &dyn BlockAccess,
        events: &[WorldEvent],
        formed: impl Fn(BlockPos) -> Option<Formed>,
    ) {
        if events.is_empty() {
            return;
        }
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, old, new } => {
                    if old != new && Some(old) == self.parts.controller {
                        self.tracked.remove(&pos);
                        self.charge_any.remove(&pos);
                    }
                    self.observe(pos, new);
                }
                WorldEvent::ChunkLoaded(c)
                    if mw_world::chunk_may_have(world, c, |b| Some(b) == self.parts.controller) =>
                {
                    for x in 0..CHUNK_SIZE {
                        for y in 0..CHUNK_SIZE {
                            for z in 0..CHUNK_SIZE {
                                let p = c.origin().offset([x, y, z]);
                                if let Some(b) = world.block(p) {
                                    self.observe(p, b);
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        self.refresh(factory, world, formed);
    }

    /// 一座成形阵列的电网描述：每个能量口一个端子，首项是记存量的主口，其余共用它的存量。
    /// 主口取功率上限最大的口（并列取位置靠前者），整座阵列的充放上限就是它的上限。
    /// 没有真口或没有够档的单元时不入网。
    fn describe(&self, world: &dyn BlockAccess, info: &Formed, any: bool) -> Option<Terminals> {
        let parts: Vec<(BlockPos, Part)> = info
            .cells
            .iter()
            .filter_map(|&p| Some((p, self.parts.part(world.block(p)?)?)))
            .collect();
        let shell = parts
            .iter()
            .filter_map(|(_, p)| match p {
                Part::Shell(t) => Some(*t),
                _ => None,
            })
            .min()
            .unwrap_or(0);
        let (mut capacity, mut leak) = (0u64, 0u64);
        for (_, p) in &parts {
            if let Part::Cell {
                min_shell,
                capacity_units,
                leak: cell_leak,
            } = p
            {
                if *min_shell <= shell {
                    capacity += capacity_units * MILLI;
                    leak += cell_leak;
                }
            }
        }
        let mut ports: Vec<(BlockPos, u8, u8)> = parts
            .iter()
            .filter_map(|&(p, part)| match part {
                Part::Port { tier, width } => Some((p, tier, width)),
                _ => None,
            })
            .collect();
        let limit = |tier, width| rated_power(tier) * u64::from(width);
        ports.sort_by_key(|&(p, tier, width)| (std::cmp::Reverse(limit(tier, width)), p));
        let (at, ..) = *ports.first()?;
        let store = SiteKind::Store {
            capacity,
            leak,
            charge: mode(any),
        };
        let terminals = ports.into_iter().map(|(p, tier, width)| {
            let kind = if p == at {
                store
            } else {
                SiteKind::StorePort { of: at }
            };
            let spec = SiteSpec {
                tier,
                width,
                priority: PRIORITY,
                kind,
            };
            (p, spec)
        });
        (capacity > 0).then(|| terminals.collect())
    }

    fn refresh(
        &mut self,
        factory: &mut Factory,
        world: &dyn BlockAccess,
        formed: impl Fn(BlockPos) -> Option<Formed>,
    ) {
        let mut next = BTreeMap::new();
        for &ctl in &self.tracked {
            if world.block(ctl) != self.parts.controller {
                continue;
            }
            let Some(info) = formed(ctl) else { continue };
            if let Some(d) = self.describe(world, &info, self.charge_any.contains(&ctl)) {
                next.insert(ctl, d);
            }
        }
        self.install(factory, next);
    }

    /// 把端子换成 `next`，各阵列的存量按控制器位置带过去。
    fn install(&mut self, factory: &mut Factory, next: BTreeMap<BlockPos, Terminals>) {
        // 先读出现有储能里的存量，换规格或撤掉时按控制器位置带走。
        let mut held: BTreeMap<BlockPos, Energy> = BTreeMap::new();
        for (&ctl, &at) in &self.rows {
            if let Some(i) = factory.power.site_store(at) {
                held.insert(ctl, factory.plant.grid().stored(i));
            }
        }
        // 两座阵列挨着时一个口可能被数到两次，主口不让附加口顶掉。
        let mut want: BTreeMap<BlockPos, SiteSpec> = next.values().flatten().copied().collect();
        want.extend(next.values().map(|ports| ports[0]));
        let want: Vec<(BlockPos, SiteSpec)> = want.into_iter().collect();
        factory.set_site_terminals_for(OWNER, &want);
        for (&ctl, ports) in &next {
            let at = ports[0].0;
            let parked = self.pending.remove(&ctl);
            let energy = held.remove(&ctl).or(parked);
            if let (Some(e), Some(i)) = (energy, factory.power.site_store(at)) {
                factory.plant.grid_mut().set_stored(i, e);
            }
        }
        // 没有入网的存量留在待接手表，修好结构后接回。
        self.pending.extend(held);
        self.rows = next.iter().map(|(&c, ports)| (c, ports[0].0)).collect();
        self.specs = next;
    }
}

fn mode(any: bool) -> ChargeMode {
    match any {
        true => ChargeMode::Any,
        false => ChargeMode::FreeOnly,
    }
}
