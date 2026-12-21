//! 物品堆的稳定记录：键名加完整附加数据，不含运行期编号。

use mw_items::{ItemData, ItemRegistry, ItemStack};
use mw_runtime::{Reader, ResKey, Writer};

/// 单元格内容的上限，防止损坏数据撑爆内存。
pub(crate) const MAX_FIELDS: usize = 1024;

/// 稳定物品堆记录。数据按键升序。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StackRec {
    /// 稳定物品键。
    pub key: String,
    /// 附加数据，按键升序。
    pub data: Vec<(String, Vec<u8>)>,
    /// 数量。
    pub count: u32,
}

impl StackRec {
    /// 对应的守恒账物品键。
    pub fn res_key(&self) -> ResKey {
        ResKey::new(self.key.clone(), self.data.clone())
    }
}

/// 运行期物品堆转为稳定记录；句柄无效时附加数据按空处理。
pub(crate) fn to_rec(reg: &ItemRegistry, s: ItemStack) -> StackRec {
    let data = s
        .data
        .and_then(|d| reg.try_item_data(d))
        .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default();
    StackRec {
        key: reg.get(s.item).key.clone(),
        data,
        count: s.count,
    }
}

/// 稳定记录还原为运行期物品堆；物品键不在本物品表或数量为零返回 `None`。
pub(crate) fn from_rec(reg: &ItemRegistry, rec: &StackRec) -> Option<ItemStack> {
    if rec.count == 0 {
        return None;
    }
    let item = reg.id(&rec.key)?;
    let data: ItemData = rec.data.iter().cloned().collect();
    Some(ItemStack {
        item,
        count: rec.count,
        data: reg.intern_data(data),
    })
}

/// 堆的稳定物品键，不含数量。
pub(crate) fn res_key(reg: &ItemRegistry, s: ItemStack) -> ResKey {
    to_rec(reg, s).res_key()
}

pub(crate) fn write_rec(w: &mut Writer, rec: &StackRec) {
    w.str(&rec.key).u32(rec.count).u32(rec.data.len() as u32);
    for (k, v) in &rec.data {
        w.str(k).bytes(v);
    }
}

pub(crate) fn read_rec(r: &mut Reader<'_>) -> Result<StackRec, String> {
    let key = r.str()?.to_string();
    let count = r.u32()?;
    let n = r.u32()? as usize;
    if key.is_empty() || count == 0 || n > MAX_FIELDS {
        return Err("物品记录无效".into());
    }
    let mut data = Vec::with_capacity(n.min(16));
    for _ in 0..n {
        let k = r.str()?.to_string();
        data.push((k, r.bytes()?.to_vec()));
    }
    if data.windows(2).any(|p| p[0].0 >= p[1].0) {
        return Err("附加数据键未升序或重复".into());
    }
    Ok(StackRec { key, data, count })
}

pub(crate) fn write_opt(w: &mut Writer, rec: Option<&StackRec>) {
    match rec {
        None => {
            w.u8(0);
        }
        Some(r) => {
            w.u8(1);
            write_rec(w, r);
        }
    }
}

pub(crate) fn read_opt(r: &mut Reader<'_>) -> Result<Option<StackRec>, String> {
    match r.u8()? {
        0 => Ok(None),
        1 => read_rec(r).map(Some),
        _ => Err("可选物品标记无效".into()),
    }
}
