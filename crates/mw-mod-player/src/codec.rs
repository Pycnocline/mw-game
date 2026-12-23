//! 玩家状态的二进制编码，存档域 `base:player` 版本 1。物品一律写稳定键名。

use crate::core::Entry;
use crate::rec::{from_rec, read_opt, to_rec, write_opt};
use crate::stage::{read_pose, read_respawn, write_pose, write_respawn};
use crate::{Mode, PlayerCore, PlayersState};
use mw_items::{Cursor, Inventory, ItemRegistry, PlayerInv, PlayerProgress};
use mw_runtime::{Reader, Writer};
use std::collections::BTreeMap;
use std::sync::Arc;

const MAX_SLOTS: usize = 1024;
const MAX_PLAYERS: usize = 1 << 20;
const PROGRESS_TAIL_TAG: &str = "MWPG";

fn write_inv(w: &mut Writer, reg: &ItemRegistry, inv: &Inventory) {
    w.u32(inv.len() as u32);
    for s in inv.slots() {
        write_opt(w, s.map(|s| to_rec(reg, s)).as_ref());
    }
}

fn read_stack(
    r: &mut Reader<'_>,
    reg: &ItemRegistry,
) -> Result<Option<mw_items::ItemStack>, String> {
    match read_opt(r)? {
        None => Ok(None),
        Some(rec) => from_rec(reg, &rec)
            .map(Some)
            .ok_or_else(|| format!("未登记的物品 {}", rec.key)),
    }
}

fn read_inv(r: &mut Reader<'_>, reg: &ItemRegistry) -> Result<Inventory, String> {
    let n = r.u32()? as usize;
    if n > MAX_SLOTS {
        return Err("背包格数超限".into());
    }
    let mut inv = Inventory::new(n);
    for i in 0..n {
        inv.set(i, read_stack(r, reg)?);
    }
    Ok(inv)
}

fn write_player_inv(w: &mut Writer, reg: &ItemRegistry, p: &PlayerInv) {
    w.u32(p.selected as u32).u32(p.locked.len() as u32);
    for &i in &p.locked {
        w.u32(i as u32);
    }
    write_opt(w, p.cursor.0.map(|s| to_rec(reg, s)).as_ref());
    for inv in [
        &p.inv,
        &p.upgrades,
        &p.back,
        &p.pack,
        &p.off,
        &p.trinkets,
        &p.armor,
    ] {
        write_inv(w, reg, inv);
    }
}

fn read_player_inv(r: &mut Reader<'_>, reg: &ItemRegistry) -> Result<PlayerInv, String> {
    let selected = r.u32()? as usize;
    let nl = r.u32()? as usize;
    if selected >= mw_items::player::HOTBAR || nl > MAX_SLOTS {
        return Err("手持格或锁定格无效".into());
    }
    let mut locked = Vec::with_capacity(nl.min(64));
    for _ in 0..nl {
        locked.push(r.u32()? as usize);
    }
    let cursor = Cursor(read_stack(r, reg)?);
    let inv = read_inv(r, reg)?;
    if locked.iter().any(|&i| i >= inv.len()) {
        return Err("锁定格越界".into());
    }
    Ok(PlayerInv {
        inv,
        cursor,
        selected,
        locked,
        upgrades: read_inv(r, reg)?,
        back: read_inv(r, reg)?,
        pack: read_inv(r, reg)?,
        off: read_inv(r, reg)?,
        trinkets: read_inv(r, reg)?,
        armor: read_inv(r, reg)?,
        grid: Inventory::new(mw_items::player::GRID_SLOTS),
    })
}

/// 编码全体玩家，按玩家号升序，同一状态编码结果相同。
pub(crate) fn save_state(st: &PlayersState) -> Vec<u8> {
    let reg = st.registry();
    let mut w = Writer::new();
    w.u32(st.entries.len() as u32);
    for (id, e) in &st.entries {
        w.u64(*id)
            .u64(e.rev)
            .u64(e.updated_ms)
            .u8(e.core.mode.code());
        write_pose(&mut w, &e.core.pose);
        match &e.core.respawn {
            None => {
                w.u8(0);
            }
            Some(rp) => {
                w.u8(1);
                write_respawn(&mut w, rp);
            }
        }
        write_player_inv(&mut w, reg, &e.core.survival);
        write_player_inv(&mut w, reg, &e.core.creative);
    }
    let with_progress: Vec<_> = st
        .entries
        .iter()
        .filter(|(_, e)| !e.core.progress.is_default())
        .collect();
    if !with_progress.is_empty() {
        w.str(PROGRESS_TAIL_TAG).u32(with_progress.len() as u32);
        for (id, e) in with_progress {
            let p = e.core.progress;
            w.u64(*id)
                .u64(p.xp)
                .u64(p.total_xp_earned)
                .u64(p.ench_nonce);
        }
    }
    w.finish()
}

/// 解码并全体校验，任何错误都不产生部分状态。
pub(crate) fn restore_state(reg: Arc<ItemRegistry>, bytes: &[u8]) -> Result<PlayersState, String> {
    let mut r = Reader::new(bytes);
    let n = r.u32()? as usize;
    if n > MAX_PLAYERS {
        return Err("玩家数超限".into());
    }
    let mut entries = BTreeMap::new();
    for _ in 0..n {
        let id = r.u64()?;
        let (rev, updated_ms) = (r.u64()?, r.u64()?);
        let mode = Mode::from_code(r.u8()?).ok_or("模式码无效")?;
        let pose = read_pose(&mut r)?;
        let respawn = match r.u8()? {
            0 => None,
            1 => Some(read_respawn(&mut r)?),
            _ => return Err("重生点标记无效".into()),
        };
        let survival = read_player_inv(&mut r, &reg)?;
        let creative = read_player_inv(&mut r, &reg)?;
        let core = PlayerCore {
            mode,
            pose,
            respawn,
            survival,
            creative,
            progress: PlayerProgress::default(),
        };
        let entry = Entry {
            core,
            rev,
            updated_ms,
        };
        if entries.insert(id, entry).is_some() {
            return Err("玩家号重复".into());
        }
    }
    if !r.is_empty() {
        if r.str()? != PROGRESS_TAIL_TAG {
            return Err("玩家存档存在多余字节".into());
        }
        let count = r.u32()? as usize;
        if count > entries.len() {
            return Err("进度尾段玩家数超限".into());
        }
        let mut prev_id: Option<u64> = None;
        for _ in 0..count {
            let id = r.u64()?;
            if prev_id.is_some_and(|p| p >= id) {
                return Err("进度尾段玩家号未升序或重复".into());
            }
            prev_id = Some(id);
            let progress = PlayerProgress {
                xp: r.u64()?,
                total_xp_earned: r.u64()?,
                ench_nonce: r.u64()?,
            };
            let entry = entries
                .get_mut(&id)
                .ok_or_else(|| "进度尾段含未知玩家号".to_owned())?;
            entry.core.progress = progress;
        }
    }
    if !r.is_empty() {
        return Err("玩家存档存在多余字节".into());
    }
    Ok(PlayersState {
        reg,
        entries,
        recipes: Default::default(),
    })
}
