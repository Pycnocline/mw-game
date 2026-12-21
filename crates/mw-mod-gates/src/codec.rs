//! 只保存门与领域的权威规则编码，读档重建地址映射和窗口读数。
use super::*;
use mw_gates::allocate_address;
use mw_runtime::{Reader, Writer};
impl Gates {
    pub(super) fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u64(self.seed)
            .u64(self.view.energy)
            .bytes(&self.book.encode());
        for (_, level) in &self.view.destinations {
            w.u8(*level);
        }
        w.bytes(&self.view.ends.encode())
            .u64(self.due.unwrap_or(0))
            .bytes(&self.link.as_ref().map(Link::encode).unwrap_or_default());
        w.u32(self.view.passages.len() as u32);
        for (p, a) in &self.view.passages {
            w.u64(*p).u64(a.0);
        }
        w.u32(self.trials.len() as u32);
        for (&z, t) in &self.trials {
            w.u8(z).bytes(&t.encode());
            let p = self.view.trials[&z].0;
            w.u32(p.in_window);
        }
        w.u32(self.expiry.len() as u32);
        for &(at, z) in &self.expiry {
            w.u64(at).u8(z);
        }
        w.u64(self.notify.unwrap_or(0))
            .u32(self.unlocked.len() as u32);
        for &z in &self.unlocked {
            w.u8(z);
        }
        w.u64(self.sig_at.unwrap_or(0))
            .u8(match self.last_phase {
                None => 0,
                Some(LinkPhase::Dialing) => 1,
                Some(LinkPhase::Open) => 2,
                Some(LinkPhase::Closed) => 3,
            })
            .u8(u8::from(self.entrance.is_open()))
            .u32(self.records.len() as u32);
        for (&z, r) in &self.records {
            w.u8(z).u32(r.best());
        }
        w.finish()
    }
    pub(super) fn decode(seed: u64, bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        if r.u64()? != seed {
            return Err("门的种子不符".into());
        }
        let mut s = Self {
            seed,
            ..Default::default()
        };
        s.view.energy = r.u64()?;
        s.book = AddressBook::decode(r.bytes()?)?;
        for (i, (a, _)) in s.book.entries().iter().enumerate() {
            if allocate_address(seed as i64, i as u64) != *a {
                return Err("目的地顺序无效".into());
            }
            s.view.destinations.push((*a, r.u8()?));
        }
        s.view.ends = Ends::decode(r.bytes()?)?;
        s.due = Some(r.u64()?).filter(|&t| t != 0);
        let raw = r.bytes()?;
        if !raw.is_empty() {
            let link = Link::decode(raw)?;
            link.clone().close(&mut s.view.ends.clone())?;
            if !s.book.contains(link.target())
                || s.due.is_none() != (link.phase() == LinkPhase::Closed)
            {
                return Err("门预约不一致".into());
            }
            s.link = Some(link);
        } else if s.due.is_some() || s.view.ends.in_transit != 0 {
            return Err("无门货物".into());
        }
        for _ in 0..r.u32()? {
            let p = r.u64()?;
            let a = Address(r.u64()?);
            if !s.book.contains(a) || s.view.passages.insert(p, a).is_some() {
                return Err("通行记录无效".into());
            }
        }
        for _ in 0..r.u32()? {
            let zone = r.u8()?;
            let t = Trial::for_zone(zone).ok_or("无效试炼")?;
            let state = TrialState::decode(r.bytes()?)?;
            let unlocked = state.unlocked_at().is_some();
            let in_window = r.u32()?;
            let remaining = if unlocked {
                0
            } else {
                t.need.saturating_sub(in_window)
            };
            let progress = TrialProgress {
                in_window,
                remaining,
                unlocked,
            };
            s.view.trials.insert(zone, (progress, state.refined()));
            s.trials.insert(zone, state);
        }
        for _ in 0..r.u32()? {
            let at = r.u64()?;
            let zone = r.u8()?;
            let mut probe = s.trials.get(&zone).ok_or("未知试炼窗口")?.clone();
            probe.try_deliver(&Trial::for_zone(zone).ok_or("区域无效")?, at, 0)?;
            s.expiry.insert((at, zone));
        }
        s.notify = Some(r.u64()?).filter(|&v| v > 0);
        for _ in 0..r.u32()? {
            s.unlocked.insert(r.u8()?);
        }
        s.sig_at = Some(r.u64()?).filter(|&v| v > 0);
        s.last_phase = match r.u8()? {
            0 => None,
            1 => Some(LinkPhase::Dialing),
            2 => Some(LinkPhase::Open),
            3 => Some(LinkPhase::Closed),
            _ => return Err("门相位无效".into()),
        };
        if r.u8()? == 1 {
            s.entrance.activate();
        }
        for _ in 0..r.u32()? {
            let zone = r.u8()?;
            let mut rec = RecordPanel::default();
            rec.observe(r.u32()?);
            if Trial::for_zone(zone).is_none() || s.records.insert(zone, rec).is_some() {
                return Err("试炼纪录无效".into());
            }
        }
        if !r.is_empty() || s.notify.is_some() == s.unlocked.is_empty() || s.encode() != bytes {
            return Err("区域存档校验失败".into());
        }
        Ok(s)
    }
}
