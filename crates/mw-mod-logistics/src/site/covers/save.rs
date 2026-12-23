//! 面件的存档：一行一个件，物品按登记键存，换了物品表也不会错位。
//!
//! 行格式 `x y z 面 种类 参数…`：
//! `push 级别 方向 键,键`、`push 级别 方向 =rule 规则`、`meter 方向 模式 件数 键`、`pump 级别 方向`、
//! `signal 来源 强度`、`switch 阈值 读数…`、`readout`，方向是 `push` 或 `pull`。拍点不存档，读档后从下一个
//! 250 毫秒边界重新起拍，结果只取决于游戏时间。
//! 开关件的读数是它从信号电路得到的：`=强度` 为现在的，`时刻:强度` 从那时起生效，`-` 是没接线。

use super::link::Heard;
use super::{CoverCfg, Covers, MeterMode, SignalSource};
use mw_world::{BlockPos, Coord};
use std::collections::BTreeMap;

fn dir(pull: bool) -> &'static str {
    if pull {
        "pull"
    } else {
        "push"
    }
}

fn parse_dir(s: &str) -> Option<bool> {
    match s {
        "pull" => Some(true),
        "push" => Some(false),
        _ => None,
    }
}

impl Covers {
    /// 序列化全部面件；`key_of` 把物品编号换成登记键，查不到的物品丢掉。
    pub fn save(&self, key_of: impl Fn(u32) -> Option<String>) -> Vec<u8> {
        let signals = self.signals.read().unwrap_or_else(|e| e.into_inner());
        let mut out = String::new();
        for (&(p, face), cfg) in &self.cfg {
            let body = match cfg {
                CoverCfg::Push {
                    tier,
                    pull,
                    keys,
                    rule,
                } => {
                    // 按规则设的只存原文，读档后重新判定。
                    let tail = match rule {
                        Some(rule) => format!("=rule {rule}"),
                        None => {
                            let keys: Vec<String> =
                                keys.iter().filter_map(|&k| key_of(k)).collect();
                            keys.join(",")
                        }
                    };
                    format!("push {tier} {} {tail}", dir(*pull))
                }
                CoverCfg::Meter { pull, item, mode } => {
                    let Some(key) = key_of(*item) else {
                        continue;
                    };
                    let (name, n) = match mode {
                        MeterMode::TopUp(n) => ("topup", n),
                        MeterMode::Exact(n) => ("exact", n),
                        MeterMode::Keep(n) => ("keep", n),
                    };
                    format!("meter {} {name} {n} {key}", dir(*pull))
                }
                CoverCfg::Pump { tier, pull } => format!("pump {tier} {}", dir(*pull)),
                CoverCfg::Signal(what) => {
                    let what = match what {
                        SignalSource::Stock => "stock",
                        SignalSource::Progress => "progress",
                        SignalSource::Working => "working",
                    };
                    let level = signals.levels.get(&(p, face)).copied().unwrap_or(0);
                    format!("signal {what} {level}")
                }
                CoverCfg::Readout => "readout".to_owned(),
                CoverCfg::Switch(need) => {
                    format!("switch {need}{}", heard_text(&signals.heard((p, face))))
                }
            };
            out.push_str(&format!("{} {} {} {face} {body}\n", p.x, p.y, p.z));
        }
        out.into_bytes()
    }

    /// 读回全部面件，整体替换；有一行读不出就整体拒绝，保持原状。
    pub fn load(
        &mut self,
        bytes: &[u8],
        id_of: impl Fn(&str) -> Option<u32>,
    ) -> Result<(), String> {
        let text = std::str::from_utf8(bytes).map_err(|_| "面件存档不是文本".to_owned())?;
        let mut map = BTreeMap::new();
        let mut levels = BTreeMap::new();
        let mut heard = Vec::new();
        for line in text.lines().filter(|l| !l.is_empty()) {
            let (key, cfg, level, wire) =
                parse_line(line, &id_of).ok_or_else(|| format!("面件存档行读不出：{line}"))?;
            if let Some(level) = level {
                levels.insert(key, level);
            }
            heard.push((key, wire));
            map.insert(key, cfg);
        }
        let old: Vec<_> = self.cfg.keys().copied().collect();
        self.cfg = map;
        self.faces.clear();
        for &(pos, face) in self.cfg.keys() {
            *self.faces.entry(pos).or_default() |= 1 << face;
        }
        for key in old.into_iter().chain(self.cfg.keys().copied()) {
            self.pending.key(key);
        }
        self.signals_mut().replace(levels);
        self.signals_mut().set_heard(heard);
        Ok(())
    }
}

type Line = ((BlockPos, u8), CoverCfg, Option<u8>, Heard);

fn heard_text(heard: &Heard) -> String {
    let mut out = String::new();
    if let Some(v) = heard.now {
        out.push_str(&format!(" ={v}"));
    }
    for (at, level) in &heard.mail {
        let level = level.map_or("-".to_owned(), |v| v.to_string());
        out.push_str(&format!(" {at}:{level}"));
    }
    out
}

fn parse_heard<'a>(words: impl Iterator<Item = &'a str>) -> Option<Heard> {
    let mut heard = Heard::default();
    for w in words {
        if let Some(v) = w.strip_prefix('=') {
            heard.now = Some(v.parse().ok()?);
        } else {
            let (at, level) = w.split_once(':')?;
            let level = match level {
                "-" => None,
                v => Some(v.parse().ok()?),
            };
            heard.mail.push((at.parse().ok()?, level));
        }
    }
    Some(heard)
}

fn parse_line(line: &str, id_of: &impl Fn(&str) -> Option<u32>) -> Option<Line> {
    let mut f = line.split(' ');
    let mut next = || f.next();
    let mut coord = || next()?.parse::<Coord>().ok();
    let pos = BlockPos::new(coord()?, coord()?, coord()?);
    let face: u8 = next()?.parse().ok()?;
    let mut level = None;
    let mut heard = Heard::default();
    let cfg = match next()? {
        "push" => {
            let tier = next()?.parse().ok()?;
            let pull = parse_dir(next()?)?;
            let tail = next().unwrap_or("");
            let rule = (tail == "=rule").then(|| f.collect::<Vec<_>>().join(" "));
            let listed = tail.split(',').filter(|k| !k.is_empty() && *k != "=rule");
            CoverCfg::Push {
                tier,
                pull,
                keys: listed.filter_map(id_of).collect(),
                rule,
            }
        }
        "meter" => {
            let pull = parse_dir(next()?)?;
            let name = next()?;
            let n = next()?.parse().ok()?;
            let mode = match name {
                "topup" => MeterMode::TopUp(n),
                "exact" => MeterMode::Exact(n),
                "keep" => MeterMode::Keep(n),
                _ => return None,
            };
            CoverCfg::Meter {
                pull,
                item: id_of(next()?)?,
                mode,
            }
        }
        "pump" => CoverCfg::Pump {
            tier: next()?.parse().ok()?,
            pull: parse_dir(next()?)?,
        },
        "signal" => {
            let what = match next()? {
                "stock" => SignalSource::Stock,
                "progress" => SignalSource::Progress,
                "working" => SignalSource::Working,
                _ => return None,
            };
            level = Some(next()?.parse().ok()?);
            CoverCfg::Signal(what)
        }
        "readout" => CoverCfg::Readout,
        "switch" => {
            let need = next()?.parse().ok()?;
            heard = parse_heard(f)?;
            CoverCfg::Switch(need)
        }
        _ => return None,
    };
    Covers::check(face, &cfg).ok()?;
    Some(((pos, face), cfg, level, heard))
}
