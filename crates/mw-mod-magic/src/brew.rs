//! 熬釜站点：一锅一个基料加至多 6 点修饰，出药没有失败，随方块独立存档。
//!
//! 规则取自 `mw-rites::magic_ritual_circles_1` 的 `Brew`（基料占 2 点，延时 1 点，增强与扩散各 2 点，
//! 容量 6 点）。规则对象没有只读访问器，站点自己记“基料加修饰清单”，读档时重放，不改规则库。
//! 站点命令（宿主发 `<操作> x y z <参数>`）：
//! - `base swift|light|hardy|keen|deft`：放入基料，一锅一个；
//! - `add delay|boost|spread`：加修饰，超容量拒绝且不改釜内状态；
//! - `finish`：出药并清釜，输出 `药剂标识 时长倍数 强度加值 范围(0/1) 瓶数`；药瓶随后进出货盘
//!   （时长、强度与范围暂不随物品保存）。上一锅的药没出完且基料不同时拒绝；
//! - `store 物品 件数`：玩家交来基料或修饰物品，等同于 `base`、`add`（件数全部放得下才收）；
//! - `unload 药剂 件数`：宿主把药瓶搬进出货盘。
//!
//! 拆除回执 `items:物品标识,…`：釜里已投入的基料与修饰物品，宿主据此退还。

use mw_rites::magic_ritual_circles_1::{Base, Brew};
use mw_rites::Mod;
use mw_runtime::sites::world_link::Stocked;
use mw_runtime::sites::{parse, Site};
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
    /// 还能收几件延时、增强、扩散修饰。
    pub fits: [u32; 3],
    /// 出了药还没搬走的药剂标识与瓶数。
    pub ready: Option<(&'static str, u32)>,
}

fn bare(id: &str) -> &str {
    id.strip_prefix("base:").unwrap_or(id)
}

impl Stocked for BrewView {
    fn stock(&self) -> Vec<(String, u64)> {
        self.ready
            .iter()
            .map(|&(id, n)| (bare(id).to_owned(), u64::from(n)))
            .collect()
    }

    fn accepts(&self, item: &str) -> u64 {
        if self.base.is_none() && BASES.iter().any(|b| bare(b.1.id()) == item) {
            return 1;
        }
        MODS.iter()
            .position(|m| bare(m.2) == item)
            .map_or(0, |i| u64::from(self.fits[i]))
    }
}

/// 一口熬釜。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrewCauldron {
    base: Option<usize>,
    mods: Vec<usize>,
    brew: Brew,
    /// 出了药还没搬走的（基料编号，瓶数）。
    ready: Option<(usize, u32)>,
}

impl BrewCauldron {
    fn put_base(&mut self, i: usize) -> Result<(), String> {
        self.brew.set_base(BASES[i].1).map_err(|e| e.to_string())?;
        self.base = Some(i);
        Ok(())
    }

    fn put_mod(&mut self, i: usize) -> Result<(), String> {
        self.brew.add(MODS[i].1).map_err(|e| e.to_string())?;
        self.mods.push(i);
        Ok(())
    }

    /// 还能连续加几个第 `i` 种修饰。
    fn fits(&self, i: usize) -> u32 {
        let mut trial = self.clone();
        let mut n = 0;
        while trial.put_mod(i).is_ok() {
            n += 1;
        }
        n
    }

    fn store(&mut self, item: &str, n: u32) -> Result<(), String> {
        let mut next = self.clone();
        if let Some(i) = BASES.iter().position(|b| bare(b.1.id()) == item) {
            if n != 1 || next.base.is_some() {
                return Err("一锅只放一份基料".into());
            }
            next.put_base(i)?;
        } else {
            let i = MODS
                .iter()
                .position(|m| bare(m.2) == item)
                .ok_or("熬釜不收这个")?;
            for _ in 0..n {
                next.put_mod(i)?;
            }
        }
        *self = next;
        Ok(())
    }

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
            ready: None,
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
                self.put_base(i)?;
                Ok(Vec::new())
            }
            ("add", [name]) => {
                let i = MODS
                    .iter()
                    .position(|(n, _, _)| n == name)
                    .ok_or("未知修饰")?;
                self.put_mod(i)?;
                Ok(Vec::new())
            }
            ("store", [item, n]) => {
                self.store(item, parse(n)?)?;
                Ok(Vec::new())
            }
            ("unload", [item, n]) => {
                let n: u32 = parse(n)?;
                match self.ready {
                    Some((b, have)) if bare(BASES[b].1.potion_id()) == *item && n <= have => {
                        self.ready = (have > n).then_some((b, have - n));
                        Ok(Vec::new())
                    }
                    _ => Err("没有这么多药".into()),
                }
            }
            ("finish", []) => {
                let base = self.base;
                if let (Some(b), Some((old, _))) = (base, self.ready) {
                    if b != old {
                        return Err("先取走上一锅的药".into());
                    }
                }
                let p = self.brew.finish().map_err(|e| e.to_string())?;
                let had = self.ready.map_or(0, |r| r.1);
                *self = Self::rebuild(None, &[])?;
                self.ready = base.map(|b| (b, had.saturating_add(p.bottles)));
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
            fits: [self.fits(0), self.fits(1), self.fits(2)],
            ready: self.ready.map(|(b, n)| (BASES[b].1.potion_id(), n)),
        }
    }

    fn encode(&self) -> Vec<u8> {
        let mut out = vec![2, self.base.map_or(255, |b| b as u8), self.mods.len() as u8];
        out.extend(self.mods.iter().map(|&m| m as u8));
        let (b, n) = self.ready.map_or((255, 0), |(b, n)| (b as u8, n));
        out.push(b);
        out.extend(n.to_le_bytes());
        out
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let [2, base, n, rest @ ..] = bytes else {
            return Err("存档版本不符或过短".into());
        };
        if rest.len() != usize::from(*n) + 5 {
            return Err("修饰个数与长度不符".into());
        }
        let mods: Vec<usize> = rest.iter().map(|&m| usize::from(m)).collect();
        let (mods, tail) = mods.split_at(usize::from(*n));
        let mut out = Self::rebuild((*base != 255).then_some(usize::from(*base)), mods)?;
        let count =
            u32::from_le_bytes([tail[1] as u8, tail[2] as u8, tail[3] as u8, tail[4] as u8]);
        if tail[0] != 255 {
            if tail[0] >= BASES.len() || count == 0 {
                return Err("待取药剂记录无效".into());
            }
            out.ready = Some((tail[0], count));
        }
        Ok(out)
    }
}
