use crate::{AlleleIx, Schema};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gene {
    pub first: AlleleIx,
    pub second: AlleleIx,
}

impl Gene {
    pub fn pure(a: AlleleIx) -> Self {
        Self {
            first: a,
            second: a,
        }
    }

    pub fn is_pure(&self) -> bool {
        self.first == self.second
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Genome {
    pub genes: Vec<Gene>,
    pub identified: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GenomeError {
    Length { want: usize, got: usize },
    Allele { locus: usize, ix: AlleleIx },
    AtLimit,
    NotOrdered,
}

impl Genome {
    /// Requires a validated genome and an existing locus.
    pub fn expressed(&self, s: &Schema, locus: usize) -> AlleleIx {
        let gene = self.genes[locus];
        let alleles = &s.loci[locus].alleles;
        if !alleles[gene.first as usize].dominant && alleles[gene.second as usize].dominant {
            gene.second
        } else {
            gene.first
        }
    }

    pub fn validate(&self, s: &Schema) -> Result<(), GenomeError> {
        if self.genes.len() != s.loci.len() {
            return Err(GenomeError::Length {
                want: s.loci.len(),
                got: self.genes.len(),
            });
        }
        for (locus, gene) in self.genes.iter().enumerate() {
            for ix in [gene.first, gene.second] {
                if ix as usize >= s.loci[locus].alleles.len() {
                    return Err(GenomeError::Allele { locus, ix });
                }
            }
        }
        Ok(())
    }

    pub fn identify(&mut self, locus: usize) {
        if locus < self.genes.len() && locus < 32 {
            self.identified |= 1 << locus;
        }
    }

    pub fn is_identified(&self, locus: usize) -> bool {
        locus < self.genes.len() && locus < 32 && self.identified & (1 << locus) != 0
    }
}
