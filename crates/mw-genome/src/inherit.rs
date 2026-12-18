use crate::{purpose, Gene, Genome, Roller, Schema, ROLL_RANGE};

/// Maternal choice is the high bit, paternal choice the low bit.
/// Preserve distinct paths even when they produce the same pair.
pub fn offspring_dist(mother: Gene, father: Gene) -> [(Gene, u32); 4] {
    std::array::from_fn(|i| {
        let first = [mother.first, mother.second][i >> 1];
        let second = [father.first, father.second][i & 1];
        (Gene { first, second }, 1)
    })
}

pub fn inherit(s: &Schema, mother: &Genome, father: &Genome, r: &mut dyn Roller) -> Genome {
    let genes = (0..s.loci.len())
        .map(|i| {
            let maternal = usize::from(r.next(purpose::inherit(i as u8, 0)) >= ROLL_RANGE / 2);
            let paternal = usize::from(r.next(purpose::inherit(i as u8, 1)) >= ROLL_RANGE / 2);
            offspring_dist(mother.genes[i], father.genes[i])[maternal * 2 + paternal].0
        })
        .collect();
    Genome {
        genes,
        identified: 0,
    }
}
