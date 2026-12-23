//! 储罐内容的存档：一个域，位置加容量、液体种类和量。读不出的域保持读档前的样子。

use super::tanks::Tanks;
use mw_logistics::store::Tank;
use mw_runtime::{read_records, write_records, Reader, StateStore};
use mw_world::{put_pos, BlockPos};

const VERSION: u8 = 1;
const DOMAIN: &str = "tanks";

fn records(t: &Tanks) -> Vec<(BlockPos, Vec<u8>)> {
    let mut records = Vec::new();
    for (p, tank) in t.all() {
        let mut out = Vec::new();
        put_pos(&mut out, *p);
        let tank = tank.read().unwrap_or_else(|e| e.into_inner());
        let (fluid, amount) = tank.contents().unwrap_or((0, 0));
        for v in [tank.capacity(), fluid, amount] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        records.push((*p, out));
    }
    records
}

fn decode(bytes: &[u8]) -> Result<Vec<(BlockPos, Tank)>, String> {
    let mut r = Reader::new(bytes);
    if r.u8()? != VERSION {
        return Err("储罐存档版本不认识".into());
    }
    let n = r.u32()?;
    let mut out = Vec::new();
    for _ in 0..n {
        let pos = r.pos()?;
        let (cap, fluid, amount) = (r.u32()?, r.u32()?, r.u32()?);
        if cap == 0 {
            return Err("储罐存档里的容量不合理".into());
        }
        let mut tank = Tank::new(cap);
        tank.restore((amount > 0).then_some((fluid, amount)));
        out.push((pos, tank));
    }
    if !r.is_empty() {
        return Err("储罐存档末尾有多余的字节".into());
    }
    Ok(out)
}

impl Tanks {
    /// 把储罐状态按空间页写进存储，返回失败的域和原因。
    pub fn save_state(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let records = records(self);
        write_records(store, DOMAIN, VERSION, &records, &mut self.pages)
            .err()
            .map(|e| format!("{DOMAIN}：{e}"))
            .into_iter()
            .collect()
    }

    /// 从存储还原储罐状态，返回失败的域和原因。读不出的域保持原样。
    pub fn load_state(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let loaded = read_records(store, DOMAIN, &mut self.pages)
            .map_err(|e| e.to_string())
            .and_then(|bytes| bytes.map_or(Ok(Vec::new()), |b| decode(&b)));
        match loaded {
            Ok(tanks) => {
                for (pos, tank) in tanks {
                    self.restore(pos, tank);
                }
                Vec::new()
            }
            Err(e) => vec![format!("{DOMAIN}：{e}")],
        }
    }
}
