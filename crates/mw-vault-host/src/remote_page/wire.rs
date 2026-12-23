//! 库网窗口页的网络编码。

use super::*;

impl RemotePage {
    /// 这一页自成窗口（或只是一句提示），不需要终端的库存清单。
    pub fn stands_alone(&self) -> bool {
        !matches!(self, Self::Encoder { .. } | Self::Providers(_))
    }

    pub(crate) fn write(&self, w: &mut Writer) {
        match self {
            Self::Cabinet(c) => c.write(w),
            Self::Port { fluid, item } => {
                w.u32(4).bytes(fluid.as_bytes()).bytes(item.as_bytes());
            }
            Self::Bulk {
                layers,
                item,
                used,
                cap,
                void_overflow,
            } => {
                w.u32(6).u32(*layers).bytes(item.as_bytes());
                w.u64(*used).u64(*cap).u32(u32::from(*void_overflow));
            }
            Self::Signal {
                item,
                target,
                level,
            } => {
                w.u32(5).bytes(item.as_bytes()).u32(*target).u32(*level);
            }
            Self::Drive(disks) => {
                w.u32(0).u32(disks.len() as u32);
                for disk in disks {
                    w.u32(u32::from(disk.is_some()));
                    if let Some(d) = disk {
                        w.bytes(d.item.as_bytes())
                            .u64(d.used)
                            .u64(d.cap)
                            .u32(u32::from(d.fluid));
                    }
                }
            }
            Self::Encoder { blanks } => {
                w.u32(1).u64(*blanks);
            }
            Self::Providers(groups) => {
                w.u32(2).u32(groups.len().min(MAX_GROUPS) as u32);
                for g in groups.iter().take(MAX_GROUPS) {
                    for c in g.pos {
                        w.u32(c as u32);
                    }
                    w.bytes(g.block.as_bytes()).u32(g.cards.len() as u32);
                    for card in &g.cards {
                        w.u32(u32::from(card.is_some()));
                        if let Some(c) = card {
                            put_named(w, &c.inputs);
                            put_named(w, &c.outputs);
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn read(r: &mut Reader<'_>) -> Result<Self, String> {
        Ok(match r.u32()? {
            0 => Self::Drive(
                (0..count(r, MAX_PARTS)?)
                    .map(|_| {
                        if r.u32()? == 0 {
                            return Ok(None);
                        }
                        Ok(Some(RemoteDisk {
                            item: text(r)?,
                            used: r.u64()?,
                            cap: r.u64()?,
                            fluid: r.u32()? != 0,
                        }))
                    })
                    .collect::<Result<_, String>>()?,
            ),
            1 => Self::Encoder { blanks: r.u64()? },
            2 => {
                let mut groups = Vec::new();
                for _ in 0..count(r, MAX_GROUPS)? {
                    let pos = [r.u32()? as i32, r.u32()? as i32, r.u32()? as i32];
                    let block = text(r)?;
                    let mut cards = Vec::new();
                    for _ in 0..count(r, MAX_PARTS)? {
                        cards.push(match r.u32()? {
                            0 => None,
                            _ => Some(RemoteCard {
                                inputs: get_named(r)?,
                                outputs: get_named(r)?,
                            }),
                        });
                    }
                    groups.push(RemoteProvider { pos, block, cards });
                }
                Self::Providers(groups)
            }
            3 => Self::Cabinet(RemoteCabinet::read(r)?),
            4 => Self::Port {
                fluid: text(r)?,
                item: text(r)?,
            },
            5 => Self::Signal {
                item: text(r)?,
                target: r.u32()?,
                level: r.u32()?,
            },
            6 => Self::Bulk {
                layers: r.u32()?,
                item: text(r)?,
                used: r.u64()?,
                cap: r.u64()?,
                void_overflow: r.u32()? != 0,
            },
            _ => return Err("未知库网窗口".into()),
        })
    }
}
