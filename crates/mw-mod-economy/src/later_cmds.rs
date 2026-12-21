//! 后期规则的命令：钱包、收藏、搜索、后期任务领取与提交、奖励袋强化与预览。
use crate::{commands, rules_later::later_tasks, EconomySystem};
use mw_economy::tools_coin_exchange_later::{SortBy, WalletKind};
use mw_economy::tools_quest_guidance_later::{LaterClaimError, Payout};
use mw_economy::tools_reward_bags_later::{preview, BAG_TIERS, BOOST_BASE_TIER};
use mw_economy::{BagId, Reward};
use mw_runtime::Writer;

/// 是否由本模块处理的命令名。
pub(crate) fn is_op(op: &str) -> bool {
    matches!(
        op,
        "wallet_toggle"
            | "wallet_deposit"
            | "fav"
            | "layout"
            | "search"
            | "later_claim"
            | "later_claim_all"
            | "later_confirm"
            | "fluid_submit"
            | "bag_boost"
            | "bag_preview"
    )
}

fn num<T: std::str::FromStr>(s: Option<&&str>, name: &str) -> Result<T, String> {
    s.and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("参数 {name} 缺失或非法"))
}

fn kind(s: Option<&&str>) -> Result<WalletKind, String> {
    match s.copied() {
        Some("personal") => Ok(WalletKind::Personal),
        Some("team") => Ok(WalletKind::Team),
        _ => Err("钱包只能是 personal 或 team".into()),
    }
}

/// 发放一份后期奖励：工分入个人账户，物品入收件仓，奖励袋走既有签发，配方记入解锁表。
pub(crate) fn pay(sys: &mut EconomySystem, who: u64, p: Payout) -> Result<(), String> {
    match p {
        Payout::Plain(Reward::Coins(n)) => {
            let (acc, _) = sys.accounts.entry(who).or_default();
            acc.coins = acc.coins.checked_add(n.into()).ok_or("工分溢出")?;
        }
        Payout::Plain(Reward::Items(v)) | Payout::Items(v) => {
            let pocket = sys.pockets.entry(who).or_default();
            for (k, n) in v {
                pocket.credit(k, n)?;
            }
        }
        Payout::Plain(Reward::Bag(tier)) => {
            let id = sys.later.next_id()?;
            commands::exec_cmd(
                sys,
                sys.now_ms,
                format!("bag_issue {id} {who} {tier}").as_bytes(),
            )?;
        }
        Payout::Unlock(r) => {
            sys.later.unlocked.insert(r);
        }
    }
    Ok(())
}

fn claim_err(e: LaterClaimError) -> String {
    format!("领取失败：{e:?}")
}

pub(crate) fn exec(sys: &mut EconomySystem, who: u64, args: &[&str]) -> Result<Vec<u8>, String> {
    if who == 0 {
        return Err("该命令只能由玩家发起".into());
    }
    sys.dirty = true;
    let tasks = later_tasks();
    match args {
        ["wallet_toggle"] => {
            let team = !sys.later.team_selected.remove(&who);
            if team {
                sys.later.team_selected.insert(who);
            }
            Ok(u32::from(team).to_le_bytes().to_vec())
        }
        ["wallet_deposit", from, to, n] => {
            let (from, to) = (kind(Some(from))?, kind(Some(to))?);
            let acc = &mut sys.accounts.entry(who).or_default().0;
            let mut w = mw_economy::tools_coin_exchange_later::Wallets::new(
                acc.coins,
                sys.later.team_coins,
            );
            w.deposit(from, to, num(Some(n), "amount")?)
                .map_err(|e| format!("存币失败：{e:?}"))?;
            acc.coins = w.personal;
            sys.later.team_coins = w.team;
            Ok(Vec::new())
        }
        ["fav", entry] => {
            if !sys.exchange.entries.iter().any(|e| e.id == *entry) {
                return Err("没有该兑换条目".into());
            }
            let on = sys
                .later
                .prefs
                .entry(who)
                .or_default()
                .toggle_favorite(entry);
            Ok(u32::from(on).to_le_bytes().to_vec())
        }
        ["layout"] => {
            let l = sys.later.prefs.entry(who).or_default().toggle_layout();
            Ok(
                u32::from(l == mw_economy::tools_coin_exchange_later::Layout::Tiles)
                    .to_le_bytes()
                    .to_vec(),
            )
        }
        ["search", sort, rest @ ..] => {
            let sort = match *sort {
                "name" => SortBy::Name,
                "asc" => SortBy::PriceAsc,
                "desc" => SortBy::PriceDesc,
                _ => return Err("排序只能是 name、asc 或 desc".into()),
            };
            let hits = sys
                .later
                .search(&sys.exchange, &sys.book, who, sort, &rest.join(" "));
            let mut w = Writer::new();
            w.u32(hits.len() as u32);
            hits.iter().for_each(|h| {
                w.str(h);
            });
            Ok(w.finish())
        }
        ["later_claim", id, rest @ ..] => {
            let choice = rest.first().map(|c| num(Some(c), "choice")).transpose()?;
            let p = sys
                .later
                .board
                .claim(tasks, id, who, choice)
                .map_err(claim_err)?;
            pay(sys, who, p)?;
            Ok(Vec::new())
        }
        ["later_claim_all"] => {
            let out = sys.later.board.claim_all(tasks, who);
            let (paid, choose) = (out.paid.len() as u32, out.needs_choice.len() as u32);
            for (_, p) in out.paid {
                pay(sys, who, p)?;
            }
            Ok(Writer::new().u32(paid).u32(choose).finish())
        }
        ["later_confirm"] => {
            let id = sys.later.next_id()?;
            let ev = mw_economy::tools_quest_guidance_later::LaterEvent::Confirmed;
            let n = sys.later.board.apply(tasks, id, who, &ev).len() as u32;
            Ok(n.to_le_bytes().to_vec())
        }
        ["fluid_submit", task, fluid, amount] => {
            let id = sys.later.next_id()?;
            let s = sys.later.board.submit_fluid(
                tasks,
                id,
                who,
                task,
                fluid,
                num(Some(amount), "amount")?,
            );
            Ok(Writer::new()
                .u32(s.taken)
                .u32(s.returned)
                .u32(u32::from(s.complete))
                .finish())
        }
        ["bag_boost", seq] => {
            let id = BagId {
                player: who,
                tier: BOOST_BASE_TIER,
                seq: num(Some(seq), "seq")?,
            };
            if !sys
                .pockets
                .get(&who)
                .is_some_and(|p| p.bags.contains(&(id.tier, id.seq)))
            {
                return Err("没有该未开启的一级奖励袋".into());
            }
            let mut ledger = sys.later.ledger();
            ledger.boost(id).map_err(|e| format!("强化失败：{e:?}"))?;
            sys.later.boosted.insert(id);
            Ok(Vec::new())
        }
        ["bag_preview", tier, boosted] => {
            let tier: u8 = num(Some(tier), "tier")?;
            let table = BAG_TIERS
                .contains(&tier)
                .then(|| sys.issuer.table(tier))
                .flatten()
                .ok_or("没有该等级的掉落表")?;
            let p = preview(
                table,
                num::<u8>(Some(boosted), "boosted")? == 1,
                &sys.issuer,
                who,
            );
            let mut w = Writer::new();
            for g in &p.groups {
                w.u32(g.weight).u32(g.min_count).u32(g.max_count);
            }
            Ok(w.u32(p.pity_distance).u32(p.pity_cycle).finish())
        }
        _ => Err("后期命令格式无效".into()),
    }
}
