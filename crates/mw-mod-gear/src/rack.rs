//! 配套装备架。熔料、工具和探险包仅属于该位置，在架工具独立于随身工具。
//! 通过 unequip 取下在架工具时返回工具字节，宿主负责交到玩家手上。
use crate::forge::Forge;
use mw_gear::{Stats, ToolState};
use mw_runtime::sites::{parse, Site, SiteViews};
use mw_wear::{Expedition, Liquid};
use std::{collections::BTreeMap, num::NonZeroU64};
/// 世界中装备架的独立命令与存档域。操作名后紧跟方块坐标。
pub const RACK_ID: &str = "base:gear_rack";
/// 装备架按位置提供的只读视图。
pub type RackSnapshot = SiteViews<GearView>;
/// 装备架的熔池、工具和探险包。只有计时结束才扣工具耐久。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GearView {
    /// 按材料标识排列的熔池余量，单位为微份。
    pub molten: BTreeMap<String, u32>,
    /// 在手工具。
    pub tool: Option<ToolState>,
    /// 在手工具性能。
    pub stats: Option<Stats>,
    /// 是否正在挖掘。
    pub mining: bool,
    /// 已经完成的挖掘次数。
    pub mined: u64,
    /// 探险包与双储罐。
    pub expedition: Expedition,
}
#[derive(Clone)]
pub(crate) struct Rack {
    pub(crate) forge: Forge,
    pub(crate) expedition: Expedition,
}
impl Site for Rack {
    const ID: &'static str = RACK_ID;
    type View = GearView;
    fn place(args: &[&str]) -> Result<Self, String> {
        if !args.is_empty() {
            return Err("安装装备架无需参数".into());
        }
        Ok(Self {
            forge: Forge::new()?,
            expedition: Expedition::new(0),
        })
    }
    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        let err = |e: mw_wear::WearError| e.to_string();
        let receipt = match (op, args) {
            ("fill", [slot, kind, ml]) => {
                let liquid = match *kind {
                    "fuel" => Liquid::Fuel,
                    "coolant" => Liquid::Coolant,
                    "water" => Liquid::Water,
                    _ => return Err("液体无效".into()),
                };
                let added = self
                    .expedition
                    .fill(parse(slot)?, liquid, parse(ml)?)
                    .map_err(err)?;
                if added == 0 {
                    return Err("储罐未接收液体".into());
                }
                added.to_le_bytes().to_vec()
            }
            ("refuel", [slot]) => self
                .expedition
                .refuel(parse(slot)?)
                .map_err(err)?
                .to_le_bytes()
                .to_vec(),
            _ => return self.forge.command(op, args),
        };
        Ok(receipt)
    }
    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        self.forge.remaining.and_then(NonZeroU64::new)
    }
    fn advance(&mut self, from: u64, to: u64, _: u64) -> bool {
        self.forge.advance(to - from);
        true
    }
    fn view(&self) -> GearView {
        GearView {
            molten: self.forge.molten(),
            tool: self.forge.tool.clone(),
            stats: self.forge.stats(),
            mining: self.forge.remaining.is_some(),
            mined: self.forge.mined,
            expedition: self.expedition.clone(),
        }
    }
    fn encode(&self) -> Vec<u8> {
        self.save()
    }
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        Self::load(bytes)
    }
}
