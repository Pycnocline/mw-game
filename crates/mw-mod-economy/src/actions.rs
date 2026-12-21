//! 团队任务观察与个人发奖。旧命令和新命令共用同一签发、开袋和购买路径。
use crate::{commands, rules::quests, EconomySystem, TrophyAwarded, CHALLENGE};
use mw_economy::{Award, Event, Help, Nav, PageMeta, Reward};
use mw_runtime::{sites::parse, Writer};
use std::collections::{BTreeMap, BTreeSet};
/// 个人任务奖励和兑换后的收件仓。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerView {
    /// 可用工分。
    pub coins: u64,
    /// 当天兑换次数。
    pub bought: BTreeMap<String, u32>,
    /// 兑换和开袋发放的物品。
    pub inbox: BTreeMap<String, u32>,
    /// 未开袋的档位和序号。
    pub bags: BTreeSet<(u8, u64)>,
    /// 当前引导入口。
    pub help: Help,
}
#[derive(Clone, Default)]
pub(super) struct Pocket {
    pub inbox: BTreeMap<String, u32>,
    pub bags: BTreeSet<(u8, u64)>,
    pub nav: Nav,
}
impl Pocket {
    pub fn credit(&mut self, key: String, n: u32) -> Result<(), String> {
        let have = self.inbox.entry(key).or_default();
        *have = have.checked_add(n).ok_or("收件仓满")?;
        Ok(())
    }
    fn help(&self) -> Help {
        // 规则库的导航仅提供入栈和回退，使用副本读取栈顶。
        let mut stack = self.nav.clone();
        stack.open(Help::Quest(String::new()));
        stack.back().unwrap_or(Help::None)
    }
}
// 用固定签发键避免与外部提交的普通事件号碰撞。
pub(super) fn reserved(key: &str) -> Result<bool, String> {
    Ok(parse::<u64>(key)? >= crate::later::INTERNAL_BASE)
}
impl EconomySystem {
    pub(super) fn goals(&self) -> BTreeMap<String, (u32, Option<u64>, bool)> {
        let mut book = self.book.clone();
        quests()
            .iter()
            .map(|q| {
                let id = &q.id;
                let claimed = matches!(
                    book.claim(quests(), id),
                    Err(mw_economy::ClaimError::AlreadyClaimed)
                );
                (
                    id.clone(),
                    (self.book.progress(id), self.book.team_done(id), claimed),
                )
            })
            .collect()
    }
    pub(super) fn later_goals(&self) -> BTreeMap<String, (u32, Option<u64>)> {
        let b = &self.later.board;
        crate::rules_later::later_tasks()
            .iter()
            .map(|t| (t.id.clone(), (b.progress(&t.id), b.done_by(&t.id))))
            .collect()
    }
    pub(super) fn player_views(&self) -> BTreeMap<u64, PlayerView> {
        self.accounts
            .keys()
            .chain(self.pockets.keys())
            .copied()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(|id| {
                let p = self.pockets.get(&id).cloned().unwrap_or_default();
                let acc = self.accounts.get(&id).map(|(acc, _)| acc);
                let bought = self
                    .exchange
                    .entries
                    .iter()
                    .map(|e| (e.id.clone(), acc.map_or(0, |a| a.bought(&e.id, self.day))))
                    .collect();
                (
                    id,
                    PlayerView {
                        coins: acc.map_or(0, |a| a.coins),
                        bought,
                        help: p.help(),
                        inbox: p.inbox,
                        bags: p.bags,
                    },
                )
            })
            .collect()
    }
    fn award(&mut self, award: Award) {
        self.awarded_ids.push(award.id.clone());
        self.queued_trophies.push(TrophyAwarded {
            id: award.id,
            player: award.player,
            day: award.day,
        });
    }
    fn observe(&mut self, id: u64, who: u64, args: &[&str]) -> Result<(), String> {
        if who == 0 {
            return Err("缺少任务贡献者".into());
        }
        let event = match args {
            ["place", k] => Event::Placed(k.to_string()),
            ["obtain", k] => Event::Obtained(k.to_string()),
            ["deliver", k, n] => Event::Delivered {
                item: k.to_string(),
                qty: parse(n)?,
            },
            ["form", k] => Event::Formed(k.to_string()),
            ["cancel"] => Event::OrderCancelled,
            _ => return Err("未知任务观察".into()),
        };
        for goal in self.book.apply(quests(), id, who, &event) {
            if goal == "crusher" {
                if let Some(a) =
                    self.trophies
                        .milestone("base:trophy_first_crusher", id, self.day, who)
                {
                    self.award(a);
                }
            }
        }
        Ok(())
    }
    fn core(&mut self, text: String) -> Result<Vec<u8>, String> {
        commands::exec_cmd(self, self.now_ms, text.as_bytes())
    }
    pub(super) fn action(&mut self, who: u64, args: &[&str]) -> Result<Vec<u8>, String> {
        self.dirty = true;
        if who == 0 {
            match args {
                ["observe", id, player, rest @ ..] => {
                    self.observe(parse(id)?, parse(player)?, rest)?
                }
                ["energy", phase, n] => {
                    self.trophies.on_energy(parse(phase)?, parse(n)?);
                }
                ["finish", phase, player] => {
                    for award in self
                        .trophies
                        .finish_phase(parse(phase)?, self.day, parse(player)?)
                    {
                        self.award(award);
                    }
                }
                _ => return Err("观察命令格式无效".into()),
            }
            return Ok(vec![]);
        }
        let stage = if self.book.team_done("crusher").is_some() {
            2
        } else {
            1
        };
        let p = self.pockets.entry(who).or_default();
        match args {
            ["enroll"] => {
                if !self.trophies.enroll(CHALLENGE, stage) {
                    return Err("无法报名节能挑战".into());
                }
            }
            ["claim", goal] => {
                let reward = self
                    .book
                    .claim(quests(), goal)
                    .map_err(|e| format!("{e:?}"))?;
                let (a, s) = self.accounts.entry(who).or_default();
                *s = stage.max(*s);
                match reward {
                    Reward::Coins(n) => {
                        a.coins = a.coins.checked_add(n.into()).ok_or("工分溢出")?
                    }
                    Reward::Items(items) => {
                        for (k, n) in items {
                            p.credit(k, n)?;
                        }
                    }
                    Reward::Bag(tier) => {
                        let event = match *goal {
                            "torch" => u64::MAX,
                            "assembly" => u64::MAX - 1,
                            _ => return Err("未知奖励袋任务".into()),
                        };
                        let before = self.total_bags_issued;
                        let result = self.core(format!("bag_issue {event} {who} {tier}"))?;
                        if self.total_bags_issued == before {
                            return Err("签发键冲突".into());
                        }
                        return Ok(result);
                    }
                }
            }
            ["open", tier, seq] => return self.core(format!("bag_open {who} {tier} {seq} 1")),
            ["buy", key, n] => return self.core(format!("buy {who} {key} {n}")),
            ["take", key, n] => {
                let n = parse::<u32>(n)?;
                let have = p.inbox.get_mut(*key).ok_or("收件仓没有该物品")?;
                if n == 0 || *have < n {
                    return Err("提取数量无效".into());
                }
                *have -= n;
                if *have == 0 {
                    p.inbox.remove(*key);
                }
                return Ok(Writer::new().str(key).u32(n).finish());
            }
            ["help", key] => {
                let page = PageMeta {
                    id: "base:guide_crusher".into(),
                    title: "首次破碎".into(),
                    items: vec!["base:crusher".into()],
                    mechanisms: vec![],
                };
                let h = mw_economy::help_for(key, &[page], &|k| k == "wire", quests());
                if h == Help::None {
                    return Err("没有该物品的引导".into());
                }
                p.nav.open(h);
            }
            ["back"] => {
                p.nav.back();
            }
            _ => return Err("指令无效或不允许玩家直接写入任务事件".into()),
        }
        Ok(vec![])
    }
}
