//! 每条监听保留独立的规则记录。添加新监听不能重置旧规则的预算和冷却。
use mw_runtime::{Reader, Writer};
use mw_steward::{Action, Cond, Engine, Observation, Recipes, Rule};

const COOLDOWN: u64 = 60_000;
const DAY: u64 = 86_400_000;
const BUDGET: u32 = 24;
struct NotifyOnly;
impl Recipes for NotifyOnly {
    fn inputs(&self, _: &str) -> Option<Vec<String>> {
        None
    }
    fn outputs(&self, _: &str) -> Option<Vec<String>> {
        None
    }
}

/// 已提交的站内通知。条件未触发前不推断库存为零。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alert {
    /// 首次严格低于此数时可提醒。
    pub threshold: u64,
    /// 最近一次库存观测。
    pub stock: Option<u64>,
    /// 每次实际送达只增加一次。
    pub delivered: u64,
    /// 上次送达的游戏时刻。
    pub last_ms: Option<u64>,
    /// 最近一次耗尽额度的游戏日。
    pub exhausted_day: Option<u64>,
}
#[derive(Clone)]
pub struct Watch {
    engine: Engine,
    pub alert: Alert,
}
impl Watch {
    pub fn new(id: u32, base: u32, owner: u64, item: &str, n: u64) -> Result<Self, String> {
        let rule = Rule {
            id,
            base,
            owner,
            when: Cond::StockBelow {
                item: item.into(),
                n,
            },
            then: vec![Action::Notify],
            daily_budget: BUDGET,
            cooldown_ms: COOLDOWN,
            enabled: true,
        };
        let engine =
            Engine::try_new(vec![rule], &NotifyOnly).map_err(|e| format!("规则不合法 {e:?}"))?;
        Ok(Self {
            engine,
            alert: Alert {
                threshold: n,
                stock: None,
                delivered: 0,
                last_ms: None,
                exhausted_day: None,
            },
        })
    }
    pub fn observe(&mut self, base: u32, item: &str, amount: u64) {
        self.alert.stock = Some(amount);
        self.engine.observe(
            base,
            Observation::Stock {
                item: item.into(),
                amount,
            },
        );
    }
    pub fn delay(&self, now: u64, next: u64) -> Option<u64> {
        let a = &self.alert;
        if a.stock? >= a.threshold {
            return None;
        }
        if a.exhausted_day == Some(now / DAY) {
            return Some(DAY - now % DAY);
        }
        Some(a.last_ms.map_or(next, |t| {
            t.saturating_add(COOLDOWN).saturating_sub(now).max(next)
        }))
    }
    pub fn evaluate(&mut self, base: u32, owner: u64, now: u64) -> bool {
        let result = self.engine.step(now);
        if !result.skipped.is_empty() {
            self.alert.exhausted_day = Some(now / DAY);
            return true;
        }
        if result
            .fires
            .iter()
            .any(|f| f.base == base && f.owner == owner && f.actions == [Action::Notify])
        {
            self.alert.last_ms = Some(now);
            self.alert.delivered += 1;
            return true;
        }
        false
    }
    pub fn write(&self, w: &mut Writer) {
        w.bytes(&self.engine.encode())
            .u64(self.alert.threshold)
            .u64(self.alert.delivered);
        for v in [
            self.alert.stock,
            self.alert.last_ms,
            self.alert.exhausted_day,
        ] {
            w.u8(v.is_some() as u8);
            if let Some(n) = v {
                w.u64(n);
            }
        }
    }
    pub fn read(r: &mut Reader<'_>) -> Result<Self, String> {
        let engine = Engine::decode_checked(r.bytes()?, &NotifyOnly)
            .map_err(|e| format!("规则存档错误 {e:?}"))?;
        let (threshold, delivered) = (r.u64()?, r.u64()?);
        let mut read = || match r.u8()? {
            0 => Ok(None),
            1 => Ok(Some(r.u64()?)),
            _ => Err(String::from("观测值编码错误")),
        };
        let alert = Alert {
            threshold,
            delivered,
            stock: read()?,
            last_ms: read()?,
            exhausted_day: read()?,
        };
        Ok(Self { engine, alert })
    }
}
