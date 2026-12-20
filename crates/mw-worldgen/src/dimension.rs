//! 维度表：存档元数据里每个维度各一份生成器钉选与出生点。
//!
//! 主维度 [`MAIN_ID`] 继续使用旧的 `generator.version`、`generator.preset` 记录和元数据的 `spawn`，
//! 因此只有主维度的存档与旧版逐字节相同，旧程序照常读写。额外维度由 `dimensions` 记录列出（空格分隔、
//! 顺序固定），每个维度的字段写成 `dim.<FileSlug>.generator.version`、`.generator.preset`、`.spawn`。
//! 本模块只含纯数据与记录编解码，不认识任何玩法，也不决定哪些维度存在。

use crate::versioning::{read_pin, write_pin, GeneratorPin, RECORD_GENERATOR_PRESET};
use std::collections::BTreeMap;

/// 主维度的 `DimensionId`。
pub const MAIN_ID: &str = "base:overworld";

/// 元数据记录键：额外维度的 `DimensionId` 列表，空格分隔，不含主维度。
pub const RECORD_DIMENSIONS: &str = "dimensions";

/// 稳定维度标识 `<命名空间>:<名称>`，两段都非空且只含 `[a-z0-9_]`。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DimensionId(String);

impl DimensionId {
    /// 解析并校验。
    pub fn parse(text: &str) -> Result<Self, String> {
        let part = |p: &str| {
            !p.is_empty()
                && p.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        };
        match text.split_once(':') {
            Some((ns, name)) if part(ns) && part(name) => Ok(Self(text.to_owned())),
            _ => Err(format!("无效的维度标识：{text}")),
        }
    }
    /// 主维度。
    pub fn main() -> Self {
        Self(MAIN_ID.to_owned())
    }
    /// 是否主维度。
    pub fn is_main(&self) -> bool {
        self.0 == MAIN_ID
    }
    /// 标识文本。
    pub fn as_str(&self) -> &str {
        &self.0
    }
    /// 磁盘名：`:` 换成 `-`，与 `mw-save` 清单里的 `FileSlug` 一致。
    pub fn file_slug(&self) -> String {
        self.0.replace(':', "-")
    }
}

/// 一个维度的定义：生成器钉选与出生点。环境、矿床表等由后续步骤并入。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DimensionDef {
    /// 维度标识。
    pub id: DimensionId,
    /// 创建该维度时钉选的生成器版本与预设。
    pub pin: GeneratorPin,
    /// 出生点方块坐标。
    pub spawn: Option<[i64; 3]>,
}

/// 维度的地形种子。主维度用世界种子本身，因此单维度存档的地形不变；其余维度把
/// 维度标识（FNV-1a 64 位）与世界种子混合后过一遍 splitmix64，同一世界里各维度互不相同，
/// 且只取决于世界种子与标识，与创建顺序、帧率和线程数无关。
pub fn derive_seed(world_seed: i64, id: &DimensionId) -> i64 {
    if id.is_main() {
        return world_seed;
    }
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in id.as_str().bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    let mut z = (world_seed as u64) ^ h;
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    (z ^ (z >> 31)) as i64
}

fn key(id: &DimensionId, field: &str) -> String {
    format!("dim.{}.{field}", id.file_slug())
}

fn parse_spawn(raw: &str) -> Result<[i64; 3], String> {
    let v: Vec<i64> = raw
        .split(' ')
        .map(|t| t.parse().map_err(|_| format!("无效的出生点记录：{raw}")))
        .collect::<Result<_, _>>()?;
    <[i64; 3]>::try_from(v).map_err(|_| format!("无效的出生点记录：{raw}"))
}

/// 读出维度表，主维度在第一位。`main_spawn` 是元数据里的 `spawn`。
///
/// 没有 `dimensions` 记录的旧档只得到主维度，钉选缺失时按 [`read_pin`] 的旧档默认处理。
/// 额外维度的版本与预设必须齐全；重复、含主维度或无效标识都报错。
pub fn read_table(
    records: &BTreeMap<String, String>,
    main_spawn: Option<[i64; 3]>,
) -> Result<Vec<DimensionDef>, String> {
    let mut out = vec![DimensionDef {
        id: DimensionId::main(),
        pin: read_pin(records)?,
        spawn: main_spawn,
    }];
    for raw in records
        .get(RECORD_DIMENSIONS)
        .map_or("", String::as_str)
        .split_ascii_whitespace()
    {
        let id = DimensionId::parse(raw)?;
        if out.iter().any(|d| d.id == id) {
            return Err(format!("维度重复或误含主维度：{raw}"));
        }
        let mut sub = BTreeMap::new();
        for full in ["generator.version", RECORD_GENERATOR_PRESET] {
            let v = records
                .get(&key(&id, full))
                .ok_or_else(|| format!("维度 {raw} 缺少 {full} 记录"))?;
            sub.insert(full.to_owned(), v.clone());
        }
        let spawn = records
            .get(&key(&id, "spawn"))
            .map(|s| parse_spawn(s))
            .transpose()?;
        out.push(DimensionDef {
            id,
            pin: read_pin(&sub)?,
            spawn,
        });
    }
    Ok(out)
}

/// 写入维度表并返回主维度的出生点，由调用方写进元数据的 `spawn`。
///
/// 第一项必须是主维度。先清掉旧的额外维度记录再写，只有主维度时不留任何 `dimensions` 记录。
pub fn write_table(
    records: &mut BTreeMap<String, String>,
    defs: &[DimensionDef],
) -> Result<Option<[i64; 3]>, String> {
    let (main, extra) = match defs.split_first() {
        Some((m, e)) if m.id.is_main() => (m, e),
        _ => return Err("维度表的第一项必须是主维度".into()),
    };
    for (i, d) in extra.iter().enumerate() {
        if d.id.is_main() || extra[..i].iter().any(|p| p.id == d.id) {
            return Err(format!("维度重复：{}", d.id.as_str()));
        }
    }
    records.retain(|k, _| k != RECORD_DIMENSIONS && !k.starts_with("dim."));
    write_pin(records, &main.pin);
    if !extra.is_empty() {
        let ids: Vec<&str> = extra.iter().map(|d| d.id.as_str()).collect();
        records.insert(RECORD_DIMENSIONS.into(), ids.join(" "));
    }
    for d in extra {
        let mut sub = BTreeMap::new();
        write_pin(&mut sub, &d.pin);
        for (k, v) in sub {
            records.insert(key(&d.id, &k), v);
        }
        if let Some([x, y, z]) = d.spawn {
            records.insert(key(&d.id, "spawn"), format!("{x} {y} {z}"));
        }
    }
    Ok(main.spawn)
}
