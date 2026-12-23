//! 谐质富集台站点：放进矿石，从贴着的设备取刚（谐），配齐一份出一簇矿晶。
//!
//! 用料取自 `mw-gear::magic_fiber_weaving_equipment`（1 矿石加 4 刚）。设计没给耗时，
//! 配齐即出。一次只排一种矿石。站点命令：
//! - `store 矿石物品 数量`：收矿石；
//! - `fill rigid 数量`：宿主供料，输出实际收下的量（4 字节小端）；
//! - `unload 物品 件数`：宿主把东西搬进出货盘；
//! - `withdraw`：还没富集的矿石退回出货盘。

use crate::out_tray::OutTray;
use crate::tuning::ENRICH_CAP;
use mw_gear::magic_fiber_weaving_equipment::{enrich, RIGID_PER_CLUSTER};
use mw_gear::magic_wand_industrial_assembly::BASES;
use mw_runtime::sites::supply_link::Needs;
use mw_runtime::sites::world_link::Stocked;
use mw_runtime::sites::{parse, Site};
use std::num::NonZeroU64;

/// 站点系统与存档域标识。
pub const ENRICH_ID: &str = "base:enrich_site";

/// 富集台收的矿石：矿石物品名与它出的矿晶。
pub const ENRICH_ORES: [(&str, &str); 8] = [
    ("iron_ore", "ore_cluster_iron"),
    ("copper_ore", "ore_cluster_copper"),
    ("tin_ore", "ore_cluster_tin"),
    ("zinc_ore", "ore_cluster_zinc"),
    ("nickel_ore", "ore_cluster_nickel"),
    ("ore_chunk_gold", "ore_cluster_gold"),
    ("ore_chunk_lead", "ore_cluster_lead"),
    ("ore_chunk_silver", "ore_cluster_silver"),
];

/// 富集台的视图，也是站点状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EnrichView {
    /// 排着的矿石：[`ENRICH_ORES`] 的下标与件数。
    pub queue: Option<(u8, u32)>,
    /// 台上已有的刚。
    pub rigid: u32,
    /// 做好或退回、等宿主搬进出货盘的东西。
    pub out: OutTray,
}

fn ore_index(item: &str) -> Option<u8> {
    ENRICH_ORES
        .iter()
        .position(|(ore, _)| *ore == item)
        .and_then(|i| u8::try_from(i).ok())
}

impl EnrichView {
    /// 刚够几簇做几簇。
    fn run(&mut self) {
        let Some((kind, mut ore)) = self.queue else {
            return;
        };
        let n = ore.min(self.rigid / RIGID_PER_CLUSTER);
        if let Ok(made) = enrich(&mut ore, &mut self.rigid, n) {
            self.out.add(ENRICH_ORES[usize::from(kind)].1, made);
        }
        self.queue = (ore > 0).then_some((kind, ore));
    }
}

impl Needs for EnrichView {
    fn need(&self) -> Option<(String, u32)> {
        let (_, ore) = self.queue?;
        let want = (ore * RIGID_PER_CLUSTER).saturating_sub(self.rigid);
        (want > 0).then(|| (BASES[0].to_owned(), want))
    }
}

impl Stocked for EnrichView {
    fn stock(&self) -> Vec<(String, u64)> {
        self.out.stock()
    }

    fn held(&self) -> Vec<(String, u64)> {
        let mut held = self.out.stock();
        if let Some((kind, n)) = self.queue {
            held.push((ENRICH_ORES[usize::from(kind)].0.into(), u64::from(n)));
        }
        held
    }

    fn accepts(&self, item: &str) -> u64 {
        let Some(i) = ore_index(item) else {
            return 0;
        };
        match self.queue {
            Some((kind, _)) if kind != i => 0,
            queued => u64::from(ENRICH_CAP.saturating_sub(queued.map_or(0, |q| q.1))),
        }
    }
}

impl Site for EnrichView {
    const ID: &'static str = ENRICH_ID;
    type View = EnrichView;

    fn place(_: &[&str]) -> Result<Self, String> {
        Ok(Self::default())
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("store", [item, n]) => {
                let n: u32 = parse(n)?;
                if u64::from(n) > self.accepts(item) {
                    return Err("富集台放不下".into());
                }
                let kind = ore_index(item).ok_or("富集台不收这个")?;
                let have = self.queue.map_or(0, |q| q.1);
                self.queue = (have + n > 0).then_some((kind, have + n));
                self.run();
            }
            ("fill", [e, n]) => {
                if *e != BASES[0] {
                    return Err("只收刚".into());
                }
                let want = self.need().map_or(0, |(_, n)| n);
                let got = parse::<u32>(n)?.min(want);
                self.rigid += got;
                self.run();
                return Ok(got.to_le_bytes().to_vec());
            }
            ("unload", [item, n]) => self.out.unload(item, parse(n)?)?,
            ("withdraw", []) => {
                if let Some((kind, ore)) = self.queue.take() {
                    self.out.add(ENRICH_ORES[usize::from(kind)].0, ore);
                }
            }
            _ => return Err("不认识的操作或参数".into()),
        }
        Ok(Vec::new())
    }

    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        None
    }

    fn advance(&mut self, _: u64, _: u64, _: u64) -> bool {
        false
    }

    fn view(&self) -> Self {
        self.clone()
    }

    fn encode(&self) -> Vec<u8> {
        let (kind, ore) = self.queue.unwrap_or((0, 0));
        format!("{kind};{ore};{};{}", self.rigid, self.out.encode()).into_bytes()
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        const BAD: &str = "富集台存档无效";
        let text = std::str::from_utf8(bytes).map_err(|_| BAD)?;
        let parts: Vec<&str> = text.split(';').collect();
        let [kind, ore, rigid, out] = parts[..] else {
            return Err(BAD.into());
        };
        let num = |s: &str| s.parse::<u32>().map_err(|_| BAD.to_owned());
        let (kind, ore) = (num(kind)?, num(ore)?);
        if kind as usize >= ENRICH_ORES.len() || ore > ENRICH_CAP {
            return Err(BAD.into());
        }
        Ok(Self {
            queue: (ore > 0).then_some((kind as u8, ore)),
            rigid: num(rigid)?,
            out: OutTray::decode(out).ok_or(BAD)?,
        })
    }
}
