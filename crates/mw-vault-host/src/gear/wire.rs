//! 盘和卡操作的字节格式。命令与崩溃重放的日志共用。

use super::{Carried, DraftNames, GearOp};
use mw_save::{Reader, Writer};

/// 附加数据最多几项，单项最大字节数。
const MAX_ENTRIES: u32 = 64;
const MAX_VALUE: usize = 1 << 20;
const MAX_NAME: usize = 64;

fn put_str(w: &mut Writer, s: &str) {
    w.bytes(s.as_bytes());
}

fn get_str(r: &mut Reader<'_>) -> Result<String, String> {
    let b = r.bytes()?;
    if b.len() > MAX_NAME {
        return Err("名称过长".into());
    }
    String::from_utf8(b.to_vec()).map_err(|e| e.to_string())
}

fn put_carried(w: &mut Writer, c: &Carried) {
    put_str(w, &c.item);
    w.u32(c.data.len() as u32);
    for (k, v) in &c.data {
        put_str(w, k);
        w.bytes(v);
    }
}

fn get_carried(r: &mut Reader<'_>) -> Result<Carried, String> {
    let item = get_str(r)?;
    let n = r.u32()?;
    if n > MAX_ENTRIES {
        return Err("附加数据过多".into());
    }
    let mut data = Vec::new();
    for _ in 0..n {
        let k = get_str(r)?;
        let v = r.bytes()?;
        if v.len() > MAX_VALUE {
            return Err("附加数据过大".into());
        }
        data.push((k, v.to_vec()));
    }
    Ok(Carried { item, data })
}

fn put_cells(w: &mut Writer, cells: &[Option<(String, u32)>]) {
    for c in cells {
        match c {
            None => {
                w.u32(0);
            }
            Some((name, n)) => {
                w.u32(*n);
                put_str(w, name);
            }
        }
    }
}

fn get_cells<const N: usize>(r: &mut Reader<'_>) -> Result<[Option<(String, u32)>; N], String> {
    let mut out = [const { None }; N];
    for c in &mut out {
        let n = r.u32()?;
        if n > crate::MAX_MOVE_QTY {
            return Err("摆放数量超限".into());
        }
        if n > 0 {
            *c = Some((get_str(r)?, n));
        }
    }
    Ok(out)
}

fn put_pos(w: &mut Writer, p: &[i32; 3]) {
    for c in p {
        w.u32(*c as u32);
    }
}

fn get_pos(r: &mut Reader<'_>) -> Result<[i32; 3], String> {
    Ok([r.u32()? as i32, r.u32()? as i32, r.u32()? as i32])
}

fn get_slot(r: &mut Reader<'_>) -> Result<u16, String> {
    u16::try_from(r.u32()?).map_err(|_| "背包格序号超限".into())
}

fn get_card(r: &mut Reader<'_>) -> Result<u8, String> {
    u8::try_from(r.u32()?).map_err(|_| "位置序号超限".into())
}

impl GearOp {
    pub(crate) fn write(&self, w: &mut Writer) {
        match self {
            Self::RackInsert { slot, bay, disk } => {
                w.u32(0).u32(u32::from(*slot)).u32(u32::from(*bay));
                put_carried(w, disk);
            }
            Self::RackEject { bay } => {
                w.u32(1).u32(u32::from(*bay));
            }
            Self::CardWrite { draft, blank } => {
                w.u32(2).u32(u32::from(draft.processing));
                put_cells(w, &draft.inputs);
                put_cells(w, &draft.outputs);
                w.u32(blank.map_or(u32::MAX, u32::from));
            }
            Self::CardInsert {
                provider,
                card,
                slot,
                stack,
            } => {
                w.u32(3);
                put_pos(w, provider);
                w.u32(u32::from(*card)).u32(u32::from(*slot));
                put_carried(w, stack);
            }
            Self::CardEject { provider, card } => {
                w.u32(4);
                put_pos(w, provider);
                w.u32(u32::from(*card));
            }
            Self::CabinetClick { socket, slot, part } => {
                w.u32(5).u32(u32::from(*socket));
                w.u32(slot.map_or(u32::MAX, u32::from));
                put_carried(w, part);
            }
            Self::BulkLock { item } => {
                w.u32(6);
                put_str(w, item.as_deref().unwrap_or(""));
            }
            Self::PortFluid => {
                w.u32(7);
            }
            Self::PortItem { item } => {
                w.u32(8);
                put_str(w, item);
            }
            Self::BulkVoid => {
                w.u32(9);
            }
        }
    }

    pub(crate) fn read(r: &mut Reader<'_>) -> Result<Self, String> {
        Ok(match r.u32()? {
            0 => Self::RackInsert {
                slot: get_slot(r)?,
                bay: get_card(r)?,
                disk: get_carried(r)?,
            },
            1 => Self::RackEject { bay: get_card(r)? },
            2 => {
                let processing = match r.u32()? {
                    0 => false,
                    1 => true,
                    _ => return Err("加工标记无效".into()),
                };
                let inputs = get_cells(r)?;
                let outputs = get_cells(r)?;
                let blank = match r.u32()? {
                    u32::MAX => None,
                    n => Some(u16::try_from(n).map_err(|_| "背包格序号超限")?),
                };
                Self::CardWrite {
                    draft: Box::new(DraftNames {
                        processing,
                        inputs,
                        outputs,
                    }),
                    blank,
                }
            }
            3 => Self::CardInsert {
                provider: get_pos(r)?,
                card: get_card(r)?,
                slot: get_slot(r)?,
                stack: get_carried(r)?,
            },
            4 => Self::CardEject {
                provider: get_pos(r)?,
                card: get_card(r)?,
            },
            5 => {
                let socket = get_card(r)?;
                let slot = match r.u32()? {
                    u32::MAX => None,
                    n => Some(u16::try_from(n).map_err(|_| "背包格序号超限")?),
                };
                Self::CabinetClick {
                    socket,
                    slot,
                    part: get_carried(r)?,
                }
            }
            6 => Self::BulkLock {
                item: Some(get_str(r)?).filter(|s| !s.is_empty()),
            },
            7 => Self::PortFluid,
            8 => Self::PortItem { item: get_str(r)? },
            9 => Self::BulkVoid,
            _ => return Err("未知盘卡操作".into()),
        })
    }
}
