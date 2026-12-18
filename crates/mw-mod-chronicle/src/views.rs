//! 读者只看有权访问的基地和最近变更。宿主可补投已入账却尚未收到确认的消息。
use super::{Channel, ChronicleSnapshot, Delivery};
use mw_bridge::{parse_inbound, Parsed, Query};
use mw_runtime::valid_id;
use std::collections::{BTreeMap, BTreeSet};

type Stock = BTreeMap<String, u64>;

/// 经过权限过滤的基地年表摘要，隐去区块坐标和其他读者。
#[derive(Clone, PartialEq, Eq)]
pub struct BaseView {
    /// 基地编号。
    pub id: u32,
    /// 基地名称。
    pub name: String,
    /// 最新 32 条记录的游戏毫秒与方块名称，从新到旧。
    pub recent: Vec<(u64, String)>,
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Private {
    readers: BTreeSet<u64>,
    stock: Stock,
    view: BaseView,
    deliveries: Vec<Delivery>,
}

impl Private {
    pub(super) fn project(id: u32, ch: &Channel) -> Self {
        let recent = ch
            .history
            .recent(id, 32)
            .into_iter()
            .map(|r| (r.at_ms, ch.blocks[r.block as usize].clone()))
            .collect();
        Self {
            readers: ch.readers.clone(),
            stock: ch.stock.clone(),
            view: BaseView {
                id,
                name: ch.name.clone(),
                recent,
            },
            deliveries: ch
                .pending
                .iter()
                .map(|(&seq, p)| Delivery {
                    base: id,
                    seq,
                    attempt: p.attempt,
                    text: p.text.clone(),
                })
                .collect(),
        }
    }
}

impl std::fmt::Debug for ChronicleSnapshot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChronicleSnapshot")
            .field("bases", &self.bases)
            .finish_non_exhaustive()
    }
}

impl ChronicleSnapshot {
    /// 已验证身份可见的基地。服务端身份 0 没有外部查询权限。
    pub fn visible(&self, player: u64) -> impl Iterator<Item = &BaseView> {
        self.private
            .values()
            .filter(move |c| c.readers.contains(&player))
            .map(|c| &c.view)
    }

    /// 与模块内查询使用同一份命令白名单与授权检查。读取不推进时钟或修改修订号。
    pub fn query(&self, player: u64, text: &str) -> Result<String, String> {
        read_query(text, |name| {
            self.visible(player).find(|v| v.name == name).map(|v| {
                let diag = &self.bases[&v.id];
                (&self.private[&v.id].stock, diag.changes, diag.pending.len())
            })
        })
    }

    /// 提供给受信任的服务端投递器，供事件丢失或重启后对账，不提供给网页。
    pub fn pending_deliveries(&self) -> impl Iterator<Item = &Delivery> {
        self.private.values().flat_map(|ch| ch.deliveries.iter())
    }
}

pub(super) fn read_query<'a>(
    text: &str,
    authorized: impl FnOnce(&str) -> Option<(&'a Stock, usize, usize)>,
) -> Result<String, String> {
    let Parsed::Query(q) = parse_inbound(text) else {
        return Err("仅支持单行的只读查询".into());
    };
    let (name, item) = match q {
        Query::BaseStatus { base } => (base, None),
        Query::Stock { base, item } => (base, Some(item)),
    };
    let (stock, changes, pending) = authorized(&name).ok_or("无查询权限")?;
    match item {
        Some(k) if valid_id(&k) => Ok(stock.get(&k).copied().unwrap_or(0).to_string()),
        Some(_) => Err("物品必须使用稳定名称".into()),
        None => Ok(format!(
            "{name} 已保留 {changes} 条变更，{pending} 条投递待确认"
        )),
    }
}
