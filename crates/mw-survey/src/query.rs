//! 只对本次已授权快照生成展示结果，不持有上次查询缓存。
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Need {
    pub kind: String,
    pub hardness: u8,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub kind: String,
    pub hardness: u8,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Running,
    Idle,
    Paused(String),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    pub name: String,
    pub need: Option<Need>,
    pub status: Option<Status>,
    pub progress_ms: Option<u64>,
    pub eta_ms: Option<u64>,
    pub viewer_may_see_detail: bool,
}

pub fn look_lines(l: &Look, held: &Held, sneaking: bool) -> Vec<String> {
    let mut lines = vec![l.name.clone()];
    if !l.viewer_may_see_detail {
        return lines;
    }
    if let Some(need) = &l.need {
        lines.push(if held.kind != need.kind || held.hardness < need.hardness {
            format!("需要硬度 {}，当前工具无法挖下", need.hardness)
        } else {
            format!("挖掘：{}，硬度 {}", need.kind, need.hardness)
        });
    }
    if let Some(status) = &l.status {
        lines.push(match status {
            Status::Running => "运行中".to_owned(),
            Status::Idle => "空闲".to_owned(),
            Status::Paused(reason) => format!("暂停：{reason}"),
        });
    }
    if sneaking {
        if let Some(progress) = l.progress_ms {
            lines.push(format!("进度 {progress} 毫秒"));
        }
        if let Some(eta) = l.eta_ms {
            lines.push(format!("预计完成 {eta} 毫秒"));
        } else if l.status.is_some() || l.progress_ms.is_some() {
            lines.push("交期未知".to_owned());
        }
    }
    lines
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub pos: [i64; 3],
    pub count: u32,
    pub allowed: bool,
    pub network: bool,
    pub pickup_ok: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub total: u32,
    pub nearest: Option<[i64; 3]>,
    pub highlight: Vec<[i64; 3]>,
    pub expires_in_ms: u64,
}

// 三个 u64 差值的平方和最多 130 位。先比进位，再比低 128 位。
fn distance(a: [i64; 3], b: [i64; 3]) -> (u8, u128) {
    let mut total = 0u128;
    let mut carry = 0;
    for (x, y) in a.into_iter().zip(b) {
        let d = u128::from(x.abs_diff(y));
        let (sum, overflow) = total.overflowing_add(d * d);
        total = sum;
        carry += u8::from(overflow);
    }
    (carry, total)
}

/// 网络库存由调用方先按权限去重汇总，可为同一网络追加 count=0 的取货终端。
/// 普通容器按各轴距离过滤。相同距离的最近目标按坐标字典序取首个。
pub fn find_item(player: [i64; 3], cands: &[Candidate]) -> Found {
    let mut total = 0u32;
    let mut found = BTreeSet::new();
    let mut terminals = BTreeSet::new();
    let mut has_network_stock = false;
    for c in cands.iter().filter(|c| c.allowed) {
        if c.network {
            has_network_stock |= c.count > 0;
            if c.pickup_ok {
                terminals.insert(c.pos);
            }
        } else {
            if c.count == 0
                || player
                    .into_iter()
                    .zip(c.pos)
                    .any(|(a, b)| a.abs_diff(b) > 16)
            {
                continue;
            }
            found.insert(c.pos);
        }
        total = total.saturating_add(c.count);
    }
    if has_network_stock {
        found.extend(terminals);
    }
    let nearest = found.iter().copied().min_by_key(|p| distance(player, *p));
    Found {
        total,
        nearest,
        highlight: found.into_iter().collect(),
        expires_in_ms: 5000,
    }
}
