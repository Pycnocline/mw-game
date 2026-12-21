//! 经济、奖励袋与奖杯系统二进制存档编码与解码。

use crate::system::{BagIssued, BagOpened, EconomySystem, ExchangeBought, TrophyAwarded};
use mw_economy::{Account, Exchange, Issuer, Trophies, EXCHANGE_JSON};
use mw_runtime::{Reader, Writer};
use std::collections::BTreeMap;

pub(crate) fn save_state(sys: &EconomySystem) -> Vec<u8> {
    let mut w = Writer::new();
    w.u64(sys.now_ms)
        .u32(sys.day)
        .bytes(&sys.issuer.encode())
        .bytes(&sys.trophies.encode())
        .u64(sys.total_bought)
        .u64(sys.total_bags_issued)
        .u64(sys.total_bags_opened)
        .u32(u32::from(sys.dirty));

    w.u32(sys.awarded_ids.len() as u32);
    for id in &sys.awarded_ids {
        w.str(id);
    }

    w.u32(sys.accounts.len() as u32);
    for (&player, (acc, stage)) in &sys.accounts {
        w.u64(player).bytes(&acc.encode()).u32(u32::from(*stage));
    }

    w.u32(sys.queued_bought.len() as u32);
    for ev in &sys.queued_bought {
        w.u64(ev.player)
            .str(&ev.entry_id)
            .str(&ev.item)
            .u32(ev.count);
    }

    w.u32(sys.queued_issued.len() as u32);
    for ev in &sys.queued_issued {
        w.u64(ev.player)
            .u32(u32::from(ev.tier))
            .u64(ev.seq)
            .u32(u32::from(ev.rare));
    }

    w.u32(sys.queued_opened.len() as u32);
    for ev in &sys.queued_opened {
        w.u64(ev.player)
            .u32(u32::from(ev.tier))
            .u64(ev.seq)
            .u32(ev.items.len() as u32);
        for (item, cnt) in &ev.items {
            w.str(item).u32(*cnt);
        }
    }

    w.u32(sys.queued_trophies.len() as u32);
    for ev in &sys.queued_trophies {
        w.str(&ev.id).u64(ev.player).u32(ev.day);
    }
    sys.write_guidance(&mut w);
    crate::later_codec::write(&sys.later, &mut w);
    w.finish()
}

pub(crate) fn restore_state(
    expected_version: u32,
    version: u32,
    bytes: &[u8],
) -> Result<EconomySystem, String> {
    if version != expected_version {
        return Err(format!("不支持的经济系统版本 {version}"));
    }
    let exchange = Exchange::from_json(EXCHANGE_JSON).map_err(|e| e.to_string())?;
    let mut r = Reader::new(bytes);
    let now_ms = r.u64()?;
    let day = r.u32()?;
    let issuer = Issuer::decode(r.bytes()?).map_err(|e| e.to_string())?;
    let trophies = Trophies::decode(r.bytes()?).map_err(|e| e.to_string())?;
    let total_bought = r.u64()?;
    let total_bags_issued = r.u64()?;
    let total_bags_opened = r.u64()?;
    let dirty_flag = r.u32()?;
    if dirty_flag > 1 {
        return Err("经济存档脏标记非法".into());
    }

    let aw_len = r.u32()? as usize;
    let mut awarded_ids = Vec::with_capacity(aw_len.min(256));
    for _ in 0..aw_len {
        let id = r.str()?.to_string();
        if trophies.award(&id).is_none() {
            return Err(format!("奖杯存档记录与账本不一致：{id}"));
        }
        awarded_ids.push(id);
    }

    let a_len = r.u32()? as usize;
    let mut accounts = BTreeMap::new();
    for _ in 0..a_len {
        let player = r.u64()?;
        let acc = Account::decode(r.bytes()?).map_err(|e| e.to_string())?;
        let stage = u8::try_from(r.u32()?).map_err(|_| "阶段存档溢出")?;
        accounts.insert(player, (acc, stage));
    }

    let b_len = r.u32()? as usize;
    let mut queued_bought = Vec::with_capacity(b_len.min(128));
    for _ in 0..b_len {
        queued_bought.push(ExchangeBought {
            player: r.u64()?,
            entry_id: r.str()?.to_string(),
            item: r.str()?.to_string(),
            count: r.u32()?,
        });
    }

    let i_len = r.u32()? as usize;
    let mut queued_issued = Vec::with_capacity(i_len.min(128));
    for _ in 0..i_len {
        let player = r.u64()?;
        let tier = u8::try_from(r.u32()?).map_err(|_| "奖励袋等级溢出")?;
        let seq = r.u64()?;
        let rflag = r.u32()?;
        if rflag > 1 {
            return Err("奖励袋稀有标志非法".into());
        }
        queued_issued.push(BagIssued {
            player,
            tier,
            seq,
            rare: rflag == 1,
        });
    }

    let o_len = r.u32()? as usize;
    let mut queued_opened = Vec::with_capacity(o_len.min(128));
    for _ in 0..o_len {
        let player = r.u64()?;
        let tier = u8::try_from(r.u32()?).map_err(|_| "奖励袋等级溢出")?;
        let seq = r.u64()?;
        let n = r.u32()? as usize;
        let mut items = Vec::with_capacity(n.min(64));
        for _ in 0..n {
            items.push((r.str()?.to_string(), r.u32()?));
        }
        queued_opened.push(BagOpened {
            player,
            tier,
            seq,
            items,
        });
    }

    let t_len = r.u32()? as usize;
    let mut queued_trophies = Vec::with_capacity(t_len.min(128));
    for _ in 0..t_len {
        queued_trophies.push(TrophyAwarded {
            id: r.str()?.to_string(),
            player: r.u64()?,
            day: r.u32()?,
        });
    }
    let (book, pockets) = crate::persist::read_guidance(&mut r, &issuer)?;
    let later = crate::later_codec::read(&mut r)?;
    if !r.is_empty() {
        return Err("经济存档存在多余字节".into());
    }

    Ok(EconomySystem {
        book,
        pockets,
        now_ms,
        day,
        exchange,
        issuer,
        trophies,
        accounts,
        total_bought,
        total_bags_issued,
        total_bags_opened,
        awarded_ids,
        later,
        dirty: dirty_flag == 1,
        queued_bought,
        queued_issued,
        queued_opened,
        queued_trophies,
    })
}
