use crate::{
    codec::{bytes, coords, put, Input},
    WireError,
    WireError::*,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntityOp {
    Spawn {
        id: u64,
        kind: u16,
        pos: [i32; 3],
        data: Vec<u8>,
    },
    Move {
        id: u64,
        pos: [i32; 3],
    },
    Data {
        id: u64,
        data: Vec<u8>,
    },
    Despawn {
        id: u64,
    },
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityDelta {
    pub base_rev: u64,
    pub new_rev: u64,
    pub ops: Vec<EntityOp>,
}

pub fn encode_entities(d: &EntityDelta) -> Vec<u8> {
    let mut out = Vec::new();
    for n in [d.base_rev, d.new_rev, d.ops.len() as u64] {
        put(&mut out, n)
    }
    for op in &d.ops {
        match op {
            EntityOp::Spawn {
                id,
                kind,
                pos,
                data,
            } => {
                out.push(0);
                put(&mut out, *id);
                put(&mut out, (*kind).into());
                coords(&mut out, *pos);
                bytes(&mut out, data);
            }
            EntityOp::Move { id, pos } => {
                out.push(1);
                put(&mut out, *id);
                coords(&mut out, *pos);
            }
            EntityOp::Data { id, data } => {
                out.push(2);
                put(&mut out, *id);
                bytes(&mut out, data);
            }
            EntityOp::Despawn { id } => {
                out.push(3);
                put(&mut out, *id);
            }
        }
    }
    out
}
pub fn decode_entities(payload: &[u8]) -> Result<EntityDelta, WireError> {
    let mut input = Input::new(payload)?;
    let base_rev = input.num()?;
    let new_rev = input.next_rev(base_rev)?;
    let count = input.small()? as usize;
    if count > input.0.len() / 2 {
        return Err(Truncated);
    }
    let mut ops = Vec::new();
    for _ in 0..count {
        let tag = input.byte()?;
        let id = input.num()?;
        ops.push(match tag {
            0 => EntityOp::Spawn {
                id,
                kind: input.num()?.try_into().map_err(|_| BadVarint)?,
                pos: input.coords()?,
                data: input.bytes()?.to_vec(),
            },
            1 => EntityOp::Move {
                id,
                pos: input.coords()?,
            },
            2 => EntityOp::Data {
                id,
                data: input.bytes()?.to_vec(),
            },
            3 => EntityOp::Despawn { id },
            _ => return Err(BadKind(tag)),
        })
    }
    input.end()?;
    Ok(EntityDelta {
        base_rev,
        new_rev,
        ops,
    })
}
