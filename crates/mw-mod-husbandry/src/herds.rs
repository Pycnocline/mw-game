//! 野外牲畜群：按世界种子从区块列里挑少数几列，首次装载到地表时放一小群牛或禽。
//! 放过的区块列记进养殖状态，重新装载不会再放。

use crate::coords;
use crate::host::{Cell, PastureHost, PenPos};
use crate::pasture::PASTURE_SPECIES;
use mw_genome::{Dec, Enc};
use mw_runtime::{coord, hash_bits, Coord};
use mw_world::{ChunkPos, CHUNK_SIZE};
use std::collections::BTreeSet;

/// 平均每这么多个区块列有一群野生牲畜。
const HERD_ONE_IN: u64 = 48;
/// 一群的只数，够直接配对繁殖。
const HERD_SIZE: usize = 2;

/// 已经放过牲畜群的区块列。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Herds {
    placed: BTreeSet<(Coord, Coord)>,
}

/// 区块列的确定性散列。
fn mix(seed: u64, x: Coord, z: Coord) -> u64 {
    let mut h = seed ^ 0x9e37_79b9_7f4a_7c15;
    for v in [x, z] {
        h ^= u64::from(hash_bits(v));
        h = h.wrapping_mul(0xbf58_476d_1ce4_e5b9);
        h ^= h >> 31;
    }
    h
}

/// 该区块列是否有牲畜群；有则返回物种名。
pub fn herd_species(seed: u64, x: Coord, z: Coord) -> Option<&'static str> {
    let h = mix(seed, x, z);
    (h % HERD_ONE_IN == 0).then(|| PASTURE_SPECIES[(h >> 32) as usize % PASTURE_SPECIES.len()])
}

/// 区块内可站立的草地：脚下是草、上面两格空着（上方区块未装载按空处理）。
fn grounds(chunk: ChunkPos, host: &dyn PastureHost) -> Vec<PenPos> {
    let base = [chunk.x, chunk.y, chunk.z].map(|c| c * coord(CHUNK_SIZE));
    let open = |p: PenPos| host.cell(p).is_none_or(|c| c == Cell::Open);
    let mut out = Vec::new();
    // 隔一列取样，牲畜之间不叠在一起。
    for x in (1..CHUNK_SIZE).step_by(2) {
        for z in (1..CHUNK_SIZE).step_by(2) {
            for y in (0..CHUNK_SIZE).rev() {
                let p = [base[0] + coord(x), base[1] + coord(y), base[2] + coord(z)];
                if host.cell(p) == Some(Cell::Grass)
                    && open([p[0], p[1] + 1, p[2]])
                    && open([p[0], p[1] + 2, p[2]])
                {
                    out.push(p);
                    if out.len() == HERD_SIZE {
                        return out;
                    }
                    break;
                }
            }
        }
    }
    out
}

impl Herds {
    /// 检查刚装载的区块，该有牲畜群且还没放过就放。
    pub fn populate(&mut self, chunks: &BTreeSet<ChunkPos>, host: &mut dyn PastureHost) {
        let seed = host.seed();
        for &chunk in chunks {
            let column = (chunk.x, chunk.z);
            let Some(species) = herd_species(seed, chunk.x, chunk.z) else {
                continue;
            };
            if self.placed.contains(&column) {
                continue;
            }
            for p in grounds(chunk, host) {
                let pos_mm = [p[0] * 1_000 + 500, (p[1] + 1) * 1_000, p[2] * 1_000 + 500];
                if host.spawn(species, pos_mm).is_some() {
                    self.placed.insert(column);
                }
            }
        }
    }

    pub(crate) fn encode(&self, e: &mut Enc) {
        e.u32(self.placed.len() as u32);
        for &(x, z) in &self.placed {
            // 先 z 后 x：32 位时与旧格式的 `x << 32 | z` 逐字节相同。
            coords::put(e, z);
            coords::put(e, x);
        }
    }

    pub(crate) fn decode(d: &mut Dec<'_>) -> Result<Self, String> {
        let mut placed = BTreeSet::new();
        for _ in 0..d.u32()? {
            let z = coords::take(d)?;
            placed.insert((coords::take(d)?, z));
        }
        Ok(Self { placed })
    }
}
