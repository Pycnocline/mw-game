//! 熬釜站点：一锅一个基料加至多 6 点修饰，出药没有失败，随方块独立存档。
//!
//! 规则取自 `mw-rites::magic_ritual_circles_1` 的 `Brew`（基料占 2 点，延时 1 点，增强与扩散各 2 点，
//! 容量 6 点）。规则对象没有只读访问器，站点自己记“基料加修饰清单”，读档时重放，不改规则库。
//! 站点命令（宿主发 `<操作> x y z <参数>`）：
//! - `base swift|light|hardy|keen|deft`：放入基料，一锅一个；
//! - `add delay|boost|spread`：加修饰，超容量拒绝且不改釜内状态；
//! - `finish`：出药并清釜，输出 `药剂标识 时长倍数 强度加值 范围(0/1) 瓶数`。
//!
//! 拆除回执 `items:物品标识,…`：釜里已投入的基料与修饰物品，宿主据此退还。

use mw_rites::magic_ritual_circles_1::{Base, Brew};
use mw_rites::Mod;
use mw_runtime::sites::Site;
use std::num::NonZeroU64;

/// 站点系统与存档域标识。
pub const BREW_ID: &str = "base:brew_cauldron_site";

const BASES: [(&str, Base); 5] = [
    ("swift", Base::Swift),
    ("light", Base::Light),
    ("hardy", Base::Hardy),
    ("keen", Base::Keen),
    ("deft", Base::Deft),
];
const MODS: [(&str, Mod, &str); 3] = [
    ("delay", Mod::Delay, "base:brew_mod_extend"),
    ("boost", Mod::Boost, "base:brew_mod_amplify"),
    ("spread", Mod::Spread, "base:brew_mod_spread"),
];

/// 熬釜的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrewView {
    /// 已放入的基料物品标识。
    pub base: Option<&'static str>,
    /// 已占用点数，满 6。
    pub used: u32,
    /// 已加的修饰个数。
    pub mods: usize,
}

/// 一口熬釜。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrewCauldron {
    base: Option<usize>,
    mods: Vec<usize>,
    brew: Brew,
}

impl BrewCauldron {
    fn rebuild(base: Option<usize>, mods: &[usize]) -> Result<Self, String> {
        let mut brew = Brew::new();
        if let Some(b) = base {
            brew.set_base(BASES.get(b).ok_or("基料编号无效")?.1)
                .map_err(|e| e.to_string())?;
        }
        for &m in mods {
            brew.add(MODS.get(m).ok_or("修饰编号无效")?.1)
                .map_err(|e| e.to_string())?;
        }
        Ok(Self {
            base,
            mods: mods.to_vec(),
            brew,
        })
    }
}

impl Site for BrewCauldron {
    const ID: &'static str = BREW_ID;
    type View = BrewView;

    fn place(args: &[&str]) -> Result<Self, String> {
        if !args.is_empty() {
            return Err("放置不带参数".into());
        }
        Self::rebuild(None, &[])
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("base", [name]) => {
                let i = BASES
                    .iter()
                    .position(|(n, _)| n == name)
                    .ok_or("未知基料")?;
                self.brew.set_base(BASES[i].1).map_err(|e| e.to_string())?;
                self.base = Some(i);
                Ok(Vec::new())
            }
            ("add", [name]) => {
                let i = MODS
                    .iter()
                    .position(|(n, _, _)| n == name)
                    .ok_or("未知修饰")?;
                self.brew.add(MODS[i].1).map_err(|e| e.to_string())?;
                self.mods.push(i);
                Ok(Vec::new())
            }
            ("finish", []) => {
                let p = self.brew.finish().map_err(|e| e.to_string())?;
                *self = Self::rebuild(None, &[])?;
                Ok(format!(
                    "{} {} {} {} {}",
                    p.base.potion_id(),
                    p.duration_mult,
                    p.strength_bonus,
                    u8::from(p.area),
                    p.bottles
                )
                .into_bytes())
            }
            _ => Err("不认识的操作或参数".into()),
        }
    }

    fn dismantle(&mut self, _: Option<u64>) -> Result<Vec<u8>, String> {
        let items: Vec<&str> = self
            .base
            .map(|b| BASES[b].1.id())
            .into_iter()
            .chain(self.mods.iter().map(|&m| MODS[m].2))
            .collect();
        Ok(format!("items:{}", items.join(",")).into_bytes())
    }

    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        None
    }

    fn advance(&mut self, _: u64, _: u64, _: u64) -> bool {
        false
    }

    fn view(&self) -> BrewView {
        BrewView {
            base: self.base.map(|b| BASES[b].1.id()),
            used: self.brew.used(),
            mods: self.mods.len(),
        }
    }

    fn encode(&self) -> Vec<u8> {
        let mut out = vec![1, self.base.map_or(255, |b| b as u8), self.mods.len() as u8];
        out.extend(self.mods.iter().map(|&m| m as u8));
        out
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let [1, base, n, rest @ ..] = bytes else {
            return Err("存档版本不符或过短".into());
        };
        if rest.len() != usize::from(*n) {
            return Err("修饰个数与长度不符".into());
        }
        let mods: Vec<usize> = rest.iter().map(|&m| usize::from(m)).collect();
        Self::rebuild((*base != 255).then_some(usize::from(*base)), &mods)
    }
}
