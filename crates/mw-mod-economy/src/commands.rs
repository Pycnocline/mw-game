//! 经济、奖励袋与奖杯系统运行时命令解析与执行。

use crate::system::{BagIssued, BagOpened, EconomySystem, ExchangeBought, TrophyAwarded};
use mw_economy::{coin_reward, Account, BagId};

fn next_num<T: std::str::FromStr>(
    parts: &mut std::str::SplitAsciiWhitespace<'_>,
    name: &str,
) -> Result<T, String> {
    parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("参数 {name} 缺失或非法"))
}

fn ensure_end(parts: &mut std::str::SplitAsciiWhitespace<'_>) -> Result<(), String> {
    if parts.next().is_some() {
        return Err("命令包含多余参数".into());
    }
    Ok(())
}

pub(crate) fn exec_cmd(
    sys: &mut EconomySystem,
    now_ms: u64,
    payload: &[u8],
) -> Result<Vec<u8>, String> {
    let text = std::str::from_utf8(payload).map_err(|_| "经济命令须为 UTF-8")?;
    let mut parts = text.split_ascii_whitespace();
    let op = parts.next().ok_or("经济命令不能为空")?;
    sys.now_ms = sys.now_ms.max(now_ms);
    sys.day = sys.day.max((sys.now_ms / 1_200_000) as u32);
    match op {
        "reward" => {
            let player: u64 = next_num(&mut parts, "player")?;
            let star: u8 = next_num(&mut parts, "star")?;
            ensure_end(&mut parts)?;
            if star > 1 {
                return Err("加星标志仅支持 0 或 1".into());
            }
            let (acc, _) = sys
                .accounts
                .entry(player)
                .or_insert_with(|| (Account::default(), 0));
            acc.coins = acc.coins.saturating_add(u64::from(coin_reward(star == 1)));
            sys.dirty = true;
            Ok(acc.coins.to_le_bytes().to_vec())
        }
        "stage_set" => {
            let player: u64 = next_num(&mut parts, "player")?;
            let stage: u8 = next_num(&mut parts, "stage")?;
            ensure_end(&mut parts)?;
            let entry = sys
                .accounts
                .entry(player)
                .or_insert_with(|| (Account::default(), 0));
            entry.1 = stage;
            sys.dirty = true;
            Ok(Vec::new())
        }
        "day_set" => {
            let day: u32 = next_num(&mut parts, "day")?;
            ensure_end(&mut parts)?;
            if day < sys.day {
                return Err("游戏日不可回退".into());
            }
            sys.day = day;
            sys.dirty = true;
            Ok(Vec::new())
        }
        "buy" => {
            let player: u64 = next_num(&mut parts, "player")?;
            let entry_id = parts.next().ok_or("缺少兑换条目")?.to_string();
            let times: u32 = next_num(&mut parts, "times")?;
            ensure_end(&mut parts)?;
            if times == 0 {
                return Err("兑换次数必须大于 0".into());
            }
            let (acc, stage) = sys.accounts.get_mut(&player).ok_or("玩家尚未建账")?;
            let (item, count) = sys
                .exchange
                .buy(acc, &entry_id, times, *stage, sys.day)
                .map_err(|e| format!("兑换失败：{e:?}"))?;
            sys.pockets
                .entry(player)
                .or_default()
                .credit(item.clone(), count)?;
            sys.total_bought = sys.total_bought.saturating_add(u64::from(count));
            sys.dirty = true;
            sys.queued_bought.push(ExchangeBought {
                player,
                entry_id,
                item,
                count,
            });
            Ok(count.to_le_bytes().to_vec())
        }
        "bag_issue" => {
            let event_id: u64 = next_num(&mut parts, "event_id")?;
            let player: u64 = next_num(&mut parts, "player")?;
            let tier: u8 = next_num(&mut parts, "tier")?;
            ensure_end(&mut parts)?;
            let prev_seq = sys.issuer.progress(player, tier).1;
            let bag = sys
                .issuer
                .issue(event_id, player, tier)
                .map_err(|e| format!("发放奖励袋失败：{e:?}"))?;
            if bag.id.player != player || bag.id.tier != tier {
                return Err("同一签发事件对应不同玩家或档位".into());
            }
            let next_seq = sys.issuer.progress(player, tier).1;
            if next_seq > prev_seq {
                sys.pockets
                    .entry(player)
                    .or_default()
                    .bags
                    .insert((tier, bag.id.seq));
                sys.total_bags_issued =
                    sys.total_bags_issued.checked_add(1).ok_or("签发序号溢出")?;
                sys.dirty = true;
                sys.queued_issued.push(BagIssued {
                    player,
                    tier,
                    seq: bag.id.seq,
                    rare: bag.rare,
                });
            }
            Ok(bag.id.seq.to_le_bytes().to_vec())
        }
        "bag_open" => {
            let player: u64 = next_num(&mut parts, "player")?;
            let tier: u8 = next_num(&mut parts, "tier")?;
            let seq: u64 = next_num(&mut parts, "seq")?;
            let space_flag: u8 = next_num(&mut parts, "space_ok")?;
            ensure_end(&mut parts)?;
            if space_flag > 1 {
                return Err("空间标志仅支持 0 或 1".into());
            }
            let (receipt, fresh) = sys
                .issuer
                .open_once(BagId { player, tier, seq }, space_flag == 1)
                .map_err(|e| format!("开启奖励袋失败：{e:?}"))?;
            if fresh {
                let p = sys.pockets.entry(player).or_default();
                p.bags.remove(&(tier, seq));
                for (k, n) in &receipt.items {
                    p.credit(k.clone(), *n)?;
                }
                sys.total_bags_opened =
                    sys.total_bags_opened.checked_add(1).ok_or("开袋次数溢出")?;
                sys.dirty = true;
                sys.queued_opened.push(BagOpened {
                    player,
                    tier,
                    seq,
                    items: receipt.items,
                });
            }
            Ok(u32::from(fresh).to_le_bytes().to_vec())
        }
        "milestone" => {
            let trophy_id = parts.next().ok_or("缺少奖杯标识")?.to_string();
            let event_id: u64 = next_num(&mut parts, "event_id")?;
            let player: u64 = next_num(&mut parts, "player")?;
            ensure_end(&mut parts)?;
            let award = sys
                .trophies
                .milestone(&trophy_id, event_id, sys.day, player)
                .ok_or("该奖杯已颁发或归属限时挑战")?;
            sys.awarded_ids.push(award.id.clone());
            sys.dirty = true;
            sys.queued_trophies.push(TrophyAwarded {
                id: award.id,
                player: award.player,
                day: award.day,
            });
            Ok(Vec::new())
        }
        _ => Err(format!("未知经济命令：{op}")),
    }
}
