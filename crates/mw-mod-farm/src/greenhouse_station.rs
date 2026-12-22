//! 温室方块：每块温室控制器一座独立站点，内部就是一套只用温室与种子库部分的 [`FarmSystem`]。
//!
//! 命令：`choose 作物`、`plant`（种进第一个空槽，种子库里有这种种子就用性状最高的一粒）、
//! 以及农田系统已有的 `supply`、`shift`、`gh_module`、`extract`、`breed`、`synth`、`take`。
//! 还有 `unbank`（把种子库里性状最低的一粒小麦种子做成物品出货）与 `store seed_wheat 件数`
//! （背包里的小麦种子入库）；露天农田只种小麦，物品不带性状。
//! 控制器档位由方块决定。每座温室的收获仓与种子库各自独立。
//! 暂定：每槽一株；杂交取点用固定种子与游戏时刻。
use crate::{FarmModule, FarmSnapshot, FarmSystem};
use mw_crops::Greenhouse;
use mw_genome::{Dec, Enc};
use mw_runtime::sites::supply_link::Piped;
use mw_runtime::sites::world_link::Stocked;
use mw_runtime::sites::{parse, Site, SiteViews, Sites};
use mw_runtime::{BuildError, Builder, Module, System, Wake};
use std::num::NonZeroU64;

/// 站点系统与存档域标识。
pub const GREENHOUSE_STATION_ID: &str = "base:greenhouses";
/// 方块与放置参数（控制器档位）。
pub const GREENHOUSE_BLOCKS: [(&str, &str); 2] =
    [("base:greenhouse_t3", "3"), ("base:greenhouse_t4", "4")];
/// 按坐标访问温室。
pub type GreenhouseSnapshot = SiteViews<GreenhouseView>;
/// 农田系统里可以直接交给温室站点的命令。
const PASS: [&str; 7] = [
    "supply",
    "shift",
    "gh_module",
    "extract",
    "breed",
    "synth",
    "take",
];

/// 一座温室的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GreenhouseView {
    /// 温室、收获仓与种子库。
    pub farm: FarmSnapshot,
    /// 下一次播种与取种用的作物名。
    pub choice: String,
}

/// 露天农田认的种子物品与对应作物。
const FIELD_SEED: &str = "seed_wheat";
const FIELD_CROP: &str = "base:crop_wheat";
/// 暂定：一次最多收这么多粒。
const SEED_ROOM: u64 = 64;

/// 暂定：每种收获物在温室里留一件供取种，多出的出货。
const KEEP: u64 = 1;

impl Stocked for GreenhouseView {
    fn stock(&self) -> Vec<(String, u64)> {
        self.farm
            .outputs
            .iter()
            .filter_map(|(k, &n)| {
                let name = k.strip_prefix("base:").unwrap_or(k);
                let keep = if name.starts_with("seed_") { 0 } else { KEEP };
                (n > keep).then(|| (name.into(), n - keep))
            })
            .collect()
    }
    fn accepts(&self, item: &str) -> u64 {
        if item == FIELD_SEED {
            SEED_ROOM
        } else {
            0
        }
    }
}

/// 暖房用的流体，从贴着温室的流体入口取。
const WARM_FLUID: &str = "warm_water";
/// 温室能存的温水（毫升），正好够 32 槽各暖一个阶段。
const WARM_TANK_ML: u32 = 32 * mw_crops::WARM_ML_PER_STAGE;

impl Piped for GreenhouseView {
    // 用掉一株的量才补，不必每次推进都搬几毫升。
    fn thirst(&self) -> Option<(&'static str, u32)> {
        let room = WARM_TANK_ML.saturating_sub(self.farm.stock.warm_ml);
        (room >= mw_crops::WARM_ML_PER_STAGE).then_some((WARM_FLUID, room))
    }
}

/// 一座温室站点。
#[derive(Clone)]
pub struct GreenhouseStation {
    farm: FarmSystem,
    choice: u16,
}

fn fresh() -> Result<FarmSystem, String> {
    FarmModule::system(0).map_err(|e| format!("{e:?}"))
}

