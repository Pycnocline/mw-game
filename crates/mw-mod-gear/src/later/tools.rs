//! 鹤嘴锄与重劈刀：组装、磨损、挖掘类别、拆解熔炼、铸模、近战位、样板箱与属性提示。

use super::tools_state::{chest_universe, melee_key, tip_text, tool_of, LaterEntry};
use crate::commands::{ensure_end, next_num, Parts};
use crate::system::GearSystem;
use mw_gear::tools_modular_tools_2::MATERIALS;
use mw_gear::tools_modular_tools_later::{
    mattock_can_dig, DigClass, LaterShape, Melee, MoldError, ShardError,
};
use mw_gear::{break_time_ms, Shape, ToolParts, ToolState};

pub(crate) use super::tools_state::{view, ToolsLater};
pub use super::tools_state::{LaterToolView, ToolsLaterView};

const OPS: [&str; 10] = [
    "later_tip",
    "later_craft",
    "later_use",
    "later_dig",
    "later_dismantle",
    "shard_smelt",
    "mold_press",
    "blade_cast",
    "melee_equip",
    "chest_put",
];

pub(crate) fn handles(op: &str) -> bool {
    OPS.contains(&op)
}

fn shape_of(key: &str) -> Result<LaterShape, String> {
    LaterShape::ALL
        .into_iter()
        .find(|s| s.key() == key)
        .ok_or_else(|| format!("未知后期形状：{key}"))
}

fn entry(t: &mut ToolsLater, id: u32) -> Result<&mut LaterEntry, String> {
    t.tools
        .get_mut(&id)
        .ok_or_else(|| "指定后期工具不存在".into())
}

pub(crate) fn exec(
    sys: &mut GearSystem,
    op: &str,
    parts: &mut Parts<'_>,
) -> Result<Vec<u8>, String> {
    let table = &sys.table;
    let t = &mut sys.later.tools;
    let out = match op {
        "later_tip" => {
            let id: u32 = next_num(parts, "id")?;
            ensure_end(parts)?;
            return tip_text(t, table, id).map(String::into_bytes);
        }
        "later_craft" => {
            let id: u32 = next_num(parts, "id")?;
            let shape = shape_of(parts.next().ok_or("缺少工具形状")?)?;
            let mut p = ToolParts {
                shape: Shape::Pickaxe,
                blade: parts.next().ok_or("缺少刃部材料")?.to_string(),
                handle: parts.next().ok_or("缺少握柄材料")?.to_string(),
                binding: parts.next().ok_or("缺少箍件材料")?.to_string(),
            };
            ensure_end(parts)?;
            if t.tools.contains_key(&id) {
                return Err("后期工具编号已存在".into());
            }
            if !MATERIALS.contains(&p.blade.as_str()) || p.stats(table).is_none() {
                return Err("工具部件材料不存在或不可作为刃部、握柄".into());
            }
            p.shape = Shape::Pickaxe; // 性能公式相同，形状只记在条目里
            let state = ToolState::new(p);
            t.tools.insert(id, LaterEntry { shape, state });
            Vec::new()
        }
        "later_use" => {
            let id: u32 = next_num(parts, "id")?;
            let wear: u32 = next_num(parts, "wear")?;
            ensure_end(parts)?;
            if wear == 0 {
                return Err("磨损量必须大于 0".into());
            }
            let e = entry(t, id)?;
            let dur = tool_of(e)
                .stats(table)
                .ok_or("工具材料数据无效")?
                .durability;
            e.state.use_once(dur, wear);
            e.state.remaining(dur).to_le_bytes().to_vec()
        }
        "later_dig" => {
            let id: u32 = next_num(parts, "id")?;
            let class = match parts.next().ok_or("缺少方块类别")? {
                "dirt" => DigClass::Dirt,
                "sand" => DigClass::Sand,
                "gravel" => DigClass::Gravel,
                "wood" => DigClass::Wood,
                "rock" => DigClass::Rock,
                other => return Err(format!("未知方块类别：{other}")),
            };
            let level: u8 = next_num(parts, "level")?;
            let value: u32 = next_num(parts, "value")?;
            ensure_end(parts)?;
            let e = entry(t, id)?;
            if e.shape != LaterShape::Mattock || !mattock_can_dig(class) {
                return Err("只有鹤嘴锄能挖土、沙、砾与木类，岩石不行".into());
            }
            let stats = tool_of(e).stats(table).ok_or("工具材料数据无效")?;
            if value == 0 || !e.state.can_mine(&stats, level) {
                return Err("工具已损坏、硬度等级不足或方块值为 0".into());
            }
            e.state.use_once(stats.durability, 1);
            break_time_ms(value, stats.efficiency)
                .to_le_bytes()
                .to_vec()
        }
        "later_dismantle" => {
            let id: u32 = next_num(parts, "id")?;
            ensure_end(parts)?;
            let e = entry(t, id)?;
            let dur = tool_of(e)
                .stats(table)
                .ok_or("工具材料数据无效")?
                .durability;
            let broken = e.state.is_broken(dur);
            let p = e.state.parts.clone();
            for m in [&p.blade, &p.handle, &p.binding] {
                t.shards.dismantle(m, broken).map_err(|e| match e {
                    ShardError::NotBroken => "只能拆解已损坏的工具".to_string(),
                })?;
            }
            t.tools.remove(&id);
            Vec::new()
        }
        "shard_smelt" => {
            let material = parts.next().ok_or("缺少材料")?.to_string();
            ensure_end(parts)?;
            if table.get(&material).is_none() {
                return Err("材料不存在".into());
            }
            t.shards
                .smelt(&mut t.pool, &material)
                .to_le_bytes()
                .to_vec()
        }
        "mold_press" => {
            let shape = shape_of(parts.next().ok_or("缺少形状")?)?;
            let wood: u8 = next_num(parts, "has_wood")?;
            ensure_end(parts)?;
            let made = t
                .molds
                .press(shape, wood == 1)
                .map_err(|_| "首次压模需要一个同形状的木部件".to_string())?;
            vec![u8::from(made)]
        }
        "blade_cast" => {
            let material = parts.next().ok_or("缺少材料")?.to_string();
            let shape = shape_of(parts.next().ok_or("缺少形状")?)?;
            ensure_end(parts)?;
            t.molds
                .cast_blade(&mut t.pool, &material, shape)
                .map_err(|e| match e {
                    MoldError::NeedWoodPart => "需要木部件".to_string(),
                    MoldError::NoMold => "该形状还没有铸模".to_string(),
                    MoldError::NotCastable => "手工成形的材料不走浇铸".to_string(),
                    MoldError::Insufficient => "熔池里的液体不足一个部件".to_string(),
                })?;
            Vec::new()
        }
        "melee_equip" => {
            let m = match parts.next().ok_or("缺少近战武器")? {
                "sword" => Melee::Sword,
                "spear" => Melee::Spear,
                "cleaver" => Melee::Cleaver,
                other => return Err(format!("未知近战武器：{other}")),
            };
            ensure_end(parts)?;
            t.melee
                .equip(m)
                .map(melee_key)
                .unwrap_or("")
                .as_bytes()
                .to_vec()
        }
        _ => {
            let id = parts.next().ok_or("缺少标识")?;
            ensure_end(parts)?;
            if !chest_universe().iter().any(|u| u == id) || !t.chest.insert(id) {
                return Err("样板箱只接已知的纸样与铸模".into());
            }
            Vec::new()
        }
    };
    sys.dirty = true;
    Ok(out)
}
