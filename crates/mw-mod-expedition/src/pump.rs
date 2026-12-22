//! 泵站控制台：排水复通工程单。交齐且路灯有电时抽水，降到开通线后清掉水闸和积水。
//!
//! 供电每游戏秒读一次，断电时水位停在原处。

use crate::codec;
use mw_expedition::map::{offset, passage, LAMP_ON, POWER_PROBE, PUMP, PUMP_AT};
use mw_expedition::rules::{pump, Ledger, DRAINAGE, DRY_ML, FLOODED_ML};
use mw_runtime::sites::world_link::{Outbox, Stocked, WorldRequest, WorldRequests};
use mw_runtime::sites::{next_second, parse, Site};
use std::num::NonZeroU64;

/// 站点系统与存档域标识。
pub const PUMP_ID: &str = PUMP;

/// 泵站现在处于哪一步。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PumpState {
    /// 备件还没交齐。
    Broken,
    /// 修好了，路上没电。
    NoPower,
    /// 正在抽水。
    Pumping,
    /// 水位到了开通线，正在清水闸。
    Opening,
    /// 检修道已开通。
    Open,
}

/// 泵站状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pump {
    ledger: Ledger,
    water_ml: u64,
    powered: bool,
    open: bool,
    outbox: Outbox,
}

/// 泵站的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PumpView {
    /// 各项（物品键、已交、总数）。
    pub rows: Vec<(&'static str, u32, u32)>,
    /// 当前积水，升。
    pub water_l: u64,
    /// 所处步骤。
    pub state: PumpState,
    requests: Vec<WorldRequest>,
}

impl Pump {
    fn state(&self) -> PumpState {
        match () {
            () if self.open => PumpState::Open,
            () if !self.ledger.complete() => PumpState::Broken,
            () if self.water_ml <= DRY_ML => PumpState::Opening,
            () if self.powered => PumpState::Pumping,
            () => PumpState::NoPower,
        }
    }

    /// 读回来的第一格是供电灯，其余是检修道。
    fn answer(&mut self, args: &[&str]) -> Result<(), String> {
        let (offsets, names) = self.outbox.take_read(args)?;
        self.powered = names.first().is_some_and(|n| n == LAMP_ON);
        if self.water_ml > DRY_ML {
            return Ok(());
        }
        let cells = passage();
        let gate = || offsets.iter().zip(&names).skip(1).zip(&cells);
        self.open = gate().all(|((_, name), _)| name == "base:air");
        for ((o, name), (_, expected)) in gate() {
            if name == expected {
                self.outbox.write(*o, "base:air", Some(expected))?;
            }
        }
        Ok(())
    }
}

impl Site for Pump {
    const ID: &'static str = PUMP_ID;
    type View = PumpView;

    fn place(_: &[&str]) -> Result<Self, String> {
        Ok(Self {
            ledger: Ledger::new(&DRAINAGE),
            water_ml: FLOODED_ML,
            powered: false,
            open: false,
            outbox: Outbox::default(),
        })
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("store", [item, n]) => self.ledger.deliver(item, parse(n)?)?,
            ("world", _) => self.answer(args)?,
            ("done", _) => drop(self.outbox.take_write(args)?),
            _ => return Err("泵站命令无效".into()),
        }
        Ok(Vec::new())
    }

    fn delay_ms(&self, now: u64) -> Option<NonZeroU64> {
        (self.ledger.complete() && !self.open)
            .then(|| next_second(now))
            .flatten()
    }

    fn advance(&mut self, from: u64, to: u64, _: u64) -> bool {
        if !self.ledger.complete() || self.open {
            return false;
        }
        let before = self.water_ml;
        if self.powered {
            self.water_ml = pump(self.water_ml, to - from);
        }
        let asked = self.outbox.pending().is_empty() && {
            let cells = std::iter::once(POWER_PROBE)
                .chain(passage().into_iter().map(|c| c.0))
                .map(|c| offset(PUMP_AT, c))
                .collect();
            self.outbox.read(cells).is_ok()
        };
        asked || before != self.water_ml
    }

    fn view(&self) -> PumpView {
        PumpView {
            rows: self.ledger.rows().collect(),
            water_l: self.water_ml / 1000,
            state: self.state(),
            requests: self.outbox.pending().to_vec(),
        }
    }

    fn encode(&self) -> Vec<u8> {
        let mut out = vec![u8::from(self.powered), u8::from(self.open)];
        out.extend(self.water_ml.to_le_bytes());
        codec::put_ledger(&mut out, &self.ledger);
        self.outbox.encode_into(&mut out);
        out
    }

    fn decode(mut bytes: &[u8]) -> Result<Self, String> {
        let b = &mut bytes;
        let powered = codec::flag(b)?;
        let open = codec::flag(b)?;
        let water = codec::take(b, 8)?.try_into().map_err(|_| "水位损坏")?;
        let water_ml = u64::from_le_bytes(water);
        if !(DRY_ML..=FLOODED_ML).contains(&water_ml) {
            return Err("水位超出范围".into());
        }
        let ledger = codec::ledger(b, &DRAINAGE)?;
        let outbox = Outbox::decode_from(b)?;
        if !b.is_empty() {
            return Err("泵站存档尾部多余".into());
        }
        Ok(Self {
            ledger,
            water_ml,
            powered,
            open,
            outbox,
        })
    }
}

impl WorldRequests for PumpView {
    fn world_requests(&self) -> Vec<WorldRequest> {
        self.requests.clone()
    }
}

impl Stocked for PumpView {
    fn stock(&self) -> Vec<(String, u64)> {
        Vec::new()
    }
    fn accepts(&self, item: &str) -> u64 {
        self.rows
            .iter()
            .find(|r| r.0 == item)
            .map_or(0, |r| u64::from(r.2 - r.1))
    }
}
