//! 多个域核对结果的合并：守恒、读写集冲突、预期修订。

use mw_runtime::action::{Checked, Domain, Ledger, Pin, Place, Reason, Reject, ResKey, Scope};
use std::collections::{BTreeMap, BTreeSet};

use crate::OpSpec;

/// 宿主给出的当前状态查询，合并时用来核对修订、现有量与容量。
pub trait Lookup {
    /// 作用域当前修订；未知作用域返回 `None`，按 `Missing` 拒绝。
    fn revision(&self, scope: &Scope) -> Option<u64>;
    /// 某处某物品的现有量；`None` 表示宿主不核对。
    fn stock(&self, _place: &Place, _key: &ResKey) -> Option<i64> {
        None
    }
    /// 某处还能放入多少；`None` 表示宿主不核对。
    fn room(&self, _place: &Place, _key: &ResKey) -> Option<i64> {
        None
    }
}

/// 一个域的核对摘要：脱离计划类型，只留合并要用的部分。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    /// 域名。
    pub domain: &'static str,
    /// 读到的修订。
    pub reads: Vec<Pin>,
    /// 将写入的修订。
    pub writes: Vec<Pin>,
    /// 本域参与的账。
    pub ledger: Ledger,
}

impl Part {
    /// 从域的核对结果取摘要。
    pub fn of<D: Domain>(checked: &Checked<D::Plan>) -> Self {
        Self {
            domain: D::ID,
            reads: checked.reads.clone(),
            writes: checked.writes.clone(),
            ledger: checked.ledger.clone(),
        }
    }
}

/// 合并后的结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Merged {
    /// 合并后的账。
    pub ledger: Ledger,
    /// 读写涉及的全部修订，按作用域升序、去重。
    pub pins: Vec<Pin>,
    /// 被写入的作用域，升序、去重。
    pub touched: Vec<Scope>,
}

/// 合并各域核对结果。任一项失败即返回拒绝，不进入应用阶段。
///
/// 顺序：读写集冲突 → 修订（域给出的与请求预期的）→ 白名单与守恒 → 现有量与容量。
pub fn merge<L: Lookup + ?Sized>(
    spec: &OpSpec,
    parts: Vec<Part>,
    expect: &[Pin],
    now: &L,
) -> Result<Merged, Reject> {
    merge_allowed(spec.allowed, parts, expect, now)
}

/// 同 [`merge`]，直接给出白名单，供 [`crate::life`] 这类不走 [`OpSpec`] 的操作表使用。
pub fn merge_allowed<L: Lookup + ?Sized>(
    allowed: &[Reason],
    parts: Vec<Part>,
    expect: &[Pin],
    now: &L,
) -> Result<Merged, Reject> {
    let mut writers: BTreeMap<Scope, &'static str> = BTreeMap::new();
    for part in &parts {
        for pin in &part.writes {
            match writers.insert(pin.scope, part.domain) {
                Some(other) if other != part.domain => return Err(Reject::Conflict),
                _ => {}
            }
        }
    }
    let mut pins = BTreeSet::new();
    for part in &parts {
        pins.extend(part.reads.iter().chain(&part.writes).copied());
    }
    for pin in pins.iter().chain(expect) {
        let actual = now.revision(&pin.scope).ok_or(Reject::Missing)?;
        if actual != pin.rev {
            return Err(Reject::Stale {
                scope: pin.scope,
                expected: pin.rev,
                actual,
            });
        }
    }
    let ledger = Ledger::merged(parts.into_iter().map(|p| p.ledger));
    ledger.check_conservation(allowed)?;
    check_limits(&ledger, now)?;
    Ok(Merged {
        ledger,
        pins: pins.into_iter().collect(),
        touched: writers.into_keys().collect(),
    })
}

fn check_limits<L: Lookup + ?Sized>(ledger: &Ledger, now: &L) -> Result<(), Reject> {
    let mut net: BTreeMap<(Place, ResKey), i128> = BTreeMap::new();
    for (key, place, delta) in &ledger.0 {
        if matches!(place, Place::Mint(_) | Place::Burn(_)) {
            continue;
        }
        *net.entry((*place, ResKey::new(key.item.clone(), key.data.clone())))
            .or_default() += i128::from(*delta);
    }
    for ((place, key), sum) in net {
        if sum < 0 {
            if let Some(have) = now.stock(&place, &key) {
                if -sum > i128::from(have) {
                    return Err(Reject::Invalid("扣减超过现有量"));
                }
            }
        } else if let Some(room) = now.room(&place, &key) {
            if sum > i128::from(room) {
                let short = u32::try_from(sum - i128::from(room)).unwrap_or(u32::MAX);
                return Err(Reject::NoSpace { key, short });
            }
        }
    }
    Ok(())
}
