//! 在途货物独立于可卸载的区块。按有方向的整条路径保存，以免换线后串货。
use mw_logistics::belt::{LineState, SlotState};
use mw_logistics::fluid::{FluidLineState, FluidSegment, TICK_MS};
use mw_logistics::net::Chain;
use mw_logistics::tier::{Class, Material, PipeRules, Size, TierRules};
use mw_machine::Dropped;
use mw_runtime::{Reader, Writer};
use mw_world::{BlockAccess, BlockPos, World};
use std::collections::{BTreeMap, BTreeSet};

/// 路线里每格的档位字节：最高位表示宽管，低位是档位。旧存档没有这一位。
pub(super) const WIDE_BIT: u8 = 0x80;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Route {
    src: BlockPos,
    dst: BlockPos,
    pipe: Vec<(BlockPos, u8)>,
}

impl Route {
    pub fn of(c: &Chain) -> Self {
        Self {
            src: c.source,
            dst: c.target,
            pipe: c
                .cells
                .iter()
                .copied()
                .zip(c.tiers.iter().copied())
                .enumerate()
                .map(|(i, (p, t))| {
                    let wide = c.wide.get(i).copied().unwrap_or(false);
                    (p, if wide { t | WIDE_BIT } else { t })
                })
                .collect(),
        }
    }
    pub(super) fn first_cell(&self) -> BlockPos {
        self.pipe[0].0
    }
    pub(super) fn to_chain(
        &self,
        family: mw_logistics::conduit::Family,
        tag: mw_logistics::tag::Tag,
    ) -> Chain {
        Chain {
            family,
            tag,
            cells: self.pipe.iter().map(|&(p, _)| p).collect(),
            tiers: self.pipe.iter().map(|&(_, t)| t & !WIDE_BIT).collect(),
            wide: self.pipe.iter().map(|&(_, t)| t & WIDE_BIT != 0).collect(),
            source: self.src,
            target: self.dst,
        }
    }
    /// 整条路线换到新位置；有一格没有去处就是 `None`。
    pub(super) fn moved(&self, to: impl Fn(BlockPos) -> Option<BlockPos>) -> Option<Self> {
        let pipe = self.pipe.iter().map(|&(p, t)| Some((to(p)?, t)));
        Some(Self {
            src: to(self.src)?,
            dst: to(self.dst)?,
            pipe: pipe.collect::<Option<_>>()?,
        })
    }
    fn loaded(&self, world: &World) -> bool {
        world.block(self.src).is_some()
            && world.block(self.dst).is_some()
            && self.pipe.iter().all(|(p, _)| world.block(*p).is_some())
    }
}

pub(super) type Parked<S> = BTreeMap<Route, S>;

pub(super) trait Payload: Sized {
    fn encode(&self, w: &mut Writer, name: &dyn Fn(u32) -> Option<String>) -> Result<(), String>;
    fn decode(
        r: &mut Reader<'_>,
        row: &Route,
        id: &dyn Fn(&str) -> Option<u32>,
    ) -> Result<Self, String>;
    fn release(&self, pos: BlockPos) -> Dropped;
    fn count(&self) -> u32;
}

impl Payload for LineState {
    fn encode(&self, w: &mut Writer, name: &dyn Fn(u32) -> Option<String>) -> Result<(), String> {
        for slot in &self.slots {
            if let Some(s) = slot {
                w.u8(1)
                    .str(&name(s.item).ok_or("管中物品未登记")?)
                    .u32(s.count)
                    .u32(s.elapsed);
            } else {
                w.u8(0);
            }
        }
        Ok(())
    }
    fn decode(
        r: &mut Reader<'_>,
        row: &Route,
        id: &dyn Fn(&str) -> Option<u32>,
    ) -> Result<Self, String> {
        let mut slots = Vec::new();
        for &(_, tier) in &row.pipe {
            match r.u8()? {
                0 => slots.push(None),
                1 => {
                    let item = id(r.str()?).ok_or("无法还原管中物品")?;
                    let count = r.u32()?;
                    let elapsed = r.u32()?;
                    let limits = TierRules.item_segment(
                        Material {
                            class: Class::Metal,
                            tier: (tier & !WIDE_BIT).into(),
                        },
                        if tier & WIDE_BIT != 0 {
                            Size::Wide
                        } else {
                            Size::Standard
                        },
                    );
                    if count == 0 || count > limits.packet || elapsed > limits.service_ms {
                        return Err("管中包裹超限".into());
                    }
                    slots.push(Some(SlotState {
                        item,
                        count,
                        elapsed,
                    }));
                }
                _ => return Err("无效的物品管槽位".into()),
            }
        }
        Ok(Self {
            slots,
            now_ms: 0,
            whitelist: Vec::new(),
        })
    }
    fn release(&self, pos: BlockPos) -> Dropped {
        Dropped {
            pos,
            items: self
                .slots
                .iter()
                .flatten()
                .map(|s| (s.item, s.count))
                .collect(),
            fluids: vec![],
        }
    }
    fn count(&self) -> u32 {
        self.slots.iter().flatten().map(|s| s.count).sum()
    }
}

