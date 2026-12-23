//! 盘架状态的字节编码。物品按名称存，增删物品不会让旧存档错位；
//! 名称查不到的物品读档时丢弃并计数，不让整个存档失败。

use mw_vault::media::{Limits, Medium, Store};
use mw_vault::Key;
use mw_world::BlockPos;

use crate::racks::{medium_code, Racks, SLOTS};

const VERSION: u8 = 1;

struct Out(Vec<u8>);

impl Out {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn str(&mut self, s: &str) {
        self.u32(s.len() as u32);
        self.0.extend_from_slice(s.as_bytes());
    }
}

struct In<'a>(&'a [u8]);

impl In<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        if self.0.len() < n {
            return Err("数据被截断".into());
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn str(&mut self) -> Result<String, String> {
        let n = self.u32()? as usize;
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| "名称不是文本".to_string())
    }
}

fn write_disk(o: &mut Out, d: &Store, name_of: &dyn Fn(Key) -> Option<String>) {
    o.u8(medium_code(d.medium));
    o.u32(d.limits.kinds);
    o.u64(d.limits.total);
    o.u8(d.priority as u8);
    o.u8(u8::from(d.read_only) | u8::from(d.void_overflow) << 1);
    // 液体的键是工厂的液体编号，原样记；物品记登记名。
    let named = |k: Key| match d.medium {
        Medium::Item => name_of(k).map(|n| (k, n)),
        Medium::Fluid => Some((k, k.to_string())),
    };
    let wl: Vec<_> = d
        .whitelist
        .iter()
        .flatten()
        .filter_map(|&k| named(k))
        .collect();
    o.u8(u8::from(d.whitelist.is_some()));
    o.u32(wl.len() as u32);
    for (_, n) in &wl {
        o.str(n);
    }
    let items: Vec<_> = d
        .contents()
        .filter_map(|(k, n)| named(k).map(|x| (x.1, n)))
        .collect();
    o.u32(items.len() as u32);
    for (n, c) in &items {
        o.str(n);
        o.u64(*c);
    }
}

fn read_disk(
    i: &mut In,
    key_of: &dyn Fn(&str) -> Option<Key>,
    dropped: &mut usize,
) -> Result<Store, String> {
    let medium = match i.u8()? {
        0 => Medium::Item,
        1 => Medium::Fluid,
        _ => return Err("介质不认识".into()),
    };
    let limits = Limits {
        kinds: i.u32()?,
        total: i.u64()?,
    };
    let mut disk = Store::new(medium, limits).with_priority(i.u8()? as i8);
    let flags = i.u8()?;
    disk.read_only = flags & 1 != 0;
    let void = flags & 2 != 0;
    let key_of = |n: &str| match medium {
        Medium::Item => key_of(n),
        Medium::Fluid => n.parse().ok(),
    };
    let has_wl = i.u8()? != 0;
    let mut wl = Vec::new();
    for _ in 0..i.u32()? {
        match key_of(&i.str()?) {
            Some(k) => wl.push(k),
            None => *dropped += 1,
        }
    }
    if has_wl {
        disk = disk.with_whitelist(wl);
    }
    for _ in 0..i.u32()? {
        let (name, n) = (i.str()?, i.u64()?);
        match key_of(&name) {
            Some(k) => {
                disk.insert(k, n);
            }
            None => *dropped += 1,
        }
    }
    // 内容读完才打开，否则超过容量的旧内容会在读档时被销毁。
    // 指定的物品查不到时也保持关闭。
    disk.void_overflow = void && disk.whitelist.as_ref().is_none_or(|w| !w.is_empty());
    Ok(disk)
}

/// 把一张盘的内容编成字节，随盘物品携带。名称查不到的条目跳过。
pub fn encode_disk(disk: &Store, name_of: &dyn Fn(Key) -> Option<String>) -> Vec<u8> {
    let mut o = Out(vec![VERSION]);
    write_disk(&mut o, disk, name_of);
    o.0
}

