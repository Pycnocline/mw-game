//! 名称表、整帧正文和差量各自的编码。整帧正文不含名称表，由发布端决定带不带。
use super::super::wire;
use super::{Scene, HEADER};
use anyhow::Result;
use mw_wire::{
    encode_delta, encode_entities, encode_full, encode_item_table, encode_table, try_seal,
    ChunkDelta, EntityDelta, EntityOp, ItemTableUpdate, Kind, TableUpdate, WIRE_VERSION,
};
use mw_world::{BlockId, NameTable};

fn frame(out: &mut Vec<u8>, kind: Kind, payload: &[u8]) -> Result<()> {
    let bytes = wire(try_seal(WIRE_VERSION, kind, payload))?;
    out.extend((bytes.len() as u32).to_le_bytes());
    out.extend(bytes);
    Ok(())
}

/// 完整的方块与物品名称表帧。物品表为空时不发。
pub(in crate::sync) fn table_frames(blocks: &NameTable, items: &NameTable) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    push_tables(&mut out, (blocks, 0), (items, 0), true)?;
    Ok(out)
}

fn push_tables(
    out: &mut Vec<u8>,
    (blocks, base_blocks): (&NameTable, usize),
    (items, base_items): (&NameTable, usize),
    whole: bool,
) -> Result<()> {
    if whole || blocks.names().len() > base_blocks {
        let table = TableUpdate {
            base_len: base_blocks as u32,
            names: blocks.names()[base_blocks..].to_vec(),
        };
        frame(out, Kind::Table, &encode_table(&table))?;
    }
    if items.names().len() > base_items {
        let table = ItemTableUpdate {
            base_len: base_items as u32,
            names: items.names()[base_items..].to_vec(),
        };
        frame(out, Kind::ItemTable, &encode_item_table(&table))?;
    }
    Ok(())
}

fn push_entities(out: &mut Vec<u8>, s: &Scene, old: Option<&Scene>) -> Result<()> {
    let changes = EntityDelta {
        base_rev: old.map_or(0, |p| p.revision),
        new_rev: s.revision,
        ops: entity_ops(s, old),
    };
    frame(out, Kind::Entity, &encode_entities(&changes))
}

pub(super) fn encode_full_scene(s: &Scene) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    if let Some(tones) = &s.tones {
        frame(&mut out, Kind::WaterTones, tones)?;
    }
    let chunk = encode_full(s.pos, s.revision, &s.chunk, &|b: BlockId| b.0);
    frame(&mut out, Kind::ChunkFull, &chunk)?;
    push_entities(&mut out, s, None)?;
    Ok(out)
}

/// 对同一整帧的差量，前面留出长度和标签的位置。每对都是（新，旧）。
pub(super) fn encode_diff(
    (s, base): (&Scene, &Scene),
    (blocks, old_blocks): (&NameTable, &NameTable),
    (items, old_items): (&NameTable, &NameTable),
) -> Result<Vec<u8>> {
    let mut out = vec![0; HEADER];
    let (from_blocks, from_items) = (old_blocks.names().len(), old_items.names().len());
    push_tables(&mut out, (blocks, from_blocks), (items, from_items), false)?;
    let diff = ChunkDelta {
        pos: s.pos,
        base_rev: base.revision,
        new_rev: s.revision,
        runs: mw_wire::diff(&base.chunk, &s.chunk, &|b: BlockId| b.0),
    };
    frame(&mut out, Kind::ChunkDelta, &encode_delta(&diff))?;
    push_entities(&mut out, s, Some(base))?;
    Ok(out)
}

fn entity_ops(s: &Scene, old: Option<&Scene>) -> Vec<EntityOp> {
    let mut ops = Vec::new();
    if let Some(base) = old {
        for (&id, e) in &base.entities {
            if s.entities.get(&id).is_none_or(|n| n.kind != e.kind) {
                ops.push(EntityOp::Despawn { id });
            }
        }
    }
    for (&id, e) in &s.entities {
        if let Some(prev) = old
            .and_then(|b| b.entities.get(&id))
            .filter(|p| p.kind == e.kind)
        {
            if e.pos != prev.pos {
                ops.push(EntityOp::Move { id, pos: e.pos });
            }
            if e.data != prev.data {
                ops.push(EntityOp::Data {
                    id,
                    data: e.data.clone(),
                });
            }
        } else {
            ops.push(EntityOp::Spawn {
                id,
                kind: e.kind,
                pos: e.pos,
                data: e.data.clone(),
            });
        }
    }
    ops
}
