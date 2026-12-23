//! 面件的设置文本与站点设置之间的换算，以及给别的系统读信号的入口。

use crate::industry::Industry;
use mw_mod_factory::{cover_item, CoverWant};
use mw_mod_logistics::site::{CoverCfg, MeterMode, SignalSource};
use mw_world::BlockPos;

impl Industry {
    /// 这一格上信号件给出的强度（0 至 15），没有信号件是 0。
    pub fn signal_at(&self, pos: BlockPos) -> u8 {
        self.covers.signal(pos)
    }

    /// 六个邻格里信号件给出的最大强度：报警器、阀门之类挨着被监视的设备放就能读到。
    pub fn signal_around(&self, pos: BlockPos) -> u8 {
        self.covers.signal_around(pos)
    }

    /// 这一格某面上当前贴着的面件物品键（不含 `base:` 前缀）。
    pub fn cover_item_at(&self, pos: BlockPos, face: u8) -> Option<String> {
        let cfg = self.covers.get(pos, face)?;
        Some(match cfg {
            CoverCfg::Push { tier, .. } => format!("cover_push_t{tier}"),
            CoverCfg::Pump { tier, .. } => format!("cover_pump_t{tier}"),
            CoverCfg::Meter { .. } => "cover_meter".to_owned(),
            CoverCfg::Signal(_) => "cover_signal".to_owned(),
            CoverCfg::Switch(_) => "cover_switch".to_owned(),
            CoverCfg::Readout => "cover_readout".to_owned(),
        })
    }

    /// 这一格机器的现量与容量，和库存信号件读的是同一个数；不是机器为 `None`。
    pub fn machine_stock(&self, pos: BlockPos) -> Option<(u32, u32)> {
        let factory = &self.shop.factory;
        let id = factory.machines.machine_at(pos)?;
        Some(factory.machine_probe(id)?.stock())
    }

    pub(crate) fn cover_cfg(&self, want: CoverWant<'_>) -> Result<CoverCfg, String> {
        Ok(match want {
            CoverWant::Push { pull, tier, keys } => CoverCfg::Push {
                tier,
                pull,
                keys: self.resolve(&keys)?,
                rule: None,
            },
            CoverWant::PushRule { pull, tier, rule } => CoverCfg::Push {
                tier,
                pull,
                keys: self.select_items(rule)?,
                rule: Some(rule.to_owned()),
            },
            CoverWant::Meter { pull, mode, n, key } => CoverCfg::Meter {
                pull,
                item: self.resolve(&[key])?[0],
                mode: match mode {
                    "topup" => MeterMode::TopUp(n),
                    "exact" => MeterMode::Exact(n),
                    "keep" => MeterMode::Keep(n),
                    other => return Err(format!("不认识的定量模式 {other}")),
                },
            },
            CoverWant::Pump { pull, tier } => CoverCfg::Pump { tier, pull },
            CoverWant::Signal(what) => CoverCfg::Signal(match what {
                "stock" => SignalSource::Stock,
                "progress" => SignalSource::Progress,
                "working" => SignalSource::Working,
                other => return Err(format!("不认识的信号来源 {other}")),
            }),
            CoverWant::Switch(need) => CoverCfg::Switch(need),
            CoverWant::Readout => CoverCfg::Readout,
        })
    }

    /// 读档后按当前物品表重新判定推送件的规则。读不懂的那个件取下，免得变成不限物品。
    pub(crate) fn load_cover_rules(&mut self) {
        for (pos, face, text) in self.covers.rules() {
            let Some(CoverCfg::Push { tier, pull, .. }) = self.covers.get(pos, face).cloned()
            else {
                continue;
            };
            match self.select_items(&text) {
                Ok(keys) => {
                    let cfg = CoverCfg::Push {
                        tier,
                        pull,
                        keys,
                        rule: Some(text),
                    };
                    if let Err(e) = self.covers.set(pos, face, cfg) {
                        eprintln!("{pos:?} 的面件规则装不回去：{e:?}");
                    }
                }
                Err(e) => {
                    eprintln!("{pos:?} 的面件规则读不懂，已取下：{e}");
                    self.covers.remove(pos, face);
                }
            }
        }
    }

    pub(crate) fn cover_text(&self, face: u8, cfg: &CoverCfg) -> String {
        let items = self.items();
        let key = |i: u32| items.get(mw_items::ItemId(i)).key.as_str();
        let want = match cfg {
            CoverCfg::Push {
                tier,
                pull,
                rule: Some(rule),
                ..
            } => CoverWant::PushRule {
                pull: *pull,
                tier: *tier,
                rule,
            },
            CoverCfg::Push {
                tier, pull, keys, ..
            } => CoverWant::Push {
                pull: *pull,
                tier: *tier,
                keys: keys.iter().map(|&i| key(i)).collect(),
            },
            CoverCfg::Meter { pull, item, mode } => {
                let (mode, n) = match *mode {
                    MeterMode::TopUp(n) => ("topup", n),
                    MeterMode::Exact(n) => ("exact", n),
                    MeterMode::Keep(n) => ("keep", n),
                };
                CoverWant::Meter {
                    pull: *pull,
                    mode,
                    n,
                    key: key(*item),
                }
            }
            CoverCfg::Pump { tier, pull } => CoverWant::Pump {
                pull: *pull,
                tier: *tier,
            },
            CoverCfg::Signal(what) => CoverWant::Signal(match what {
                SignalSource::Stock => "stock",
                SignalSource::Progress => "progress",
                SignalSource::Working => "working",
            }),
            CoverCfg::Switch(need) => CoverWant::Switch(*need),
            CoverCfg::Readout => CoverWant::Readout,
        };
        cover_item(face, Some(&want))
    }
}
