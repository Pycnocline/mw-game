use crate::Vec10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reply {
    Ready { ms: u64, energy: u32 },
    Wait { lacking: (usize, u32) },
    Refuse(&'static str),
}
impl std::fmt::Display for Reply {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Ready { ms, energy } => write!(f, "需要 {ms} 毫秒和 {energy} 能量"),
            Self::Wait { lacking: (i, n) } => {
                let names = ["刚", "流", "炽", "腐", "韧", "铸", "锈", "汽", "泥", "烬"];
                write!(f, "缺{} {n}", names.get(*i).unwrap_or(&"谐质"))
            }
            Self::Refuse(s) => f.write_str(s),
        }
    }
}
/// Saturating preview. Orders reject unrepresentable costs before reservation.
pub fn copy_cost(spec: &Vec10) -> Vec10 {
    spec.map(|n| n.saturating_mul(2))
}
pub fn plan_order(spec: &Vec10, n: u32, stock: &Vec10, copyable: bool) -> Reply {
    if !copyable {
        return Reply::Refuse("该物品不可复制");
    }
    let Some(energy) = n.checked_mul(120) else {
        return Reply::Refuse("订单过大");
    };
    for (i, &v) in spec.iter().enumerate() {
        let Some(required) = v.checked_mul(n).and_then(|x| x.checked_mul(2)) else {
            return Reply::Refuse("订单过大");
        };
        if required > stock[i] {
            return Reply::Wait {
                lacking: (i, required - stock[i]),
            };
        }
    }
    Reply::Ready {
        ms: u64::from(n) * 6_000,
        energy,
    }
}
pub fn reserve_order(spec: &Vec10, n: u32, stock: &mut Vec10, copyable: bool) -> Reply {
    let plan = plan_order(spec, n, stock, copyable);
    if matches!(plan, Reply::Ready { .. }) {
        for (v, &cost) in stock.iter_mut().zip(spec) {
            *v -= cost * n * 2;
        }
    }
    plan
}
pub fn dissolve(spec: &Vec10) -> (Vec10, u32) {
    (*spec, 40)
}