impl GreenhouseStation {
    fn field_crop(&self) -> Result<u16, String> {
        let id = FIELD_CROP.strip_prefix("base:crop_").unwrap_or(FIELD_CROP);
        self.farm.crops.index(id).ok_or("未知作物".into())
    }
    /// 性状最低的一粒做成种子物品，好种子留在库里。
    fn unbank(&mut self) -> Result<(), String> {
        let crop = self.field_crop()?;
        let (c, growth, fruit, resist) = self
            .farm
            .seeds
            .keys()
            .filter(|k| k.0 == crop)
            .min_by_key(|k| (u32::from(k.1) + u32::from(k.2) + u32::from(k.3), **k))
            .copied()
            .ok_or("种子库没有小麦种子")?;
        let traits = mw_crops::Traits {
            growth,
            fruit,
            resist,
        };
        self.farm.take_seed((c, traits))?;
        *self
            .farm
            .outputs
            .entry(format!("base:{FIELD_SEED}"))
            .or_default() += 1;
        Ok(())
    }
    fn store(&mut self, item: &str, n: u64) -> Result<(), String> {
        if item != FIELD_SEED || n == 0 || n > SEED_ROOM {
            return Err("温室只收小麦种子".into());
        }
        let crop = self.field_crop()?;
        for _ in 0..n {
            self.farm.add_seed(mw_crops::Offspring {
                crop,
                traits: mw_crops::WILD_TRAITS,
            });
        }
        Ok(())
    }
    fn plant(&mut self) -> Result<(), String> {
        let farm = &mut self.farm;
        let slots = if farm.house.tier() == 4 { 32 } else { 8 };
        let slot = (0..slots)
            .find(|i| !farm.slots.contains_key(i))
            .ok_or("没有空槽")?;
        let crop = self.choice;
        let best = farm
            .seeds
            .keys()
            .filter(|k| k.0 == crop)
            .max_by_key(|k| (u32::from(k.1) + u32::from(k.2) + u32::from(k.3), **k))
            .copied();
        let traits = match best {
            Some((c, growth, fruit, resist)) => {
                let traits = mw_crops::Traits {
                    growth,
                    fruit,
                    resist,
                };
                farm.take_seed((c, traits))?;
                traits
            }
            None => mw_crops::WILD_TRAITS,
        };
        farm.house.set_slot(slot, crop, traits, 1, farm.now)?;
        let substrate = farm.crops.defs[usize::from(crop)].substrate.clone();
        farm.house.set_substrate(slot, substrate.as_deref())
    }
}

impl Site for GreenhouseStation {
    const ID: &'static str = GREENHOUSE_STATION_ID;
    type View = GreenhouseView;
    fn place(args: &[&str]) -> Result<Self, String> {
        let tier = match args {
            ["3"] => 3,
            ["4"] => 4,
            _ => return Err("控制器档位只有 3 与 4".into()),
        };
        let mut farm = fresh()?;
        farm.house = Greenhouse::new(tier);
        Ok(Self { farm, choice: 0 })
    }
    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        let mut draft = self.clone();
        match (op, args) {
            ("choose", [id]) => {
                draft.choice = id
                    .strip_prefix("base:crop_")
                    .and_then(|k| draft.farm.crops.index(k))
                    .ok_or("未知作物")?;
            }
            ("plant", []) => draft.plant()?,
            ("unbank", []) => draft.unbank()?,
            ("store", [item, n]) => draft.store(item, parse(n)?)?,
            ("pour", [WARM_FLUID, ml]) => {
                let tank = &mut draft.farm.stock.warm_ml;
                *tank = tank
                    .checked_add(parse(ml)?)
                    .filter(|n| *n <= WARM_TANK_ML)
                    .ok_or("温水放不下")?;
            }
            ("unload", [item, n]) => {
                let n: u64 = parse(n)?;
                draft
                    .farm
                    .apply(&["take", &format!("base:{item}"), &n.to_string()])?;
            }
            _ if PASS.contains(&op) => {
                let line: Vec<&str> = [op].into_iter().chain(args.iter().copied()).collect();
                draft.farm.apply(&line)?;
            }
            _ => return Err("温室没有这个操作".into()),
        }
        draft.farm.settle(draft.farm.now);
        *self = draft;
        Ok(Vec::new())
    }
    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        match self.farm.next() {
            Wake::At(due) => NonZeroU64::new(due.saturating_sub(self.farm.now)),
            _ => None,
        }
    }
    fn advance(&mut self, from: u64, to: u64, _: u64) -> bool {
        let target = self.farm.now + (to - from);
        let mut changed = false;
        while let Wake::At(due) = self.farm.next() {
            if due > target {
                break;
            }
            self.farm.settle(due);
            changed = true;
        }
        self.farm.settle(target);
        changed
    }
    fn view(&self) -> GreenhouseView {
        GreenhouseView {
            farm: self.farm.snapshot(),
            choice: format!(
                "base:crop_{}",
                self.farm.crops.defs[usize::from(self.choice)].id
            ),
        }
    }
    fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new();
        e.u16(self.choice).bytes(&self.farm.encode());
        e.finish()
    }
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut d = Dec::new(bytes);
        let choice = d.u16()?;
        let farm = fresh()?.restore(5, d.bytes()?)?;
        d.finish()?;
        if usize::from(choice) >= farm.crops.defs.len() {
            return Err("温室作物编号非法".into());
        }
        Ok(Self { farm, choice })
    }
}

/// 温室站点模块，供站点宿主装入。
pub struct GreenhouseStationModule;
impl Module for GreenhouseStationModule {
    fn id(&self) -> &'static str {
        GREENHOUSE_STATION_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", GREENHOUSE_BLOCKS.map(|d| d.0.to_owned()))?;
        b.system(Sites::<GreenhouseStation>::new(b.seed()))
    }
}
