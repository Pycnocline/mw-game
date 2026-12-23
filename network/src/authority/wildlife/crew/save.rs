//! 工程任务的存取。存还没做的格子，不存单位位置，读档后从工程仓重新出发。
//!
//! 崩溃后地形和工程仓由交接日志补到存档点之后，任务仍是存档那一刻的：
//! 已经挖掉或填好的格子会被跳过，不会重复进料或扣料。

use super::{build::Build, CrewHost, Work};
use anyhow::Result;
use mw_crew::{Task, MAX_TASKS};
use mw_runtime::{Reader, StateStore, Writer};
use mw_session::PlayerId;
use std::collections::BTreeMap;

/// 存储域名：`u32 队数`＋各队 `u64 玩家、工程仓坐标、u8 创造、材料方块名、u32 格数、各格坐标与挖填、
/// 搭建用的工程仓坐标、mw-construct 队列字节`，没有搭建时字节为空。
pub(in crate::authority::wildlife) const CREWS_DOMAIN: &str = "authority_crews";

impl CrewHost {
    /// 读不出就从空开始，不拒绝开服。
    pub(in crate::authority::wildlife) fn open(store: &mut dyn StateStore) -> Result<Self> {
        let works = match store.read_state(CREWS_DOMAIN)?.as_deref().map(decode) {
            Some(Ok(works)) => works,
            Some(Err(e)) => {
                eprintln!("存档里的工程任务读不出，已跳过：{e}");
                BTreeMap::new()
            }
            None => BTreeMap::new(),
        };
        Ok(Self {
            works,
            ..Self::default()
        })
    }

    pub(in crate::authority::wildlife) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        let mut w = Writer::new();
        w.u32(self.works.len() as u32);
        for (player, work) in &self.works {
            let tasks = work.crew.pending();
            w.u64(player.0);
            cell(&mut w, work.crew.home().unwrap_or_default());
            w.u8(u8::from(work.creative));
            w.bytes(work.material.as_deref().unwrap_or_default().as_bytes());
            w.u32(tasks.len() as u32);
            for task in tasks {
                cell(&mut w, task.pos);
                w.u8(u8::from(task.fill));
            }
            let build = work.build.as_ref().map(|b| (b.depot, Build::encode(b)));
            let (depot, queue) = build.or_else(|| work.saved.clone()).unwrap_or_default();
            cell(&mut w, depot);
            w.bytes(&queue);
        }
        store.write_state(CREWS_DOMAIN, &w.finish())?;
        Ok(())
    }
}

fn cell(w: &mut Writer, pos: [i32; 3]) {
    for v in pos {
        w.i32(v);
    }
}

fn decode(bytes: &[u8]) -> Result<BTreeMap<PlayerId, Work>, String> {
    let mut r = Reader::new(bytes);
    let mut out = BTreeMap::new();
    for _ in 0..r.u32()? {
        let player = PlayerId(r.u64()?);
        let home = [r.i32()?, r.i32()?, r.i32()?];
        let creative = r.u8()? != 0;
        let name = String::from_utf8(r.bytes()?.to_vec()).map_err(|e| e.to_string())?;
        let count = r.u32()? as usize;
        if count > MAX_TASKS {
            return Err("工程任务太多".into());
        }
        let mut tasks = Vec::new();
        for _ in 0..count {
            let pos = [r.i32()?, r.i32()?, r.i32()?];
            let fill = r.u8()? != 0;
            tasks.push(Task { pos, fill });
        }
        let depot = [r.i32()?, r.i32()?, r.i32()?];
        let saved = Some((depot, r.bytes()?.to_vec())).filter(|(_, q)| !q.is_empty());
        // 只剩返航的队伍不用再派。
        if tasks.is_empty() && saved.is_none() {
            continue;
        }
        let mut work = Work {
            material: Some(name).filter(|n| !n.is_empty()),
            creative,
            saved,
            ..Work::default()
        };
        if !tasks.is_empty() {
            work.crew.order(home, tasks);
        }
        out.insert(player, work);
    }
    if !r.is_empty() {
        return Err("工程存档存在多余字节".into());
    }
    Ok(out)
}
