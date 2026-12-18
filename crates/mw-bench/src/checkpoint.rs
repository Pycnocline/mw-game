use std::collections::{BTreeMap, BTreeSet};
pub struct Digester(u64);
impl Default for Digester {
    fn default() -> Self {
        Self::new()
    }
}
impl Digester {
    pub fn new() -> Self {
        Self(0xcbf29ce484222325)
    }
    fn bytes(&mut self, b: &[u8]) -> &mut Self {
        for byte in b {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
        }
        self
    }
    pub fn u64(&mut self, v: u64) -> &mut Self {
        self.bytes(&v.to_le_bytes())
    }
    pub fn str(&mut self, s: &str) -> &mut Self {
        self.bytes(&(s.len() as u32).to_le_bytes())
            .bytes(s.as_bytes())
    }
    pub fn finish(&self) -> u64 {
        self.0
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observation {
    pub at_ms: u64,
    pub fields: BTreeMap<String, i64>,
}
impl Observation {
    pub fn digest(&self) -> u64 {
        let mut d = Digester::new();
        d.u64(self.at_ms);
        for (name, &v) in &self.fields {
            d.str(name).u64(v as u64);
        }
        d.finish()
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checkpoint {
    pub at_ms: u64,
    pub digest: u64,
    pub fields: BTreeMap<String, i64>,
}
impl From<Observation> for Checkpoint {
    fn from(o: Observation) -> Self {
        Self {
            at_ms: o.at_ms,
            digest: o.digest(),
            fields: o.fields,
        }
    }
}
#[derive(Debug, PartialEq, Eq)]
pub struct Divergence {
    pub at_ms: u64,
    /// A missing checkpoint has digest zero. Field values on that side are absent.
    pub left: u64,
    pub right: u64,
    pub fields: Vec<(String, Option<i64>, Option<i64>)>,
}
pub fn compare(a: &[Checkpoint], b: &[Checkpoint]) -> Vec<Divergence> {
    let mut rows = BTreeMap::new();
    for c in a {
        rows.entry(c.at_ms).or_insert((None, None)).0 = Some(c);
    }
    for c in b {
        rows.entry(c.at_ms).or_insert((None, None)).1 = Some(c);
    }
    let mut diff = Vec::new();
    for (at_ms, (l, r)) in rows {
        if l == r {
            continue;
        }
        let keys: BTreeSet<_> = l
            .iter()
            .chain(r.iter())
            .flat_map(|c| c.fields.keys())
            .collect();
        let fields = keys
            .into_iter()
            .filter_map(|k| {
                let a = l.and_then(|c| c.fields.get(k)).copied();
                let b = r.and_then(|c| c.fields.get(k)).copied();
                (a != b).then(|| (k.clone(), a, b))
            })
            .collect();
        diff.push(Divergence {
            at_ms,
            left: l.map_or(0, |c| c.digest),
            right: r.map_or(0, |c| c.digest),
            fields,
        });
    }
    diff
}
