//! 断电记录仪的存档域：版本字节、停摆基线、各记录仪的记录，小端编码。

use super::OutageSite;
use mw_gridstore::power_monitoring_later::{OutageEvent, OutageReason, OutageRecorder};
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet};

const VERSION: u8 = 1;

fn put_pos(out: &mut Vec<u8>, p: [i32; 3]) {
    for v in p {
        out.extend(v.to_le_bytes());
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let (head, rest) = self.0.split_first_chunk::<N>().ok_or("断电记录被截断")?;
        self.0 = rest;
        Ok(*head)
    }
    fn count(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take()?))
    }
    fn pos(&mut self) -> Result<[i32; 3], String> {
        let mut p = [0; 3];
        for v in &mut p {
            *v = i32::from_le_bytes(self.take()?);
        }
        Ok(p)
    }
}

impl OutageSite {
    /// 编码全部记录仪；`now_ms` 时已过期的记录不再写。
    pub(crate) fn save(&self, now_ms: u64) -> Vec<u8> {
        let mut out = vec![VERSION, u8::from(self.stalled.is_some())];
        let stalled = self.stalled.iter().flatten();
        out.extend((stalled.clone().count() as u32).to_le_bytes());
        for p in stalled {
            put_pos(&mut out, [p.x, p.y, p.z]);
        }
        out.extend((self.at.len() as u32).to_le_bytes());
        for (p, recorder) in &self.at {
            put_pos(&mut out, [p.x, p.y, p.z]);
            let events = recorder.view(now_ms);
            out.extend((events.len() as u32).to_le_bytes());
            for e in events {
                out.extend(e.at_ms.to_le_bytes());
                put_pos(&mut out, e.pos);
                out.push(u8::from(e.reason == OutageReason::Blackout));
            }
        }
        out
    }

    /// 读回；格式不对时保持原状并返回原因。
    pub(crate) fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut r = Reader(bytes);
        if r.take::<1>()? != [VERSION] {
            return Err("不支持的断电记录版本".into());
        }
        let primed = r.take::<1>()? != [0];
        let mut stalled = BTreeSet::new();
        for _ in 0..r.count()? {
            let [x, y, z] = r.pos()?;
            stalled.insert(BlockPos::new(x, y, z));
        }
        let mut at = BTreeMap::new();
        for _ in 0..r.count()? {
            let [x, y, z] = r.pos()?;
            let mut events = Vec::new();
            for _ in 0..r.count()? {
                let at_ms = u64::from_le_bytes(r.take()?);
                let pos = r.pos()?;
                let reason = match r.take::<1>()? {
                    [0] => OutageReason::Paused,
                    [1] => OutageReason::Blackout,
                    _ => return Err("未知的停摆原因".into()),
                };
                events.push(OutageEvent { at_ms, pos, reason });
            }
            // 稳定排序：同一时刻的几条保持原来的显示顺序。
            events.sort_by_key(|e| e.at_ms);
            let mut recorder = OutageRecorder::new();
            events.into_iter().for_each(|e| recorder.record(e));
            at.insert(BlockPos::new(x, y, z), recorder);
        }
        if !r.0.is_empty() {
            return Err("断电记录有多余数据".into());
        }
        self.at = at;
        self.stalled = primed.then_some(stalled);
        Ok(())
    }
}

/// 断电记录仪的记录域；旧存档没有它，按没有记录读入。
pub const OUTAGE: &str = "workshop_outage";

impl crate::FactoryState {
    pub(crate) fn load_outage(&mut self, store: &mut dyn mw_save::StateStore) {
        match store.read_state(OUTAGE) {
            Ok(Some(bytes)) => {
                if let Err(e) = self.outage.load(&bytes) {
                    eprintln!("存档里的断电记录读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的断电记录读取失败，已跳过：{e}"),
        }
    }

    pub(crate) fn save_outage(
        &self,
        store: &mut dyn mw_save::StateStore,
        failed: &mut Vec<String>,
    ) {
        let bytes = self.outage.save(self.industry.now_ms());
        if let Err(e) = store.write_state(OUTAGE, &bytes) {
            failed.push(format!("{OUTAGE}：{e}"));
        }
    }
}
