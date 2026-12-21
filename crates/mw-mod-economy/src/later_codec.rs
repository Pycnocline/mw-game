//! 后期规则状态的存档扩展（标记 2），接在引导扩展之后；与默认状态相同时不写。
use crate::later::LaterState;
use mw_economy::tools_coin_exchange_later::{Layout, Prefs};
use mw_economy::tools_quest_guidance_later::{BoardParts, TaskBoard};
use mw_economy::BagId;
use mw_runtime::{Reader, Writer};

const TAG: u8 = 2;

fn same_default(s: &LaterState) -> bool {
    s.team_coins == 0
        && s.team_selected.is_empty()
        && s.online == 0
        && s.prefs.is_empty()
        && s.gates.is_empty()
        && s.board == TaskBoard::default()
        && s.unlocked.is_empty()
        && s.boosted.is_empty()
        && s.stations.is_empty()
        && s.seq == 0
}

fn strs(w: &mut Writer, v: impl ExactSizeIterator<Item = String>) {
    w.u32(v.len() as u32);
    v.for_each(|s| {
        w.str(&s);
    });
}

pub(crate) fn write(s: &LaterState, w: &mut Writer) {
    if same_default(s) {
        return;
    }
    w.u8(TAG).u64(s.team_coins).u32(s.online).u64(s.seq);
    w.u32(s.team_selected.len() as u32);
    s.team_selected.iter().for_each(|p| {
        w.u64(*p);
    });
    w.u32(s.prefs.len() as u32);
    for (p, pf) in &s.prefs {
        w.u64(*p).u32(u32::from(pf.layout == Layout::Tiles));
        strs(w, pf.favorites.iter().cloned());
    }
    w.u32(s.gates.len() as u32);
    for (e, q) in &s.gates {
        w.str(e);
        strs(w, q.iter().cloned());
    }
    strs(w, s.unlocked.iter().cloned());
    w.u32(s.boosted.len() as u32);
    for b in &s.boosted {
        w.u64(b.player).u8(b.tier).u64(b.seq);
    }
    w.u32(s.stations.len() as u32);
    for (id, (m, seen)) in &s.stations {
        w.str(id).str(m).u8(u8::from(*seen));
    }
    let p = s.board.parts();
    w.u32(p.done.len() as u32);
    p.done.iter().for_each(|(k, v)| {
        w.str(k).u64(*v);
    });
    w.u32(p.progress.len() as u32);
    p.progress.iter().for_each(|(k, v)| {
        w.str(k).u32(*v);
    });
    w.u32(p.claimed.len() as u32);
    p.claimed.iter().for_each(|(k, v)| {
        w.str(k).u64(*v);
    });
    w.u32(p.seen.len() as u32);
    p.seen.iter().for_each(|v| {
        w.u64(*v);
    });
}

fn read_strs(r: &mut Reader<'_>) -> Result<Vec<String>, String> {
    (0..r.u32()?).map(|_| Ok(r.str()?.to_string())).collect()
}

fn flag(v: u8) -> Result<bool, String> {
    match v {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err("后期存档标志非法".into()),
    }
}

pub(crate) fn read(r: &mut Reader<'_>) -> Result<LaterState, String> {
    let mut s = LaterState::default();
    if r.is_empty() {
        return Ok(s);
    }
    if r.u8()? != TAG {
        return Err("后期存档扩展版本不符".into());
    }
    s.team_coins = r.u64()?;
    s.online = r.u32()?;
    s.seq = r.u64()?;
    for _ in 0..r.u32()? {
        s.team_selected.insert(r.u64()?);
    }
    for _ in 0..r.u32()? {
        let p = r.u64()?;
        let mut pf = Prefs::default();
        if flag(u8::try_from(r.u32()?).map_err(|_| "显示方式非法")?)? {
            pf.layout = Layout::Tiles;
        }
        pf.favorites = read_strs(r)?.into_iter().collect();
        s.prefs.insert(p, pf);
    }
    for _ in 0..r.u32()? {
        let e = r.str()?.to_string();
        s.gates.insert(e, read_strs(r)?);
    }
    s.unlocked = read_strs(r)?.into_iter().collect();
    for _ in 0..r.u32()? {
        s.boosted.insert(BagId {
            player: r.u64()?,
            tier: r.u8()?,
            seq: r.u64()?,
        });
    }
    for _ in 0..r.u32()? {
        let id = r.str()?.to_string();
        let m = r.str()?.to_string();
        s.stations.insert(id, (m, flag(r.u8()?)?));
    }
    let mut p = BoardParts::default();
    for _ in 0..r.u32()? {
        p.done.insert(r.str()?.to_string(), r.u64()?);
    }
    for _ in 0..r.u32()? {
        p.progress.insert(r.str()?.to_string(), r.u32()?);
    }
    for _ in 0..r.u32()? {
        p.claimed.insert((r.str()?.to_string(), r.u64()?));
    }
    for _ in 0..r.u32()? {
        p.seen.insert(r.u64()?);
    }
    s.board = TaskBoard::from_parts(p).map_err(|e| e.to_string())?;
    Ok(s)
}
