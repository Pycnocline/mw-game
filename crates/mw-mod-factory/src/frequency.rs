//! 同频箱与随身袋。线上设置行只含动作、频码和货物；日志另存权威玩家与游戏时间。
use crate::{Applied, FactoryOp, FactoryStage, Kind};
use mw_runtime::Coord;

/// 窗口查询和设置命令保留的手持目标，不对应地形格。
pub const HAND: [Coord; 3] = [0, -1_000_000_000, 0];
/// 物品附加数据的键，值是版本、频码小端 u16、剩余电荷。
pub const DATA_KEY: &str = "freq.pouch";
/// 初始电荷暂定为 16；改频不回充。
pub const FULL: u8 = 16;
/// 每次成功开袋的费用，暂定一格。
pub const COST: u32 = 1;
/// 已核对的工厂差量内部前缀，不能当作客户端命令。
pub const RECORD: &str = "freq!";

/// 未设码的全新袋和已写入数据的袋。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hand {
    /// 0 表示尚未设码。
    pub code: u16,
    /// 剩余电荷。
    pub charge: u8,
}

impl Hand {
    /// 无附加数据视为新袋，损坏的数据不可用。
    pub fn read(bytes: Option<&[u8]>) -> Option<Self> {
        match bytes {
            None => Some(Self {
                code: 0,
                charge: FULL,
            }),
            Some(&[1, lo, hi, charge]) => {
                let code = u16::from_le_bytes([lo, hi]);
                ((1..=999).contains(&code) && charge <= FULL).then_some(Self { code, charge })
            }
            _ => None,
        }
    }

    /// 已设码袋的存档字节。
    pub fn bytes(self) -> Vec<u8> {
        let [lo, hi] = self.code.to_le_bytes();
        vec![1, lo, hi, self.charge]
    }
}

/// 窗口提交的意图。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation<'a> {
    /// 设置同频箱。
    Pair,
    /// 设置手持袋。
    Tune,
    /// 扣电开袋。
    Open,
    /// 关闭手持入口。
    Close,
    /// 存入指定数量的普通物品。
    Put(&'a str, u32),
    /// 取出指定数量的普通物品。
    Take(&'a str, u32),
}

/// 已解析的设置行。
#[derive(Clone, Copy, Debug)]
pub struct Command<'a> {
    /// 频码，1 至 999。
    pub code: u16,
    /// 操作。
    pub op: Operation<'a>,
}

impl<'a> Command<'a> {
    /// 按工厂设置行的长度上限与动作参数核对，拒绝多余字段。
    pub fn parse(line: &'a str) -> Option<Self> {
        if line.len() > 64 {
            return None;
        }
        let mut fields = line.strip_prefix("freq:")?.split(':');
        let verb = fields.next()?;
        let code = fields.next()?.parse().ok()?;
        let op = match verb {
            "pair" => Operation::Pair,
            "tune" => Operation::Tune,
            "open" => Operation::Open,
            "close" => Operation::Close,
            "put" | "take" => {
                let key = fields.next()?.trim();
                let count = fields.next()?.parse().ok()?;
                if key.is_empty() || count == 0 {
                    return None;
                }
                if verb == "put" {
                    Operation::Put(key, count)
                } else {
                    Operation::Take(key, count)
                }
            }
            _ => return None,
        };
        ((1..=999).contains(&code) && fields.next().is_none()).then_some(Self { code, op })
    }
}

/// 一次权威操作，只有动作层从手持格和发令者构造。
#[derive(Clone, Copy, Debug)]
pub struct Visit<'a> {
    /// 玩家号。
    pub player: u64,
    /// 发令时的游戏毫秒。
    pub now: u64,
    /// 工厂命令里的位置或手持目标。
    pub pos: [Coord; 3],
    /// 扣电前的电荷；实体箱为 0。
    pub charge: u8,
    /// 窗口设置行。
    pub line: &'a str,
}

impl<'a> Visit<'a> {
    /// 写进工厂域交接日志，与玩家差量一起提交。
    pub fn stage(self) -> FactoryStage {
        let Self {
            player,
            now,
            pos,
            charge,
            line,
        } = self;
        let op = FactoryOp {
            kind: Kind::Configure,
            pos,
            n: 1,
            item: format!("{RECORD}{player}:{now}:{charge}:{line}"),
        };
        FactoryStage {
            ops: vec![Applied { op }],
        }
    }

    /// 从工厂域日志还原，拒绝错误的内部标记。
    pub fn logged(op: &'a FactoryOp) -> Option<Self> {
        let mut p = op.item.strip_prefix(RECORD)?.splitn(4, ':');
        Some(Self {
            player: p.next()?.parse().ok()?,
            now: p.next()?.parse().ok()?,
            charge: p.next()?.parse().ok()?,
            line: p.next()?,
            pos: op.pos,
        })
    }
}
