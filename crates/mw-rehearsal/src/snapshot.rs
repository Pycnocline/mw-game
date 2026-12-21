//! 快照的内容与二进制编码：小端，头四字节 `MWRH` 加版本号，拒绝截断与多余字节。

use mw_save::{Reader, Writer};
use mw_world::{ChunkPos, CHUNK_VOLUME};

const MAGIC: u32 = u32::from_le_bytes(*b"MWRH");
const VERSION: u8 = 1;

/// 方块表的一项；下标就是宿主的方块编号。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockInfo {
    /// 稳定名称。
    pub name: String,
    /// 是否实心。
    pub solid: bool,
    /// 是否遮挡相邻面。
    pub opaque: bool,
}

/// 一个区块按格序的行程编码：`(方块编号, 连续格数)`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChunkRuns {
    /// 区块坐标。
    pub pos: ChunkPos,
    /// 行程，格数合计等于一个区块。
    pub runs: Vec<(u32, u32)>,
}

/// 箱子的一格。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Slot {
    /// 空格。
    Empty,
    /// 物品键与件数。
    Stack(String, u32),
    /// 带附加数据的物品，预演里同样搬不动。
    Fixed,
}

/// 一个箱子。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChestSnap {
    /// 方块坐标。
    pub pos: [i32; 3],
    /// 每格容量覆盖值（抽屉柜）。
    pub cap: Option<u32>,
    /// 全部格子。
    pub slots: Vec<Slot>,
}

/// 一份工厂快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    /// 世界种子（井口需要）。
    pub seed: i64,
    /// 拍照时的工厂时钟（游戏毫秒）。
    pub clock_ms: u64,
    /// 玩法包标识，按装配顺序。
    pub packs: Vec<String>,
    /// 方块表。
    pub blocks: Vec<BlockInfo>,
    /// 工厂所在及相邻的区块。
    pub chunks: Vec<ChunkRuns>,
    /// 工厂存档域。
    pub domains: Vec<(String, Vec<u8>)>,
    /// 箱子内容。
    pub chests: Vec<ChestSnap>,
}

impl Snapshot {
    /// 编成字节。
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u32(MAGIC).u8(VERSION);
        w.u64(self.seed as u64).u64(self.clock_ms);
        w.u32(self.packs.len() as u32);
        for p in &self.packs {
            w.str(p);
        }
        w.u32(self.blocks.len() as u32);
        for b in &self.blocks {
            w.str(&b.name)
                .u8(u8::from(b.solid) | (u8::from(b.opaque) << 1));
        }
        w.u32(self.chunks.len() as u32);
        for c in &self.chunks {
            w.i32(c.pos.x).i32(c.pos.y).i32(c.pos.z);
            w.u32(c.runs.len() as u32);
            for &(id, n) in &c.runs {
                w.u32(id).u32(n);
            }
        }
        w.u32(self.domains.len() as u32);
        for (name, bytes) in &self.domains {
            w.str(name).bytes(bytes);
        }
        w.u32(self.chests.len() as u32);
        for c in &self.chests {
            for v in c.pos {
                w.i32(v);
            }
            w.u32(c.cap.unwrap_or(0));
            w.u32(c.slots.len() as u32);
            for s in &c.slots {
                match s {
                    Slot::Empty => w.u8(0),
                    Slot::Stack(key, n) => w.u8(1).str(key).u32(*n),
                    Slot::Fixed => w.u8(2),
                };
            }
        }
        w.finish()
    }

    /// 从字节还原。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        if r.u32()? != MAGIC {
            return Err("不是预演快照".into());
        }
        if r.u8()? != VERSION {
            return Err("预演快照版本不符，请重新同步".into());
        }
        let seed = r.u64()? as i64;
        let clock_ms = r.u64()?;
        // 每项至少一字节，借此拒绝离谱的数量，避免按它预分配。
        let limit = bytes.len();
        let count = |r: &mut Reader<'_>| -> Result<usize, String> {
            let n = r.u32()? as usize;
            if n > limit {
                return Err("预演快照数量超出长度".into());
            }
            Ok(n)
        };
        let mut packs = Vec::new();
        for _ in 0..count(&mut r)? {
            packs.push(r.str()?.to_owned());
        }
        let mut blocks = Vec::new();
        for _ in 0..count(&mut r)? {
            let name = r.str()?.to_owned();
            let flags = r.u8()?;
            blocks.push(BlockInfo {
                name,
                solid: flags & 1 != 0,
                opaque: flags & 2 != 0,
            });
        }
        let mut chunks = Vec::new();
        for _ in 0..count(&mut r)? {
            let pos = ChunkPos::new(r.i32()?, r.i32()?, r.i32()?);
            let mut runs = Vec::new();
            let mut cells = 0usize;
            for _ in 0..count(&mut r)? {
                let (id, n) = (r.u32()?, r.u32()?);
                cells = cells.saturating_add(n as usize);
                if id as usize >= blocks.len() || cells > CHUNK_VOLUME {
                    return Err("预演快照里的区块不合法".into());
                }
                runs.push((id, n));
            }
            if cells != CHUNK_VOLUME {
                return Err("预演快照里的区块不完整".into());
            }
            chunks.push(ChunkRuns { pos, runs });
        }
        let mut domains = Vec::new();
        for _ in 0..count(&mut r)? {
            domains.push((r.str()?.to_owned(), r.bytes()?.to_vec()));
        }
        let mut chests = Vec::new();
        for _ in 0..count(&mut r)? {
            let pos = [r.i32()?, r.i32()?, r.i32()?];
            let cap = Some(r.u32()?).filter(|&c| c > 0);
            let mut slots = Vec::new();
            for _ in 0..count(&mut r)? {
                slots.push(match r.u8()? {
                    0 => Slot::Empty,
                    1 => Slot::Stack(r.str()?.to_owned(), r.u32()?),
                    2 => Slot::Fixed,
                    _ => return Err("未知的箱格类别".into()),
                });
            }
            chests.push(ChestSnap { pos, cap, slots });
        }
        if !r.is_empty() {
            return Err("预演快照包含多余数据".into());
        }
        Ok(Self {
            seed,
            clock_ms,
            packs,
            blocks,
            chunks,
            domains,
            chests,
        })
    }
}
