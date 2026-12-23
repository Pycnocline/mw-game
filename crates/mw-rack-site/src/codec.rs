//! 存档：版本行之后每行一格机柜，`x y z 插槽 插槽`。

use mw_world::{BlockPos, Coord};
use std::fmt;

use mw_rack::{Slot, Tier};

use crate::site::Block;
use crate::Cabinets;

const HEADER: &str = "rack 1";

/// 存档读不出的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadError {
    /// 不是本版本的机柜存档。
    Version,
    /// 第几行坏了（从 1 起）。
    Line(usize),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Version => f.write_str("机柜存档版本不认识"),
            Self::Line(n) => write!(f, "机柜存档第 {n} 行读不出"),
        }
    }
}

impl std::error::Error for LoadError {}

/// `-`、`a,标识`、`s,处理器,内存,软件`。标识不含空格和逗号。
fn encode(slot: &Slot) -> String {
    let tier = |t: &Option<Tier>| t.map_or(0, |t| t.index() + 1);
    match slot {
        Slot::Empty => "-".into(),
        Slot::Appliance(id) => format!("a,{id}"),
        Slot::Server {
            cpu,
            memory,
            software,
        } => format!(
            "s,{},{},{}",
            tier(cpu),
            tier(memory),
            software.as_deref().unwrap_or("-")
        ),
    }
}

fn decode(text: &str) -> Option<Slot> {
    let tier = |t: &str| match t {
        "0" => Some(None),
        "1" => Some(Some(Tier::One)),
        "2" => Some(Some(Tier::Two)),
        "3" => Some(Some(Tier::Three)),
        _ => None,
    };
    let fields: Vec<&str> = text.split(',').collect();
    match fields.as_slice() {
        ["-"] => Some(Slot::Empty),
        ["a", id] => Some(Slot::Appliance((*id).into())),
        ["s", cpu, memory, software] => Some(Slot::Server {
            cpu: tier(cpu)?,
            memory: tier(memory)?,
            software: (*software != "-").then(|| (*software).into()),
        }),
        _ => None,
    }
}

fn line(text: &str) -> Option<(BlockPos, Block)> {
    let mut words = text.split(' ');
    let mut number = || words.next()?.parse::<Coord>().ok();
    let pos = BlockPos::new(number()?, number()?, number()?);
    let block = [decode(words.next()?)?, decode(words.next()?)?];
    words.next().is_none().then_some((pos, block))
}

impl Cabinets {
    /// 编成字节。同样的内容得到同样的字节。
    pub fn save(&self) -> Vec<u8> {
        let mut out = format!("{HEADER}\n");
        for (p, block) in &self.blocks {
            let [a, b] = block;
            out += &format!("{} {} {} {} {}\n", p.x, p.y, p.z, encode(a), encode(b));
        }
        out.into_bytes()
    }

    /// 从 [`Cabinets::save`] 的字节读回。目录里已经没有的设备标识原样保留。
    pub fn load(bytes: &[u8]) -> Result<Cabinets, LoadError> {
        let text = std::str::from_utf8(bytes).map_err(|_| LoadError::Version)?;
        let mut lines = text.lines();
        if lines.next() != Some(HEADER) {
            return Err(LoadError::Version);
        }
        let mut site = Cabinets::new();
        for (i, row) in lines.enumerate() {
            let (pos, block) = line(row).ok_or(LoadError::Line(i + 2))?;
            site.blocks.insert(pos, block);
        }
        Ok(site)
    }
}
