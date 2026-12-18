//! One read-only snapshot per request. A key is scoped to one world. The
//! publisher must advance the revision on changes and reset caches on world
//! switches. Bytes belong to the caller's codec, never to the transport.

use anyhow::{ensure, Context, Result};
use aws_lc_rs::digest::{Context as Digest, SHA256};
use std::{io::Read, sync::Arc};

pub const MAX_BYTES: usize = 1 << 20;
pub(crate) const REQUEST: &[u8; 4] = b"MWS1";
pub(crate) const HEADER: usize = 1 + 1 + 12 + 8 + 32;
pub type Key = [i32; 3];
pub(crate) type Source = Arc<dyn Fn(Key) -> Option<Publication> + Send + Sync>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    key: Key,
    revision: u64,
    data: Arc<[u8]>,
    tag: [u8; 32],
}

impl Snapshot {
    pub fn new(key: Key, revision: u64, data: Vec<u8>) -> Result<Self> {
        ensure!(data.len() <= MAX_BYTES, "snapshot too large");
        let mut hash = Digest::new(&SHA256);
        for n in key {
            hash.update(&n.to_le_bytes());
        }
        hash.update(&revision.to_le_bytes());
        hash.update(&data);
        let mut tag = [0; 32];
        tag.copy_from_slice(hash.finish().as_ref());
        Ok(Self {
            key,
            revision,
            data: data.into(),
            tag,
        })
    }

    pub fn key(&self) -> Key {
        self.key
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn bytes(&self) -> &[u8] {
        &self.data
    }
}

/// Immutable current value and optional prior base. Obtain both atomically.
#[derive(Clone)]
pub struct Publication {
    current: Snapshot,
    previous: Option<Snapshot>,
}

impl Publication {
    pub fn new(current: Snapshot) -> Self {
        Self {
            current,
            previous: None,
        }
    }

    pub fn advance(&mut self, next: Snapshot) -> Result<()> {
        ensure!(
            next.key == self.current.key && next.revision > self.current.revision,
            "expected newer snapshot of the same chunk"
        );
        self.previous = Some(std::mem::replace(&mut self.current, next));
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transfer {
    Unchanged,
    Full,
    Delta,
}

fn take<const N: usize>(input: &mut &[u8]) -> Result<[u8; N]> {
    let mut bytes = [0; N];
    input.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn key(input: &mut &[u8]) -> Result<Key> {
    Ok([take(input)?, take(input)?, take(input)?].map(i32::from_le_bytes))
}

pub(crate) fn request(key: Key, local: Option<&Snapshot>) -> Result<Vec<u8>> {
    ensure!(local.is_none_or(|s| s.key == key), "wrong cached chunk");
    let mut out = REQUEST.to_vec();
    out.extend(key.into_iter().flat_map(i32::to_le_bytes));
    out.extend(local.map_or([0; 32], |s| s.tag));
    Ok(out)
}

// Emit sorted replacement spans, merging gaps shorter than another header.
// A patch that cannot beat the full payload is discarded immediately.
fn delta(old: &Snapshot, new: &[u8]) -> Option<Vec<u8>> {
    let mut out = old.tag.to_vec();
    out.extend((new.len() as u32).to_le_bytes());
    let differs = |i: usize| old.data.get(i) != Some(&new[i]);
    let mut i = 0;
    while i < new.len() {
        if !differs(i) {
            i += 1;
            continue;
        }
        let start = i;
        let mut end = i + 1;
        while i < new.len() && i < end + 8 {
            if differs(i) {
                end = i + 1;
            }
            i += 1;
        }
        if out.len() + 8 + end - start >= new.len() {
            return None;
        }
        out.extend((start as u32).to_le_bytes());
        out.extend(((end - start) as u32).to_le_bytes());
        out.extend(&new[start..end]);
    }
    (out.len() < new.len()).then_some(out)
}

pub(crate) fn response(source: &Source, mut request: &[u8]) -> Result<Vec<u8>> {
    let pos = key(&mut request)?;
    let tag: [u8; 32] = take(&mut request)?;
    let Publication { current, previous } = source(pos).context("chunk not published")?;
    ensure!(current.key == pos && request.is_empty(), "wrong chunk");
    let patch = previous
        .filter(|s| s.tag == tag)
        .and_then(|s| delta(&s, &current.data));
    let (kind, data): (u8, &[u8]) = if current.tag == tag {
        (0, &[])
    } else if let Some(ref diff) = patch {
        (2, diff)
    } else {
        (1, &current.data)
    };
    let mut out = ((HEADER + data.len()) as u32).to_le_bytes().to_vec();
    out.extend([1, kind]);
    out.extend(pos.into_iter().flat_map(i32::to_le_bytes));
    out.extend(current.revision.to_le_bytes());
    out.extend(current.tag);
    out.extend(data);
    Ok(out)
}

fn length(input: &mut &[u8]) -> Result<usize> {
    Ok(u32::from_le_bytes(take(input)?) as usize)
}

fn patched(mut input: &[u8], base: &Snapshot) -> Result<Vec<u8>> {
    ensure!(take::<32>(&mut input)? == base.tag, "wrong delta base");
    let size = length(&mut input)?;
    ensure!(size <= MAX_BYTES, "snapshot too large");
    let mut data = base.data.to_vec();
    data.resize(size, 0);
    let mut cursor = 0;
    while !input.is_empty() {
        let start = length(&mut input)?;
        let len = length(&mut input)?;
        ensure!(
            start >= cursor && start <= size && len > 0 && len <= size - start,
            "invalid snapshot span"
        );
        cursor = start + len;
        input.read_exact(&mut data[start..cursor])?;
    }
    Ok(data)
}

// Build and verify a candidate before the caller swaps the cached value.
pub(crate) fn decode(
    mut input: &[u8],
    pos: Key,
    local: Option<&Snapshot>,
) -> Result<(Transfer, Snapshot)> {
    ensure!(input.len() <= HEADER + MAX_BYTES, "snapshot too large");
    let [version, kind] = take(&mut input)?;
    ensure!(
        version == 1 && key(&mut input)? == pos,
        "unexpected chunk response"
    );
    let revision = u64::from_le_bytes(take(&mut input)?);
    let tag: [u8; 32] = take(&mut input)?;
    if let Some(s) = local {
        ensure!(
            s.key == pos && s.revision <= revision,
            "stale or wrong snapshot"
        );
    }
    let (transfer, data) = match kind {
        0 => {
            let cached = local.context("missing snapshot")?;
            ensure!(
                input.is_empty() && cached.tag == tag && cached.revision == revision,
                "cache mismatch"
            );
            return Ok((Transfer::Unchanged, cached.clone()));
        }
        1 => (Transfer::Full, input.to_vec()),
        2 => {
            let cached = local.context("missing base")?;
            ensure!(revision > cached.revision, "stale delta");
            (Transfer::Delta, patched(input, cached)?)
        }
        _ => anyhow::bail!("unknown snapshot transfer"),
    };
    let snap = Snapshot::new(pos, revision, data)?;
    ensure!(snap.tag == tag, "snapshot digest mismatch");
    Ok((transfer, snap))
}

#[cfg(test)]
mod tests;