impl Payload for FluidLineState {
    fn encode(&self, w: &mut Writer, name: &dyn Fn(u32) -> Option<String>) -> Result<(), String> {
        match self.fluid {
            Some(f) => w.str(&name(f).ok_or("管中流体未登记")?),
            None => w.str(""),
        };
        w.u64(self.pending_ms).u32(self.entry_budget);
        for (&vol, &credit) in self.volume.iter().zip(&self.budget) {
            w.u32(vol).u32(credit);
        }
        Ok(())
    }
    fn decode(
        r: &mut Reader<'_>,
        row: &Route,
        id: &dyn Fn(&str) -> Option<u32>,
    ) -> Result<Self, String> {
        let key = r.str()?;
        let fluid = if key.is_empty() {
            None
        } else {
            Some(id(key).ok_or("无法还原管中流体")?)
        };
        let pending_ms = r.u64()?;
        let entry_budget = r.u32()?;
        const UNIT: u32 = (1000 / TICK_MS) as u32;
        if pending_ms >= TICK_MS || entry_budget >= UNIT {
            return Err("流体管时钟或入口余量越界".into());
        }
        let (mut volume, mut budget) = (Vec::new(), Vec::new());
        for &(_, tier) in &row.pipe {
            let vol = r.u32()?;
            let credit = r.u32()?;
            if vol > FluidSegment::tier(u32::from(tier.min(7))).capacity_ml
                || credit >= UNIT
                || (vol != 0 && fluid.is_none())
            {
                return Err("管中流体超限".into());
            }
            volume.push(vol);
            budget.push(credit);
        }
        Ok(Self {
            volume,
            budget,
            entry_budget,
            fluid,
            pending_ms,
            now_ms: 0,
        })
    }
    fn release(&self, pos: BlockPos) -> Dropped {
        Dropped {
            pos,
            items: vec![],
            fluids: self.fluid.map(|f| (f, self.count())).into_iter().collect(),
        }
    }
    fn count(&self) -> u32 {
        self.volume.iter().sum()
    }
}

pub(super) fn save<S: Payload>(
    parked: &Parked<S>,
    active: impl Iterator<Item = (Route, S)>,
    name: impl Fn(u32) -> Option<String>,
) -> Result<Vec<u8>, String> {
    let mut w = Writer::new();
    let rows: BTreeMap<_, _> = active.collect();
    w.u32(1).u32((parked.len() + rows.len()) as u32);
    for (row, state) in parked.iter().chain(rows.iter()) {
        for pos in [row.src, row.dst] {
            w.i32(pos.x).i32(pos.y).i32(pos.z);
        }
        w.u32(row.pipe.len() as u32);
        for (p, t) in &row.pipe {
            w.i32(p.x).i32(p.y).i32(p.z).u8(*t);
        }
        state.encode(&mut w, &name)?;
    }
    Ok(w.finish())
}
fn read_pos(r: &mut Reader<'_>) -> Result<BlockPos, String> {
    Ok(BlockPos::new(r.i32()?, r.i32()?, r.i32()?))
}

pub(super) fn load<S: Payload>(
    bytes: &[u8],
    id: impl Fn(&str) -> Option<u32>,
) -> Result<Parked<S>, String> {
    let mut r = Reader::new(bytes);
    if r.u32()? != 1 {
        return Err("不支持的管道存档版本".into());
    }
    let mut result = Parked::new();
    let mut used = BTreeSet::new();
    for _ in 0..r.u32()? {
        let src = read_pos(&mut r)?;
        let dst = read_pos(&mut r)?;
        let mut pipe = Vec::new();
        for _ in 0..r.u32()? {
            let p = read_pos(&mut r)?;
            if !used.insert(p) {
                return Err("同一管段重复装货".into());
            }
            pipe.push((p, r.u8()?));
        }
        if src == dst || pipe.is_empty() {
            return Err("存档管路端点无效".into());
        }
        let key = Route { src, dst, pipe };
        let state = S::decode(&mut r, &key, &id)?;
        result.insert(key, state);
    }
    if !r.is_empty() {
        return Err("管路存档有多余字节".into());
    }
    Ok(result)
}

/// 等整条路径载入再判定旧管是否已失效，路径消失时只返还一次。
/// `unseen` 说某一格是不是世界里已有、方块变化还没交进来的管子：有这样的格子就再等等。
pub(super) fn release<S: Payload>(
    parked: &mut Parked<S>,
    world: &World,
    unseen: impl Fn(BlockPos) -> bool,
) -> Vec<Dropped> {
    let mut back = Vec::new();
    parked.retain(|row, state| {
        if !row.loaded(world) || row.pipe.iter().any(|(p, _)| unseen(*p)) {
            return true;
        }
        if state.count() > 0 {
            back.push(state.release(row.src));
        }
        false
    });
    back
}
