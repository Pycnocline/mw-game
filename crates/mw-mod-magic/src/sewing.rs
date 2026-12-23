//! 缝纫台站点：台上存布，按页面按钮缝成一级工装外套或工装帽。
//!
//! 用料与做法取自 `mw-gear::magic_fiber_weaving_equipment`。二、三级与一级用料相同、
//! 数值未分，手套没有可穿的部位，这几样暂不在台上做。站点命令：
//! - `store cloth 数量`：收布；
//! - `unload 物品 件数`：宿主把做好的东西搬进出货盘；
//! - `sew jacket|hood`：缝一件，布不够整条拒绝；
//! - `withdraw`：台上的布退回出货盘。

use crate::out_tray::OutTray;
use crate::tuning::SEWING_CAP;
use mw_gear::magic_fiber_weaving_equipment::{sew, Garment, SewError};
use mw_runtime::sites::world_link::Stocked;
use mw_runtime::sites::{parse, Site};
use std::num::NonZeroU64;

/// 站点系统与存档域标识。
pub const SEWING_ID: &str = "base:sewing_site";

/// 缝纫台的视图，也是站点状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SewingView {
    /// 台上的布。
    pub cloth: u32,
    /// 做好或退回、等宿主搬进出货盘的东西。
    pub out: OutTray,
}

impl Stocked for SewingView {
    fn stock(&self) -> Vec<(String, u64)> {
        self.out.stock()
    }

    fn held(&self) -> Vec<(String, u64)> {
        let mut held = self.out.stock();
        if self.cloth > 0 {
            held.push(("cloth".into(), u64::from(self.cloth)));
        }
        held
    }

    fn accepts(&self, item: &str) -> u64 {
        if item == "cloth" {
            u64::from(SEWING_CAP.saturating_sub(self.cloth))
        } else {
            0
        }
    }
}

impl Site for SewingView {
    const ID: &'static str = SEWING_ID;
    type View = SewingView;

    fn place(_: &[&str]) -> Result<Self, String> {
        Ok(Self::default())
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("store", ["cloth", n]) => {
                let n: u32 = parse(n)?;
                if u64::from(n) > self.accepts("cloth") {
                    return Err("缝纫台放不下".into());
                }
                self.cloth += n;
            }
            ("unload", [item, n]) => self.out.unload(item, parse(n)?)?,
            ("sew", [what]) => {
                let garment = match *what {
                    "jacket" => Garment::Jacket,
                    "hood" => Garment::Hood,
                    _ => return Err("这张台做不了这个".into()),
                };
                let made = sew(garment, 1, &mut self.cloth).map_err(|e| match e {
                    SewError::NoRecipe => "没有这个配方".to_owned(),
                    SewError::ShortCloth { need, have } => format!("布不够：{have}/{need}"),
                })?;
                self.out
                    .add(&format!("{}_t{}", made.garment.key(), made.tier), 1);
            }
            ("withdraw", []) => {
                self.out.add("cloth", self.cloth);
                self.cloth = 0;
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
        format!("{};{}", self.cloth, self.out.encode()).into_bytes()
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        const BAD: &str = "缝纫台存档无效";
        let text = std::str::from_utf8(bytes).map_err(|_| BAD)?;
        let (cloth, out) = text.split_once(';').ok_or(BAD)?;
        let cloth: u32 = cloth.parse().map_err(|_| BAD)?;
        if cloth > SEWING_CAP {
            return Err(BAD.into());
        }
        Ok(Self {
            cloth,
            out: OutTray::decode(out).ok_or(BAD)?,
        })
    }
}
