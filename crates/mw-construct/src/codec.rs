use crate::job::Job;
use crate::queue::{Batch, JobId, Queue};
use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::collections::{BTreeMap, VecDeque};

const MAGIC: &[u8; 4] = b"MWCQ";

/// 读档失败：数据损坏，或引用了本局没有的方块。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodeError(pub String);

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DecodeError {}

fn put(out: &mut Vec<u8>, v: u64) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put_cells<'a>(
    out: &mut Vec<u8>,
    cells: impl ExactSizeIterator<Item = &'a (BlockPos, BlockId)>,
    palette: &BTreeMap<BlockId, u64>,
) {
    put(out, cells.len() as u64);
    for (p, id) in cells {
        for v in [p.x, p.y, p.z] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&(palette[id] as u16).to_le_bytes());
    }
}

/// 存盘。方块写名称表。
pub fn encode(queue: &Queue, registry: &dyn BlockRegistry) -> Vec<u8> {
    let mut palette = BTreeMap::new();
    for job in queue.jobs.values() {
        let held = job.batches.iter().flat_map(|b| &b.cells);
        for (_, id) in job.pending.iter().chain(held) {
            palette.insert(*id, 0u64);
        }
    }
    let mut out = MAGIC.to_vec();
    put(&mut out, queue.next);
    put(&mut out, palette.len() as u64);
    for (n, (id, slot)) in palette.iter_mut().enumerate() {
        *slot = n as u64;
        let name = registry.def(*id).map_or("", |d| d.name.as_str());
        put(&mut out, name.len() as u64);
        out.extend_from_slice(name.as_bytes());
    }
    put(&mut out, queue.jobs.len() as u64);
    for (id, job) in &queue.jobs {
        put(&mut out, id.0);
        put(&mut out, u64::from(job.paused));
        put(&mut out, job.total as u64);
        put_cells(&mut out, job.pending.iter(), &palette);
        put(&mut out, job.batches.len() as u64);
        for batch in &job.batches {
            put(&mut out, batch.id);
            put_cells(&mut out, batch.cells.iter(), &palette);
        }
    }
    out
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn bytes(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        if n > self.0.len() {
            return Err(DecodeError("数据不完整".into()));
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Ok(head)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], DecodeError> {
        let mut out = [0; N];
        out.copy_from_slice(self.bytes(N)?);
        Ok(out)
    }

    fn num(&mut self) -> Result<u64, DecodeError> {
        Ok(u64::from_le_bytes(self.array()?))
    }

    fn cells(&mut self, palette: &[BlockId]) -> Result<Vec<(BlockPos, BlockId)>, DecodeError> {
        let n = self.num()?;
        let mut out = Vec::new();
        for _ in 0..n {
            let x = i32::from_le_bytes(self.array()?);
            let y = i32::from_le_bytes(self.array()?);
            let z = i32::from_le_bytes(self.array()?);
            let slot = u16::from_le_bytes(self.array()?);
            let id = palette.get(usize::from(slot));
            let id = *id.ok_or_else(|| DecodeError("方块序号越界".into()))?;
            out.push((BlockPos { x, y, z }, id));
        }
        Ok(out)
    }
}

/// 读档。
pub fn decode(data: &[u8], registry: &dyn BlockRegistry) -> Result<Queue, DecodeError> {
    let mut r = Reader(data);
    if r.bytes(4)? != MAGIC {
        return Err(DecodeError("不是建造队列数据".into()));
    }
    let next = r.num()?;
    let mut palette = Vec::new();
    for _ in 0..r.num()? {
        let len = r.num()? as usize;
        let name = std::str::from_utf8(r.bytes(len)?);
        let name = name.map_err(|e| DecodeError(e.to_string()))?;
        let id = registry.lookup(name);
        palette.push(id.ok_or_else(|| DecodeError(format!("没有方块 {name}")))?);
    }
    let mut jobs = BTreeMap::new();
    for _ in 0..r.num()? {
        let id = JobId(r.num()?);
        let paused = r.num()? != 0;
        let total = r.num()? as usize;
        let mut job = Job::new(total, VecDeque::from(r.cells(&palette)?));
        job.paused = paused;
        for _ in 0..r.num()? {
            let id = r.num()?;
            let cells = r.cells(&palette)?;
            job.batches.push(Batch { id, cells });
        }
        let held: usize = job.batches.iter().map(|b| b.cells.len()).sum();
        if job.pending.len() + held > total {
            return Err(DecodeError("格数超过总数".into()));
        }
        jobs.insert(id, job);
    }
    Ok(Queue { jobs, next })
}
