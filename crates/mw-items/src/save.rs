use serde::{Deserialize, Serialize};

use crate::inventory::Inventory;
use crate::item::{DataError, ItemRegistry, ItemStack};

mod file;
pub use file::{
    player_file_from_json, player_file_to_json, player_file_with_progress_from_json,
    player_file_with_progress_to_json, PlayerFileError,
};

const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct SlotData {
    item: String,
    count: u32,
    /// 附加数据，键名到十六进制字节。没有数据时不写这一项。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    data: Option<std::collections::BTreeMap<String, String>>,
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(DIGITS[usize::from(b >> 4)] as char);
        out.push(DIGITS[usize::from(b & 15)] as char);
    }
    out
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 || !text.is_ascii() {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok())
        .collect()
}

#[derive(Serialize, Deserialize)]
pub(crate) struct InventoryData {
    version: u32,
    slots: Vec<Option<SlotData>>,
}

/// 存档只写物品字符串标识，不写运行期编号。
pub fn to_json(reg: &ItemRegistry, inv: &Inventory) -> String {
    let slots = inv
        .slots()
        .iter()
        .map(|s| {
            s.map(|s| SlotData {
                item: reg.get(s.item).key.clone(),
                count: s.count,
                data: s.data.map(|d| {
                    reg.item_data(d)
                        .iter()
                        .map(|(k, v)| (k.clone(), hex(v)))
                        .collect()
                }),
            })
        })
        .collect();
    serde_json::to_string(&InventoryData {
        version: VERSION,
        slots,
    })
    .expect("背包可序列化")
}

/// 未知物品或超过堆叠上限的格视为存档损坏，整体拒绝，避免悄悄丢物品。
pub fn from_json(reg: &ItemRegistry, text: &str) -> Result<Inventory, DataError> {
    let data: InventoryData = serde_json::from_str(text)?;
    if data.version != VERSION {
        return Err(DataError(format!("不支持的背包存档版本 {}", data.version)));
    }
    let mut inv = Inventory::new(data.slots.len());
    for (i, slot) in data.slots.into_iter().enumerate() {
        let Some(s) = slot else { continue };
        let id = reg
            .id(&s.item)
            .ok_or_else(|| DataError(format!("存档含未知物品 {}", s.item)))?;
        if s.count == 0 || s.count > reg.max_stack(id) {
            return Err(DataError(format!("格 {i} 的数量 {} 不合法", s.count)));
        }
        let mut stack = ItemStack::new(id, s.count);
        if let Some(map) = s.data {
            let mut data = crate::data::ItemData::new();
            for (k, v) in map {
                let bytes = unhex(&v)
                    .ok_or_else(|| DataError(format!("格 {i} 的附加数据 {k} 不是十六进制")))?;
                data.insert(k, bytes);
            }
            stack.data = reg.intern_data(data);
        }
        inv.set(i, Some(stack));
    }
    Ok(inv)
}

const PLAYER_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct PlayerData {
    version: u32,
    selected: usize,
    inv: InventoryData,
    upgrades: InventoryData,
    back: InventoryData,
    pack: InventoryData,
    /// 被锁定的背包格；旧存档没有这一项。
    #[serde(default)]
    locked: Vec<usize>,
    /// 副手格；旧存档没有这一项。
    #[serde(default)]
    off: Option<InventoryData>,
    /// 合成格；只在非空时写出，旧存档没有这一项。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    grid: Option<InventoryData>,
    /// 饰品槽；只在非空时写出。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    trinkets: Option<InventoryData>,
    /// 护甲槽；只在非空时写出。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    armor: Option<InventoryData>,
}

fn data_of(reg: &ItemRegistry, inv: &Inventory) -> InventoryData {
    serde_json::from_str(&to_json(reg, inv)).expect("刚写出的背包可读回")
}

fn inv_of(reg: &ItemRegistry, data: &InventoryData) -> Result<Inventory, DataError> {
    from_json(reg, &serde_json::to_string(data).expect("背包可序列化"))
}

/// 玩家的全部随身物品：主背包、升级槽、背部槽、收纳包和手持格。指针上的物品不存。
pub fn player_to_json(reg: &ItemRegistry, p: &crate::PlayerInv) -> String {
    serde_json::to_string(&PlayerData {
        version: PLAYER_VERSION,
        selected: p.selected,
        inv: data_of(reg, &p.inv),
        upgrades: data_of(reg, &p.upgrades),
        back: data_of(reg, &p.back),
        pack: data_of(reg, &p.pack),
        locked: p.locked.clone(),
        off: Some(data_of(reg, &p.off)),
        grid: p
            .grid
            .slots()
            .iter()
            .any(Option::is_some)
            .then(|| data_of(reg, &p.grid)),
        trinkets: p
            .trinkets
            .slots()
            .iter()
            .any(Option::is_some)
            .then(|| data_of(reg, &p.trinkets)),
        armor: p
            .armor
            .slots()
            .iter()
            .any(Option::is_some)
            .then(|| data_of(reg, &p.armor)),
    })
    .expect("玩家物品可序列化")
}

/// 先装回升级槽和背部槽并同步堆叠倍数，再读物品，这样扩容后的数量不会被当作损坏。
pub fn player_from_json(reg: &ItemRegistry, text: &str) -> Result<crate::PlayerInv, DataError> {
    let data: PlayerData = serde_json::from_str(text)?;
    if data.version != PLAYER_VERSION {
        return Err(DataError(format!("不支持的玩家存档版本 {}", data.version)));
    }
    let mut p = crate::PlayerInv::new();
    p.upgrades = inv_of(reg, &data.upgrades)?;
    p.back = inv_of(reg, &data.back)?;
    if p.upgrades.len() != crate::expand::UPGRADE_SLOTS || p.back.len() != 1 {
        return Err(DataError("升级槽或背部槽数量不对".into()));
    }
    p.sync(reg);
    p.inv = inv_of(reg, &data.inv)?;
    p.pack = inv_of(reg, &data.pack)?;
    if p.inv.len() != p.capacity(reg) || p.pack.len() != p.pack_slots(reg) {
        return Err(DataError("背包格数与已装部件不符".into()));
    }
    p.locked = data
        .locked
        .into_iter()
        .filter(|&i| i < p.inv.len())
        .collect();
    if let Some(off) = &data.off {
        p.off = inv_of(reg, off)?;
        if p.off.len() != 1 {
            return Err(DataError("副手格数量不对".into()));
        }
    }
    if let Some(grid) = &data.grid {
        p.grid = inv_of(reg, grid)?;
        if p.grid.len() != crate::player::GRID_SLOTS {
            return Err(DataError("合成格数量不对".into()));
        }
    }
    if let Some(worn) = &data.trinkets {
        p.trinkets = inv_of(reg, worn)?;
        if p.trinkets.len() != crate::player_trinkets::TRINKET_SLOTS {
            return Err(DataError("饰品槽数量不对".into()));
        }
    }
    if let Some(worn) = &data.armor {
        p.armor = inv_of(reg, worn)?;
        if p.armor.len() != crate::armor::ARMOR_SLOTS {
            return Err(DataError("护甲槽数量不对".into()));
        }
    }
    p.select(data.selected);
    Ok(p)
}
