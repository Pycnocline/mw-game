//! 对一次扫描取样。查询不把区块挂入活动世界，不运行抽取设备，也不保存第二份田账本。
use super::Source;
use mw_fluidfield::FieldMap;
use mw_mod_fluidfield::FluidFieldSnapshot;
use mw_mod_survey::SURVEY_ID;
use mw_runtime::{RawCmd, World};
use mw_survey::{DepositInfo, FieldInfo, SiteKey, SiteKind, SurveyWorld, DETECTOR_RANGE};
use mw_world::{BlockPos, BlockRegistry};
use mw_worldgen::{fluids::CELL, ores::Deposit, LatticeFields, WorldGen};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

#[derive(Default)]
struct Sample {
    deposits: Vec<DepositInfo>,
    fields: Vec<FieldInfo>,
}

#[derive(Clone, Default)]
pub(super) struct Query(Arc<RwLock<Sample>>);

impl Query {
    pub(super) fn prepare(
        &self,
        source: &Source,
        version: u32,
        world: &World,
        cmd: &RawCmd,
    ) -> Result<(), String> {
        if cmd.target != SURVEY_ID || world.revision(SURVEY_ID).is_none() {
            return Ok(());
        }
        let text = std::str::from_utf8(&cmd.payload).map_err(|_| "勘探命令编码无效")?;
        let args = text.split_ascii_whitespace().collect::<Vec<_>>();
        let ["scan", tier, x, _, z] = args.as_slice() else {
            return Ok(());
        };
        let tier: usize = tier
            .parse()
            .ok()
            .filter(|t| (1..=3).contains(t))
            .ok_or("探测器等级无效")?;
        let r = DETECTOR_RANGE[tier - 1];
        let coord = |x: &str| x.parse::<i32>().map(i64::from).map_err(|_| "勘探坐标越界");
        let (x, z) = (coord(x)?, coord(z)?);
        let mut sample = Sample::default();
        let gen = source.gen.region(version, "home").ok_or("缺少本土生成器")?;
        let kinds = gen.deposits.kinds();
        let name = |id| {
            source
                .gen
                .blocks()
                .def(id)
                .expect("生成器使用已登记方块")
                .name
                .clone()
        };
        let anchors =
            gen.deposits
                .anchors_in(gen.seed, gen.height.as_ref(), x - r, z - r, x + r, z + r);
        for d in anchors {
            if (d.x - x).pow(2) + (d.z - z).pow(2) > r * r {
                continue;
            }
            let k = &kinds[d.kind];
            let pos = [d.x, d.y, d.z];
            sample.deposits.push(DepositInfo {
                key: SiteKey {
                    kind: SiteKind::Deposit,
                    pos,
                },
                main: name(k.main.0),
                comps: k
                    .companions
                    .iter()
                    .copied()
                    .chain(k.trace)
                    .map(|(id, weight)| (name(id), weight))
                    .collect(),
                band: d.kind as u8,
                remaining: if tier == 3 {
                    remaining(source, gen, d)?
                } else {
                    0
                },
                root: pos,
            });
        }
        let mut fields = BTreeMap::new();
        for f in LatticeFields::new(gen.seed).fields_in(x - r, z - r, x + r, z + r) {
            fields.insert(f.id, (f.fluid, 1000));
        }
        if let Some((_, live)) = world.snapshot::<FluidFieldSnapshot>() {
            for f in &live.fields {
                let cx = f.id.x.saturating_mul(CELL).saturating_add(CELL / 2);
                let cz = f.id.z.saturating_mul(CELL).saturating_add(CELL / 2);
                if cx.abs_diff(x) <= r as u64 && cz.abs_diff(z) <= r as u64 {
                    let amount = u64::from(f.reserve) * 1000 / u64::from(f.initial_reserve.max(1));
                    fields.insert(f.id, (f.fluid.clone(), amount.min(1000) as u32));
                }
            }
        }
        for (id, (fluid, reserve_permille)) in fields {
            sample.fields.push(FieldInfo {
                key: SiteKey {
                    kind: SiteKind::FluidField,
                    pos: [id.x, 0, id.z],
                },
                fluid,
                reserve_permille,
            });
        }
        *self.0.write().map_err(|_| "勘探查询锁损坏")? = sample;
        Ok(())
    }
}

// 仅最高等级需要精确剩余量。矿根不可采，洞穴空格和已被玩家挖去的矿石均不计入。
fn remaining(source: &Source, gen: &WorldGen, d: Deposit) -> Result<u32, String> {
    let kinds = gen.deposits.kinds();
    let kind = &kinds[d.kind];
    let r = kind.radius;
    let mut count = 0;
    let mut chunks = BTreeMap::new();
    for x in d.x - r..=d.x + r {
        for z in d.z - r..=d.z + r {
            for y in d.y - r..=d.y + r {
                let Some(id) = d.block_at(gen.seed, kinds, x, y, z) else {
                    continue;
                };
                if id == kind.root {
                    continue;
                }
                let (Ok(x), Ok(y), Ok(z)) = (i32::try_from(x), i32::try_from(y), i32::try_from(z))
                else {
                    continue;
                };
                let p = BlockPos::new(x, y, z);
                let chunk = match chunks.entry(p.chunk()) {
                    std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
                    std::collections::btree_map::Entry::Vacant(e) => e.insert(
                        source
                            .saved("home", p.chunk())?
                            .unwrap_or_else(|| gen.chunk(p.chunk())),
                    ),
                };
                count += u32::from(chunk.get(p.local()) == id);
            }
        }
    }
    Ok(count)
}

impl SurveyWorld for Query {
    fn deposits_in(&self, x0: i64, z0: i64, x1: i64, z1: i64) -> Vec<DepositInfo> {
        self.0
            .read()
            .expect("勘探取样已完成")
            .deposits
            .iter()
            .filter(|d| {
                let [x, _, z] = d.key.pos;
                (x0..=x1).contains(&x) && (z0..=z1).contains(&z)
            })
            .cloned()
            .collect()
    }
    fn fields_in(&self, x0: i64, z0: i64, x1: i64, z1: i64) -> Vec<FieldInfo> {
        self.0
            .read()
            .expect("勘探取样已完成")
            .fields
            .iter()
            .filter(|f| {
                let [x, _, z] = self.field_position(f);
                (x0..=x1).contains(&x) && (z0..=z1).contains(&z)
            })
            .cloned()
            .collect()
    }
    fn field_position(&self, field: &FieldInfo) -> [i64; 3] {
        let [x, _, z] = field.key.pos;
        [x * CELL + CELL / 2, 0, z * CELL + CELL / 2]
    }
}
