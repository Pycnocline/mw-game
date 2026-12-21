//! 谐质装备宿主：护符（谐盾、滋养、远伸）、水行刻印、随身收纳袋与单品囊，按玩家分账。
//!
//! 规则全在 `mw-magic::magic_misc_later`，这里只做宿主：命令、按游戏时间补算与存档。
//! 命令必须带宿主认证的玩家（`command_as`），文本格式如下，括号为输出（均小端）：
//! - `equip shield|nourish|reach|swim|pouch|bag` 与 `unequip …`：穿戴与卸下，收纳袋、囊非空时不能卸；
//! - `hit 伤害`（4 字节穿过护盾的伤害）：先按距上次受击的时间补算脱战回复，再吸收；
//! - `eat 饥饿值 上限 有食物0|1`（1 字节，1 表示该吃）；
//! - `reach 基础距离`（4 字节，已含远伸加成）；
//! - `swim 在水里0|1 余额毫升`（8 字节：速度千分比、扣费后余额），按距上次调用的时间扣费；
//! - `pouch_put 物品 数量 堆叠上限`（4 字节放不下的件数）、`pouch_take 物品 数量`（4 字节实取）；
//! - `bag_put 方块 数量`（4 字节放不下的件数）、`bag_place`（方块标识的 UTF-8）。
//!
//! 时间补算按调用间隔整段计，宿主应在受击、进食判定与每秒的水中检查时调用。

use crate::gear_codec::{decode_gear, encode_gear};
use mw_magic::magic_misc_later::{reach, Nourish, Pouch, Shield, SingleBag, Swim};
use mw_runtime::{BuildError, Builder, Module, System, Wake};
use std::collections::BTreeMap;

/// 装备系统与存档域标识。
pub const GEAR_ID: &str = "base:magic_gear";

/// 一名玩家穿戴的谐质装备及其状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlayerGear {
    /// 谐盾护符与上次结算时刻。
    pub shield: Option<(Shield, u64)>,
    /// 滋养护符与上次结算时刻。
    pub nourish: Option<(Nourish, u64)>,
    /// 远伸护符是否启用。
    pub reach: bool,
    /// 水行刻印与上次结算时刻。
    pub swim: Option<(Swim, u64)>,
    /// 随身收纳袋。
    pub pouch: Option<Pouch>,
    /// 单品囊。
    pub bag: Option<SingleBag>,
}

/// 全部玩家的装备，同时是对宿主开放的只读快照。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MagicGear {
    /// 玩家编号到装备。
    pub players: BTreeMap<u64, PlayerGear>,
}

fn num<T: std::str::FromStr>(s: &str) -> Result<T, String> {
    s.parse().map_err(|_| "数字无效".into())
}

impl MagicGear {
    fn apply(&mut self, player: u64, now: u64, text: &str) -> Result<Vec<u8>, String> {
        let words: Vec<_> = text.split_ascii_whitespace().collect();
        let mut g = self.players.get(&player).cloned().unwrap_or_default();
        let out = Self::run(&mut g, now, &words)?;
        self.players.insert(player, g);
        Ok(out)
    }

