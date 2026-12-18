use crate::{AlleleIx, Gene, Genome, GenomeError, Schema};

pub fn sample_allele(s: &Schema, g: &Genome, locus: usize) -> AlleleIx {
    g.expressed(s, locus)
}

pub fn inject(s: &Schema, g: &mut Genome, locus: usize, a: AlleleIx) -> Result<(), GenomeError> {
    g.validate(s)?;
    if s.loci
        .get(locus)
        .and_then(|l| l.alleles.get(a as usize))
        .is_none()
    {
        return Err(GenomeError::Allele { locus, ix: a });
    }
    g.genes[locus] = Gene::pure(a);
    g.identify(locus);
    Ok(())
}

pub fn raise_ordered(s: &Schema, g: &mut Genome, locus: usize) -> Result<AlleleIx, GenomeError> {
    g.validate(s)?;
    let def = s
        .loci
        .get(locus)
        .filter(|l| l.ordered)
        .ok_or(GenomeError::NotOrdered)?;
    let next = g
        .expressed(s, locus)
        .checked_add(1)
        .filter(|&n| (n as usize) < def.alleles.len())
        .ok_or(GenomeError::AtLimit)?;
    g.genes[locus] = Gene::pure(next);
    Ok(next)
}
