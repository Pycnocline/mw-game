//! 万台区每条完整管线的下游账目。只读诊断，不补料也不取走产物。
use super::state::RADIUS;
use mw_play::{Industry, VoxelGame};
use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::collections::BTreeMap;

struct Recipe {
    item: String,
    product: String,
    used: u32,
    produced: u32,
}

type Stations = (BlockId, BlockId);

// 与生成器同一套配方派生规则。只统计下游产物在该设备上唯一对应一条配方的管线。
fn recipes(game: &VoxelGame) -> BTreeMap<Stations, Recipe> {
    let id = |key: &str| game.registry().lookup(&format!("base:{key}"));
    mw_showcase::lines::derive(game)
        .into_iter()
        .filter_map(|line| {
            let r = game.recipes().get(&line.recipe)?;
            let variants = game
                .recipes()
                .all()
                .iter()
                .filter(|p| p.station == r.station && p.output.item == r.output.item);
            if variants.count() != 1 {
                return None;
            }
            let item = game.items().id(&line.item)?;
            let used = r.ingredients().iter().find(|s| s.item == item)?.count;
            let pair = (id(&line.from)?, id(&line.to)?);
            Some((
                pair,
                Recipe {
                    item: line.item,
                    product: line.product,
                    used,
                    produced: r.output.count,
                },
            ))
        })
        .collect()
}

pub(super) struct Lines {
    recipes: BTreeMap<Stations, Recipe>,
    ends: Vec<(BlockPos, Stations)>,
}

impl Lines {
    pub(super) fn scan(game: &VoxelGame, camera: [i32; 3]) -> Result<Self, String> {
        let recipes = recipes(game);
        let pipe = game.registry().lookup("base:pipe_t0").ok_or("缺少物品管")?;
        let [cx, y, cz] = camera;
        let mut ends = Vec::new();
        for x in cx - RADIUS..=cx + RADIUS - 3 {
            for z in cz - RADIUS..=cz + RADIUS {
                let p = |d| BlockPos::new(x + d, y, z);
                if game.block(p(1)) != Some(pipe) || game.block(p(2)) != Some(pipe) {
                    continue;
                }
                if let (Some(from), Some(to)) = (game.block(p(0)), game.block(p(3))) {
                    if recipes.contains_key(&(from, to)) {
                        ends.push((p(3), (from, to)));
                    }
                }
            }
        }
        Ok(Self { recipes, ends })
    }

    // 期间无玩家操作，末端不接输出管。管送配料的累计到货量等于
    // 下游输入库存 + 在制占用 + 末端成品折算的耗料。两次读数相减消掉存档初值。
    pub(super) fn balance(&self, ind: &Industry) -> Result<Balance, String> {
        let mut entries = BTreeMap::new();
        for &(pos, pair) in &self.ends {
            let r = &self.recipes[&pair];
            let item = ind.items().id(&r.item).ok_or("缺少管送配料")?.0;
            let product = ind.items().id(&r.product).ok_or("缺少下游成品")?.0;
            let end = ind
                .read_machine(pos, |machine| {
                    let s = machine.capture();
                    let active = s
                        .batches
                        .iter()
                        .flat_map(|b| &b.inputs)
                        .filter(|(i, _)| *i == item)
                        .map(|(_, n)| u64::from(*n))
                        .sum::<u64>();
                    let output = machine.output.count(product);
                    let ingredients = u64::from(machine.input.count(item))
                        + active
                        + u64::from(output / r.produced) * u64::from(r.used);
                    (ingredients, u64::from(output), s.energy_used)
                })
                .ok_or_else(|| format!("下游设备未注册 {pos:?}"))?;
            entries.insert((pos.x, pos.z), end);
        }
        Ok(Balance(entries))
    }
}

type Totals = (u64, u64, u64);

pub(super) struct Balance(BTreeMap<(i32, i32), Totals>);

impl Balance {
    pub(super) fn report(&self, after: &Self) -> Result<(), String> {
        if !self.0.keys().eq(after.0.keys()) {
            return Err("计时期间管线样本改变".into());
        }
        let (mut moved, mut received, mut products, mut energy) = (0, 0u64, 0u64, 0u64);
        for (key, &(old, output, spent)) in &self.0 {
            let (new, now, used) = after.0[key];
            if new < old || now < output || used < spent {
                return Err(format!("下游累计量倒退 {key:?}"));
            }
            moved += usize::from(new > old);
            received += new - old;
            products += now - output;
            energy += used - spent;
        }
        println!("local_pipe_samples={} delivering={moved} received_items={received} produced_items={products} downstream_energy={energy}",self.0.len());
        Ok(())
    }
}
