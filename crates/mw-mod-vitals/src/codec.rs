//! 体征记录与状态表的二进制编码，存档域 `base:vitals` 版本 1。

use crate::state::Entry;
use crate::{VitalsRec, VitalsState, STEP_MS};
use mw_runtime::{Reader, Writer};
use mw_vitals::{Snapshot, VitalsConfig};
use std::collections::BTreeMap;

const MAX_PLAYERS: u32 = 1 << 20;

pub(crate) fn write_rec(w: &mut Writer, rec: &VitalsRec) {
    let s = &rec.snap;
    for v in [
        s.health,
        s.air_ms,
        s.burning_ms,
        s.invuln_ms,
        s.since_hurt_ms,
        s.regen_ms,
        s.lava_ms,
        s.burn_ms,
        s.drown_ms,
        s.suffocate_ms,
        s.void_ms,
        rec.carry_ms,
    ] {
        w.u32(v);
    }
    let has_starve = s.starve_ms > 0;
    w.u8(u8::from(s.dead)
        | (u8::from(s.invulnerable) << 1)
        | (u8::from(rec.relic_done) << 2)
        | (u8::from(has_starve) << 3))
        .u64(rec.death_seq);
    if has_starve {
        w.u32(s.starve_ms);
    }
}

pub(crate) fn read_rec(r: &mut Reader<'_>) -> Result<VitalsRec, String> {
    let mut n = [0u32; 12];
    for v in &mut n {
        *v = r.u32()?;
    }
    let flags = r.u8()?;
    if flags > 15 {
        return Err("标志位无效".into());
    }
    let death_seq = r.u64()?;
    let starve_ms = if flags & 8 != 0 { r.u32()? } else { 0 };
    let snap = Snapshot {
        health: n[0],
        air_ms: n[1],
        burning_ms: n[2],
        invuln_ms: n[3],
        since_hurt_ms: n[4],
        regen_ms: n[5],
        lava_ms: n[6],
        burn_ms: n[7],
        drown_ms: n[8],
        suffocate_ms: n[9],
        void_ms: n[10],
        starve_ms,
        dead: flags & 1 != 0,
        invulnerable: flags & 2 != 0,
    };
    if snap.dead != (snap.health == 0) {
        return Err("死亡标志与生命不符".into());
    }
    if n[11] >= STEP_MS {
        return Err("残余毫秒越界".into());
    }
    let relic_done = flags & 4 != 0;
    if relic_done && !snap.dead {
        return Err("未死亡却标记遗物已处理".into());
    }
    if snap.dead && death_seq == 0 {
        return Err("已死亡但死亡序号为 0".into());
    }
    Ok(VitalsRec {
        snap,
        carry_ms: n[11],
        death_seq,
        relic_done,
    })
}

/// 编码全体玩家，按玩家号升序，同一状态编码结果相同。
pub(crate) fn save_state(st: &VitalsState) -> Vec<u8> {
    let mut w = Writer::new();
    w.u32(st.entries.len() as u32);
    for (id, e) in &st.entries {
        w.u64(*id).u64(e.rev).u64(e.updated_ms);
        write_rec(&mut w, &e.rec);
    }
    w.finish()
}

/// 解码并全体校验，任何错误都不产生部分状态。
pub(crate) fn restore_state(cfg: VitalsConfig, bytes: &[u8]) -> Result<VitalsState, String> {
    let mut r = Reader::new(bytes);
    let n = r.u32()?;
    if n > MAX_PLAYERS {
        return Err("玩家数超限".into());
    }
    let mut entries = BTreeMap::new();
    for _ in 0..n {
        let id = r.u64()?;
        let (rev, updated_ms) = (r.u64()?, r.u64()?);
        let rec = read_rec(&mut r)?;
        let entry = Entry {
            rec,
            rev,
            updated_ms,
        };
        if entries.insert(id, entry).is_some() {
            return Err("玩家号重复".into());
        }
    }
    if !r.is_empty() {
        return Err("体征存档存在多余字节".into());
    }
    Ok(VitalsState { cfg, entries })
}