    fn run(g: &mut PlayerGear, now: u64, words: &[&str]) -> Result<Vec<u8>, String> {
        let dt = |last: u64| now.saturating_sub(last);
        match words {
            ["equip", what] | ["unequip", what] => {
                let on = words[0] == "equip";
                match *what {
                    "shield" => toggle(&mut g.shield, on, (Shield::new(), now))?,
                    "nourish" => toggle(&mut g.nourish, on, (Nourish::default(), now))?,
                    "swim" => {
                        let mut swim = Swim::default();
                        swim.enable();
                        toggle(&mut g.swim, on, (swim, now))?;
                    }
                    "reach" => {
                        if g.reach == on {
                            return Err("状态没有变化".into());
                        }
                        g.reach = on;
                    }
                    "pouch" => {
                        if !on && g.pouch.as_ref().is_some_and(|p| p.used() > 0) {
                            return Err("收纳袋里还有东西".into());
                        }
                        toggle(&mut g.pouch, on, Pouch::default())?;
                    }
                    "bag" => {
                        if !on && g.bag.as_ref().is_some_and(|b| b.count() > 0) {
                            return Err("单品囊里还有东西".into());
                        }
                        toggle(&mut g.bag, on, SingleBag::default())?;
                    }
                    _ => return Err("未知装备".into()),
                }
                Ok(Vec::new())
            }
            ["hit", dmg] => {
                let (s, last) = g.shield.as_mut().ok_or("没有穿谐盾护符")?;
                s.step(dt(*last), false);
                *last = now;
                Ok(s.hit(num(dmg)?).to_le_bytes().to_vec())
            }
            ["eat", hunger, max, food] => {
                let (n, last) = g.nourish.as_mut().ok_or("没有穿滋养护符")?;
                let eat = n.step(dt(*last), num(hunger)?, num(max)?, num::<u8>(food)? != 0);
                *last = now;
                Ok(vec![u8::from(eat)])
            }
            ["reach", base] => Ok(reach(num(base)?, g.reach).to_le_bytes().to_vec()),
            ["swim", water, balance] => {
                let (s, last) = g.swim.as_mut().ok_or("没有刻水行刻印")?;
                let mut bal: u32 = num(balance)?;
                let speed = s.step(dt(*last), num::<u8>(water)? != 0, &mut bal);
                *last = now;
                Ok([speed.to_le_bytes(), bal.to_le_bytes()].concat())
            }
            ["pouch_put", id, n, max] => {
                let p = g.pouch.as_mut().ok_or("没有收纳袋")?;
                let max: u32 = num(max)?;
                if !mw_runtime::valid_id(id) || max == 0 {
                    return Err("物品标识或堆叠上限无效".into());
                }
                Ok(p.insert(id, num(n)?, max).to_le_bytes().to_vec())
            }
            ["pouch_take", id, n] => {
                let p = g.pouch.as_mut().ok_or("没有收纳袋")?;
                Ok(p.take(id, num(n)?).to_le_bytes().to_vec())
            }
            ["bag_put", id, n] => {
                let b = g.bag.as_mut().ok_or("没有单品囊")?;
                if !mw_runtime::valid_id(id) {
                    return Err("方块标识无效".into());
                }
                Ok(b.put(id, num(n)?).to_le_bytes().to_vec())
            }
            ["bag_place"] => {
                let b = g.bag.as_mut().ok_or("没有单品囊")?;
                Ok(b.place_one().ok_or("囊是空的")?.into_bytes())
            }
            _ => Err("未知装备命令".into()),
        }
    }
}

fn toggle<T>(slot: &mut Option<T>, on: bool, fresh: T) -> Result<(), String> {
    if slot.is_some() == on {
        return Err("状态没有变化".into());
    }
    *slot = on.then_some(fresh);
    Ok(())
}

impl System for MagicGear {
    type Snapshot = Self;
    fn name(&self) -> &'static str {
        GEAR_ID
    }
    fn first_wake(&self) -> Wake {
        Wake::Idle
    }
    fn command(&mut self, _: u64, _: &[u8]) -> Result<Vec<u8>, String> {
        Err("装备命令需要玩家身份".into())
    }
    fn command_as(&mut self, player: u64, now: u64, bytes: &[u8]) -> Result<Vec<u8>, String> {
        let text = std::str::from_utf8(bytes).map_err(|_| "装备命令须为 UTF-8")?;
        self.apply(player, now, text)
    }
    fn tick(&mut self, _: &mut mw_runtime::Context<'_>) -> Wake {
        Wake::Idle
    }
    fn snapshot(&self) -> Self {
        self.clone()
    }
    fn save(&self) -> Vec<u8> {
        encode_gear(self)
    }
    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != self.version() {
            return Err("未知装备版本".into());
        }
        decode_gear(bytes)
    }
}

/// 谐质装备模块，供宿主装入。
pub struct MagicGearModule;
impl Module for MagicGearModule {
    fn id(&self) -> &'static str {
        GEAR_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(MagicGear::default())
    }
}
