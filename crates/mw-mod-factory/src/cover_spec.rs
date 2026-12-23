//! 机器面件的设置文本：贴面走 [`crate::Kind::Configure`]，文本是 `cover:` 开头的一行。
//!
//! - `cover:<面>:push:<push|pull>:<级别>:<键,键>` 推送件
//! - `cover:<面>:push:<push|pull>:<级别>:rule=<规则>` 按规则卡片筛选的推送件
//! - `cover:<面>:meter:<push|pull>:<topup|exact|keep>:<件数>:<键>` 定量件
//! - `cover:<面>:pump:<push|pull>:<级别>` 泵件
//! - `cover:<面>:signal:<stock|progress|working>` 信号件
//! - `cover:<面>:switch:<阈值 0 至 15>` 开关件
//! - `cover:<面>:readout` 读数件
//! - `cover:<面>:off` 取下
//!
//! 面序号 0 至 5 依次是 +x、-x、+y、-y、+z、-z。`push`/`pull` 是从宿主推出或从邻格拉入。

/// 面件设置的前缀。
pub const COVER_PREFIX: &str = "cover:";

/// 要贴的件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CoverWant<'a> {
    /// 推送件。
    Push {
        /// 从邻格拉入。
        pull: bool,
        /// 级别。
        tier: u8,
        /// 白名单物品键。
        keys: Vec<&'a str>,
    },
    /// 按规则卡片筛选的推送件。
    PushRule {
        /// 从邻格拉入。
        pull: bool,
        /// 级别。
        tier: u8,
        /// `mw-filter` 的规则原文。
        rule: &'a str,
    },
    /// 定量件。
    Meter {
        /// 从邻格拉入。
        pull: bool,
        /// `topup`、`exact` 或 `keep`。
        mode: &'a str,
        /// 件数。
        n: u32,
        /// 物品键。
        key: &'a str,
    },
    /// 泵件。
    Pump {
        /// 从邻格拉入。
        pull: bool,
        /// 级别。
        tier: u8,
    },
    /// 信号件，读 `stock`、`progress` 或 `working`。
    Signal(&'a str),
    /// 开关件的阈值。
    Switch(u8),
    /// 读数件。
    Readout,
}

/// 一条面件设置：面序号和要贴的件；`None` 表示取下。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoverSpec<'a> {
    /// 面序号。
    pub face: u8,
    /// 要贴的件。
    pub want: Option<CoverWant<'a>>,
}

/// 把设置写成文本。
pub fn cover_item(face: u8, want: Option<&CoverWant<'_>>) -> String {
    let dir = |pull: bool| if pull { "pull" } else { "push" };
    let body = match want {
        None => "off".to_owned(),
        Some(CoverWant::Push { pull, tier, keys }) => {
            format!("push:{}:{tier}:{}", dir(*pull), keys.join(","))
        }
        Some(CoverWant::PushRule { pull, tier, rule }) => {
            format!("push:{}:{tier}:rule={rule}", dir(*pull))
        }
        Some(CoverWant::Meter { pull, mode, n, key }) => {
            format!("meter:{}:{mode}:{n}:{key}", dir(*pull))
        }
        Some(CoverWant::Pump { pull, tier }) => format!("pump:{}:{tier}", dir(*pull)),
        Some(CoverWant::Signal(what)) => format!("signal:{what}"),
        Some(CoverWant::Switch(need)) => format!("switch:{need}"),
        Some(CoverWant::Readout) => "readout".to_owned(),
    };
    format!("{COVER_PREFIX}{face}:{body}")
}

/// 面件设置对应的背包物品键（不含 `base:` 前缀）。
pub fn cover_item_key(want: &CoverWant<'_>) -> String {
    match want {
        CoverWant::Push { tier, .. } | CoverWant::PushRule { tier, .. } => {
            format!("cover_push_t{tier}")
        }
        CoverWant::Pump { tier, .. } => format!("cover_pump_t{tier}"),
        CoverWant::Meter { .. } => "cover_meter".to_owned(),
        CoverWant::Signal(_) => "cover_signal".to_owned(),
        CoverWant::Switch(_) => "cover_switch".to_owned(),
        CoverWant::Readout => "cover_readout".to_owned(),
    }
}

fn pull_of(s: &str) -> Option<bool> {
    match s {
        "pull" => Some(true),
        "push" => Some(false),
        _ => None,
    }
}

/// [`cover_item`] 的逆：不是这种编码为 `None`。
pub fn parse_cover(item: &str) -> Option<CoverSpec<'_>> {
    let mut it = item.strip_prefix(COVER_PREFIX)?.splitn(3, ':');
    let face = it.next()?.parse().ok()?;
    let kind = it.next()?;
    let rest = it.next().unwrap_or("");
    let mut p = rest.split(':');
    let want = match kind {
        "off" => None,
        "push" => {
            // 第三段整段保留：规则原文里可以有冒号。
            let mut p = rest.splitn(3, ':');
            let pull = pull_of(p.next()?)?;
            let tier = p.next()?.parse().ok()?;
            let last = p.next().unwrap_or("");
            Some(match last.strip_prefix("rule=") {
                Some(rule) => CoverWant::PushRule { pull, tier, rule },
                None => {
                    let keys = last.split(',').filter(|k| !k.is_empty()).collect();
                    CoverWant::Push { pull, tier, keys }
                }
            })
        }
        "meter" => Some(CoverWant::Meter {
            pull: pull_of(p.next()?)?,
            mode: p.next()?,
            n: p.next()?.parse().ok()?,
            key: p.next()?,
        }),
        "pump" => Some(CoverWant::Pump {
            pull: pull_of(p.next()?)?,
            tier: p.next()?.parse().ok()?,
        }),
        "signal" => Some(CoverWant::Signal(p.next()?)),
        "readout" => Some(CoverWant::Readout),
        "switch" => Some(CoverWant::Switch(p.next()?.parse().ok()?)),
        _ => return None,
    };
    Some(CoverSpec { face, want })
}
