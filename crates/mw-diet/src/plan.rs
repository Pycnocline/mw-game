use crate::{Kitchen, Pos};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Need {
    pub items: Vec<(String, u32)>,
    pub processes: Vec<String>,
    pub water_micro: u32,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Short {
    Item { id: String, missing: u32 },
    Process(String),
    Water { missing_micro: u32 },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Src {
    Cabinet { pos: Pos, slot: usize },
    Player,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub takes: Vec<(Src, String, u32)>,
    pub water_micro: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Can,
    OneShort,
    Cannot,
}
pub fn classify(r: &Result<Plan, Vec<Short>>) -> Group {
    match r {
        Ok(_) => Group::Can,
        Err(v) if v.len() == 1 => Group::OneShort,
        _ => Group::Cannot,
    }
}

pub fn plan(k: &Kitchen, player: &BTreeMap<String, u32>, need: &Need) -> Result<Plan, Vec<Short>> {
    let mut wanted = BTreeMap::<&str, u64>::new();
    for (id, n) in &need.items {
        *wanted.entry(id).or_default() += u64::from(*n);
    }
    let mut takes = Vec::new();
    let mut cabinets = k
        .cabinets
        .iter()
        .filter(|c| !c.reserved)
        .collect::<Vec<_>>();
    cabinets.sort_by_key(|c| (c.dist, c.pos));
    for c in cabinets {
        for (slot, entry) in c.slots.iter().enumerate() {
            let Some((id, have)) = entry else { continue };
            let Some(remaining) = wanted.get_mut(id.as_str()) else {
                continue;
            };
            let n = (*remaining).min(u64::from(*have));
            if n > 0 {
                takes.push((Src::Cabinet { pos: c.pos, slot }, id.clone(), n as u32));
                *remaining -= n;
            }
        }
    }
    let mut short = Vec::new();
    for (id, n) in wanted {
        let taken = n.min(u64::from(player.get(id).copied().unwrap_or(0)));
        if taken > 0 {
            takes.push((Src::Player, id.to_owned(), taken as u32));
        }
        if taken < n {
            short.push(Short::Item {
                id: id.to_owned(),
                missing: (n - taken).min(u64::from(u32::MAX)) as u32,
            });
        }
    }
    let mut seen = BTreeSet::new();
    for id in &need.processes {
        if !k.processes.contains(id) && seen.insert(id) {
            short.push(Short::Process(id.clone()));
        }
    }
    if need.water_micro > k.water_micro {
        short.push(Short::Water {
            missing_micro: need.water_micro - k.water_micro,
        });
    }
    if !short.is_empty() {
        return Err(short);
    }
    Ok(Plan {
        takes,
        water_micro: need.water_micro,
    })
}

/// Validate the selected slots and total each deduction before committing.
/// A stale plan cannot leave a half-paid meal.
pub fn try_apply(k: &mut Kitchen, player: &mut BTreeMap<String, u32>, p: &Plan) -> bool {
    if p.water_micro > k.water_micro {
        return false;
    }
    let mut bins = BTreeMap::<(usize, usize), u32>::new();
    let mut bag = BTreeMap::<&str, u32>::new();
    for (src, id, n) in &p.takes {
        let (amount, have) = match *src {
            Src::Cabinet { pos, slot } => {
                let Some(i) = k.cabinets.iter().position(|c| c.pos == pos && !c.reserved) else {
                    return false;
                };
                let Some(Some((key, have))) = k.cabinets[i].slots.get(slot) else {
                    return false;
                };
                if key != id {
                    return false;
                }
                (bins.entry((i, slot)).or_default(), *have)
            }
            Src::Player => (
                bag.entry(id).or_default(),
                player.get(id).copied().unwrap_or(0),
            ),
        };
        if *n > have - *amount {
            return false;
        }
        *amount += n;
    }
    for ((i, slot), n) in bins {
        let entry = &mut k.cabinets[i].slots[slot];
        let count = &mut entry.as_mut().unwrap().1;
        *count -= n;
        if *count == 0 {
            *entry = None;
        }
    }
    for (id, n) in bag {
        if let Some(have) = player.get_mut(id) {
            *have -= n;
            if *have == 0 {
                player.remove(id);
            }
        }
    }
    k.water_micro -= p.water_micro;
    true
}

/// 按计划扣料，但不告诉调用方结果：计划过期或无效时什么都不扣，悄悄忽略。
/// 需要知道成没成就用 [`try_apply`]。
pub fn apply(k: &mut Kitchen, player: &mut BTreeMap<String, u32>, p: &Plan) {
    try_apply(k, player, p);
}

pub fn run_in_order(
    k: &mut Kitchen,
    players: &mut [BTreeMap<String, u32>],
    cmds: &[(usize, Need)],
) -> Vec<Result<Plan, Vec<Short>>> {
    cmds.iter()
        .map(|(who, need)| {
            let p = players.get_mut(*who).ok_or_else(Vec::new)?;
            let chosen = plan(k, p, need)?;
            if !try_apply(k, p, &chosen) {
                return Err(Vec::new());
            }
            Ok(chosen)
        })
        .collect()
}
