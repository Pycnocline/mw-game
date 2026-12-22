//! 安全站登记台：主路复明工程单。交齐后逐秒读路灯，把还灭着的点亮。

use crate::codec;
use mw_expedition::map::{offset, DEPOT, DEPOT_AT, LAMPS, LAMP_OFF, LAMP_ON};
use mw_expedition::rules::{Ledger, LIGHTING};
use mw_runtime::sites::world_link::{Outbox, Stocked, WorldRequest, WorldRequests};
use mw_runtime::sites::{next_second, parse, Site};
use std::num::NonZeroU64;

/// 站点系统与存档域标识。
pub const DEPOT_ID: &str = DEPOT;

/// 登记台状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Depot {
    ledger: Ledger,
    /// 四盏灯都亮过了。
    lit: bool,
    outbox: Outbox,
}

/// 登记台的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DepotView {
    /// 各项（物品键、已交、总数）。
    pub rows: Vec<(&'static str, u32, u32)>,
    /// 路灯已点亮。
    pub lit: bool,
    requests: Vec<WorldRequest>,
}

impl Depot {
    fn waiting(&self) -> bool {
        self.ledger.complete() && !self.lit
    }

    fn answer(&mut self, args: &[&str]) -> Result<(), String> {
        let (offsets, names) = self.outbox.take_read(args)?;
        if names.iter().all(|n| n == LAMP_ON) {
            self.lit = true;
        }
        for (o, name) in offsets.iter().zip(&names) {
            if name == LAMP_OFF {
                self.outbox.write(*o, LAMP_ON, Some(LAMP_OFF))?;
            }
        }
        Ok(())
    }
}

impl Site for Depot {
    const ID: &'static str = DEPOT_ID;
    type View = DepotView;

    fn place(_: &[&str]) -> Result<Self, String> {
        Ok(Self {
            ledger: Ledger::new(&LIGHTING),
            lit: false,
            outbox: Outbox::default(),
        })
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("store", [item, n]) => self.ledger.deliver(item, parse(n)?)?,
            ("world", _) => self.answer(args)?,
            ("done", _) => drop(self.outbox.take_write(args)?),
            _ => return Err("登记台命令无效".into()),
        }
        Ok(Vec::new())
    }

    fn delay_ms(&self, now: u64) -> Option<NonZeroU64> {
        self.waiting().then(|| next_second(now)).flatten()
    }

    fn advance(&mut self, _: u64, _: u64, _: u64) -> bool {
        if !self.waiting() || !self.outbox.pending().is_empty() {
            return false;
        }
        let cells = LAMPS.iter().map(|&l| offset(DEPOT_AT, l)).collect();
        self.outbox.read(cells).is_ok()
    }

    fn view(&self) -> DepotView {
        DepotView {
            rows: self.ledger.rows().collect(),
            lit: self.lit,
            requests: self.outbox.pending().to_vec(),
        }
    }

    fn encode(&self) -> Vec<u8> {
        let mut out = vec![u8::from(self.lit)];
        codec::put_ledger(&mut out, &self.ledger);
        self.outbox.encode_into(&mut out);
        out
    }

    fn decode(mut bytes: &[u8]) -> Result<Self, String> {
        let b = &mut bytes;
        let lit = codec::flag(b)?;
        let ledger = codec::ledger(b, &LIGHTING)?;
        let outbox = Outbox::decode_from(b)?;
        if !b.is_empty() {
            return Err("登记台存档尾部多余".into());
        }
        Ok(Self {
            ledger,
            lit,
            outbox,
        })
    }
}

impl WorldRequests for DepotView {
    fn world_requests(&self) -> Vec<WorldRequest> {
        self.requests.clone()
    }
}

impl Stocked for DepotView {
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
