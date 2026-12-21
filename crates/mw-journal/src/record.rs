//! Record body type and its binary encoding (all integers little endian).

use crate::error::JournalError;

/// Largest encoded body accepted by the journal (4 MiB). The bound exists so a
/// corrupt length prefix cannot be mistaken for a real record.
pub const MAX_BODY: usize = 4 * 1024 * 1024;

/// Record kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A successfully applied operation.
    Applied = 1,
    /// A sealed not-executed request (header and digests only).
    Sealed = 2,
    /// A fault marker written by the host.
    Fault = 3,
    /// A heartbeat: the simulation reached `now_ms`. Carries no domains and is not synced.
    Tick = 4,
}

/// Cross-shard handoff class of an operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handoff {
    /// No handoff.
    None = 0,
    /// Pick-up from the ground.
    Pickup = 1,
    /// Breaking a container.
    Unbox = 2,
    /// Transfer between inventory and container.
    Transfer = 3,
    /// Relic.
    Relic = 4,
}

/// Post-commit revision and absolute stage bytes of one domain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DomainStage {
    /// Domain name, e.g. `base:terrain`.
    pub name: String,
    /// Domain revision after the commit.
    pub post_rev: u64,
    /// Opaque encoded stage.
    pub stage: Vec<u8>,
}

/// One journal record. `seq` is assigned by [`crate::Journal::append`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// Record kind.
    pub kind: Kind,
    /// Instance-monotonic sequence number (the handoff number).
    pub seq: u64,
    /// Acting player.
    pub player: u64,
    /// Player's operation id.
    pub op: u64,
    /// Game time in milliseconds.
    pub now_ms: u64,
    /// Handoff class.
    pub handoff: Handoff,
    /// `(domain, revision before the commit)`.
    pub pre: Vec<(String, u64)>,
    /// Per-domain post revision and stage.
    pub domains: Vec<DomainStage>,
    /// Receipt output bytes.
    pub output: Vec<u8>,
}

fn put_bytes(out: &mut Vec<u8>, b: &[u8]) {
    out.extend_from_slice(&(b.len() as u32).to_le_bytes());
    out.extend_from_slice(b);
}

impl Record {
    /// Encode to a body. Fails with [`JournalError::BodyTooLarge`] above [`MAX_BODY`].
    pub fn encode(&self) -> Result<Vec<u8>, JournalError> {
        let mut o = vec![self.kind as u8];
        for v in [self.seq, self.player, self.op, self.now_ms] {
            o.extend_from_slice(&v.to_le_bytes());
        }
        o.push(self.handoff as u8);
        o.extend_from_slice(&(self.pre.len() as u32).to_le_bytes());
        for (name, rev) in &self.pre {
            put_bytes(&mut o, name.as_bytes());
            o.extend_from_slice(&rev.to_le_bytes());
        }
        o.extend_from_slice(&(self.domains.len() as u32).to_le_bytes());
        for d in &self.domains {
            put_bytes(&mut o, d.name.as_bytes());
            o.extend_from_slice(&d.post_rev.to_le_bytes());
            put_bytes(&mut o, &d.stage);
        }
        put_bytes(&mut o, &self.output);
        if o.len() > MAX_BODY {
            return Err(JournalError::BodyTooLarge { len: o.len() });
        }
        Ok(o)
    }

    /// Decode a body produced by [`Record::encode`]; trailing bytes are an error.
    pub fn decode(body: &[u8]) -> Result<Record, JournalError> {
        let mut r = Cur(body);
        let kind = match r.u8()? {
            1 => Kind::Applied,
            2 => Kind::Sealed,
            3 => Kind::Fault,
            4 => Kind::Tick,
            k => return Err(bad(format!("unknown kind {k}"))),
        };
        let (seq, player, op, now_ms) = (r.u64()?, r.u64()?, r.u64()?, r.u64()?);
        let handoff = match r.u8()? {
            0 => Handoff::None,
            1 => Handoff::Pickup,
            2 => Handoff::Unbox,
            3 => Handoff::Transfer,
            4 => Handoff::Relic,
            h => return Err(bad(format!("unknown handoff {h}"))),
        };
        let mut pre = Vec::new();
        for _ in 0..r.count()? {
            pre.push((r.string()?, r.u64()?));
        }
        let mut domains = Vec::new();
        for _ in 0..r.count()? {
            domains.push(DomainStage {
                name: r.string()?,
                post_rev: r.u64()?,
                stage: r.bytes()?,
            });
        }
        let output = r.bytes()?;
        if !r.0.is_empty() {
            return Err(bad(format!("{} trailing bytes", r.0.len())));
        }
        Ok(Record {
            kind,
            seq,
            player,
            op,
            now_ms,
            handoff,
            pre,
            domains,
            output,
        })
    }
}

fn bad(m: String) -> JournalError {
    JournalError::Decode(m)
}

struct Cur<'a>(&'a [u8]);

impl Cur<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], JournalError> {
        if self.0.len() < n {
            return Err(bad("body ends early".into()));
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn u8(&mut self) -> Result<u8, JournalError> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> Result<u32, JournalError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, JournalError> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    /// A list length, bounded by the remaining bytes so garbage cannot allocate.
    fn count(&mut self) -> Result<u32, JournalError> {
        let n = self.u32()?;
        if n as usize > self.0.len() {
            return Err(bad(format!("count {n} exceeds body")));
        }
        Ok(n)
    }
    fn bytes(&mut self) -> Result<Vec<u8>, JournalError> {
        let n = self.u32()? as usize;
        Ok(self.take(n)?.to_vec())
    }
    fn string(&mut self) -> Result<String, JournalError> {
        String::from_utf8(self.bytes()?).map_err(|_| bad("name is not utf-8".into()))
    }
}