/// 读回一张盘，同时返回因名称查不到而丢弃的条目数。
pub fn decode_disk(
    bytes: &[u8],
    key_of: &dyn Fn(&str) -> Option<Key>,
) -> Result<(Store, usize), String> {
    let mut i = In(bytes);
    if i.u8()? != VERSION {
        return Err("盘存档版本不认识".into());
    }
    let mut dropped = 0;
    let disk = read_disk(&mut i, key_of, &mut dropped)?;
    Ok((disk, dropped))
}

impl Racks {
    /// 编码全部盘架。`name_of` 把物品编号换成名称，没有名称的条目跳过。
    pub fn save(&self, name_of: &dyn Fn(Key) -> Option<String>) -> Vec<u8> {
        let mut o = Out(vec![VERSION]);
        o.u32(self.raw().len() as u32);
        for (pos, slots) in self.raw() {
            for v in [pos.x, pos.y, pos.z] {
                o.u32(v as u32);
            }
            write_rack(&mut o, slots, name_of);
        }
        o.0
    }

    /// 读回盘架，覆盖现有内容。返回因名称查不到而丢弃的物品条目数。
    pub fn load(
        &mut self,
        bytes: &[u8],
        key_of: &dyn Fn(&str) -> Option<Key>,
    ) -> Result<usize, String> {
        let mut i = In(bytes);
        if i.u8()? != VERSION {
            return Err("盘架存档版本不认识".into());
        }
        let mut dropped = 0;
        let mut fresh = Racks::new();
        for _ in 0..i.u32()? {
            let pos = BlockPos::new(i.u32()? as i32, i.u32()? as i32, i.u32()? as i32);
            read_rack(&mut i, pos, &mut fresh, key_of, &mut dropped)?;
        }
        *self = fresh;
        Ok(dropped)
    }

    /// 每个盘架一条 `(位置, 字节)`，供按页保存。内容与 [`Racks::save`] 里的同一盘架段相同。
    pub fn entries(&self, name_of: &dyn Fn(Key) -> Option<String>) -> Vec<(BlockPos, Vec<u8>)> {
        let one = |(pos, slots): (&BlockPos, &Slots)| {
            let mut o = Out(vec![VERSION]);
            write_rack(&mut o, slots, name_of);
            (*pos, o.0)
        };
        self.raw().iter().map(one).collect()
    }

    /// [`Racks::entries`] 的逆，覆盖现有内容。任何一条读不出时保持原样。
    pub fn load_entries(
        &mut self,
        entries: &[(BlockPos, Vec<u8>)],
        key_of: &dyn Fn(&str) -> Option<Key>,
    ) -> Result<usize, String> {
        let mut dropped = 0;
        let mut fresh = Racks::new();
        for (pos, bytes) in entries {
            let mut i = In(bytes);
            if i.u8()? != VERSION {
                return Err("盘架存档版本不认识".into());
            }
            read_rack(&mut i, *pos, &mut fresh, key_of, &mut dropped)?;
            if !i.0.is_empty() {
                return Err("盘架记录末尾有多余字节".into());
            }
        }
        *self = fresh;
        Ok(dropped)
    }
}

type Slots = [Option<Store>; SLOTS];

fn write_rack(o: &mut Out, slots: &Slots, name_of: &dyn Fn(Key) -> Option<String>) {
    o.u8(slots.iter().flatten().count() as u8);
    for (i, disk) in slots.iter().enumerate() {
        let Some(d) = disk else { continue };
        o.u8(i as u8);
        write_disk(o, d, name_of);
    }
}

fn read_rack(
    i: &mut In,
    pos: BlockPos,
    into: &mut Racks,
    key_of: &dyn Fn(&str) -> Option<Key>,
    dropped: &mut usize,
) -> Result<(), String> {
    for _ in 0..i.u8()? {
        let slot = usize::from(i.u8()?);
        let disk = read_disk(i, key_of, dropped)?;
        if slot >= SLOTS || into.insert(pos, slot, disk).is_err() {
            return Err("盘位重复或越界".into());
        }
    }
    Ok(())
}
