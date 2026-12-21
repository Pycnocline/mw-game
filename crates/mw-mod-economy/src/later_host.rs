//! 受信宿主发起的后期命令：在线人数、任务门槛、队伍钱包入账、任务事件与提交观察台。
use crate::{later::INTERNAL_BASE, rules_later::later_tasks, EconomySystem};
use mw_economy::tools_quest_guidance_later::{LaterEvent, ObserveStation};

/// 是否由本模块处理的命令名。
pub(crate) fn is_op(op: &str) -> bool {
    matches!(
        op,
        "online" | "gate_set" | "team_credit" | "later_event" | "station_add" | "station_work"
    )
}

fn num<T: std::str::FromStr>(s: Option<&&str>, name: &str) -> Result<T, String> {
    s.and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("参数 {name} 缺失或非法"))
}

pub(crate) fn exec(sys: &mut EconomySystem, who: u64, args: &[&str]) -> Result<Vec<u8>, String> {
    if who != 0 {
        return Err("该命令只能由宿主发起".into());
    }
    sys.dirty = true;
    let tasks = later_tasks();
    match args {
        ["online", n] => {
            sys.later.online = num(Some(n), "online")?;
            Ok(Vec::new())
        }
        ["gate_set", entry, quests @ ..] => {
            if !sys.exchange.entries.iter().any(|e| e.id == *entry) {
                return Err("没有该兑换条目".into());
            }
            if quests.is_empty() {
                sys.later.gates.remove(*entry);
            } else {
                let ids = quests.iter().map(|q| q.to_string()).collect();
                sys.later.gates.insert(entry.to_string(), ids);
            }
            Ok(Vec::new())
        }
        ["team_credit", n] => {
            let n: u64 = num(Some(n), "amount")?;
            sys.later.team_coins = sys.later.team_coins.checked_add(n).ok_or("队伍工分溢出")?;
            Ok(Vec::new())
        }
        ["later_event", id, player, kind, rest @ ..] => {
            let id: u64 = num(Some(id), "event_id")?;
            if id >= INTERNAL_BASE {
                return Err("事件号已保留".into());
            }
            let arg = rest.first().map(|s| s.to_string()).ok_or("缺少事件对象");
            let ev = match *kind {
                "kill" => LaterEvent::Killed(arg?),
                "break" => LaterEvent::Broke(arg?),
                "tame" => LaterEvent::Tamed(arg?),
                "use" => LaterEvent::Used(arg?),
                _ => return Err("未知后期事件".into()),
            };
            let n = sys
                .later
                .board
                .apply(tasks, id, num(Some(player), "player")?, &ev);
            Ok((n.len() as u32).to_le_bytes().to_vec())
        }
        ["station_add", sid, machine] => {
            if sys.later.stations.contains_key(*sid) {
                return Err("观察台已存在".into());
            }
            sys.later
                .stations
                .insert(sid.to_string(), (machine.to_string(), false));
            Ok(Vec::new())
        }
        ["station_work", sid, machine, player] => {
            let player = num(Some(player), "player")?;
            let (target, seen) = sys.later.stations.get_mut(*sid).ok_or("没有该观察台")?;
            let mut st = ObserveStation::new(target);
            if *seen {
                st.on_machine_work(target);
            }
            let first = st.on_machine_work(machine);
            *seen |= first;
            if first {
                // 观察台的首次观察按“使用机器”事件记入任务账本。
                let ev = LaterEvent::Used(machine.to_string());
                let id = sys.later.next_id()?;
                sys.later.board.apply(tasks, id, player, &ev);
            }
            Ok(u32::from(first).to_le_bytes().to_vec())
        }
        _ => Err("宿主后期命令格式无效".into()),
    }
}
