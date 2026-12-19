//! 实体台账的版本化小端编解码与名称表重映射校验。

use super::actors::{ActorBook, ActorPose, ActorRecord, Residency, ACTOR_KIND};
use crate::registry::Handle;
use crate::remap::NameRemap;
use mw_save::{Reader, Writer};
use std::collections::BTreeSet;

const FORMAT_VERSION: u32 = 1;
const MAX_RECORDS: usize = 1_000_000;

pub(super) fn encode_book(book: &ActorBook, w: &mut Writer) {
    w.u32(FORMAT_VERSION).u64(book.next_id);
    w.u32(book.active.len() as u32);
    for rec in book.active.values() {
        encode_record(w, rec, book.rem.get(&rec.id).copied().unwrap_or([0; 3]));
    }
    w.u32(book.parked_len() as u32);
    for bucket in book.parked.values() {
        for rec in bucket.values() {
            encode_record(w, rec, book.rem.get(&rec.id).copied().unwrap_or([0; 3]));
        }
    }
}

pub(super) fn decode_book(
    r: &mut Reader<'_>,
    remap: Option<&NameRemap>,
) -> Result<ActorBook, String> {
    let version = r.u32()?;
    if version == 0 || version > FORMAT_VERSION {
        return Err(format!("不支持的实体台账版本 {version}"));
    }
    let next_id = r.u64()?;
    let mut book = ActorBook {
        next_id,
        ..ActorBook::default()
    };
    let mut seen = BTreeSet::new();
    let active_len = read_count(r)?;
    for _ in 0..active_len {
        let (rec, rem) = decode_record(r, remap, next_id, &mut seen)?;
        book.by_chunk
            .entry(rec.pose.chunk())
            .or_default()
            .insert(rec.id);
        if rem != [0; 3] {
            book.rem.insert(rec.id, rem);
        }
        book.active.insert(rec.id, rec);
    }
    let parked_len = read_count(r)?;
    for _ in 0..parked_len {
        let (rec, rem) = decode_record(r, remap, next_id, &mut seen)?;
        book.parked
            .entry(rec.pose.chunk())
            .or_default()
            .insert(rec.id, rec);
        if rem != [0; 3] {
            book.rem.insert(rec.id, rem);
        }
    }
    if !r.is_empty() {
        return Err("实体台账末尾有多余字节".into());
    }
    Ok(book)
}

fn read_count(r: &mut Reader<'_>) -> Result<usize, String> {
    let count = r.u32()? as usize;
    (count <= MAX_RECORDS)
        .then_some(count)
        .ok_or_else(|| format!("实体数量越界 {count}"))
}

fn encode_record(w: &mut Writer, rec: &ActorRecord, rem: [i32; 3]) {
    let flag = match rec.residency {
        Residency::Persistent => 0u8,
        Residency::Ephemeral => 1u8,
    };
    w.u64(rec.id).u32(rec.kind.0);
    for v in rec.pose.pos_mm {
        w.i32(v);
    }
    for v in rec.pose.vel_mm_s {
        w.i32(v);
    }
    w.i32(rec.pose.yaw_mdeg).u8(flag).u64(rec.next_turn_ms);
    for v in rem {
        w.i32(v);
    }
}

fn decode_record(
    r: &mut Reader<'_>,
    remap: Option<&NameRemap>,
    next_id: u64,
    seen: &mut BTreeSet<u64>,
) -> Result<(ActorRecord, [i32; 3]), String> {
    let id = r.u64()?;
    if id >= next_id || !seen.insert(id) {
        return Err(format!("非法或重复的实体编号 {id}"));
    }
    let slot = r.u32()?;
    let kind = match remap {
        Some(m) => m
            .runtime(ACTOR_KIND, slot)
            .ok_or_else(|| format!("未知实体种类槽位 {slot}"))?,
        None => Handle(slot),
    };
    let pose = ActorPose {
        pos_mm: [r.i32()?, r.i32()?, r.i32()?],
        vel_mm_s: [r.i32()?, r.i32()?, r.i32()?],
        yaw_mdeg: r.i32()?,
    };
    let residency = match r.u8()? {
        0 => Residency::Persistent,
        1 => Residency::Ephemeral,
        v => return Err(format!("非法留存策略 {v}")),
    };
    let next_turn_ms = r.u64()?;
    let rem = [r.i32()?, r.i32()?, r.i32()?];
    if rem.iter().any(|&v| !(0..1_000).contains(&v)) {
        return Err("实体位移余数越界".into());
    }
    Ok((
        ActorRecord {
            id,
            kind,
            pose,
            residency,
            next_turn_ms,
        },
        rem,
    ))
}
