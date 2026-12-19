//! 六通道混音分类、开放声音登记表与距离衰减计算。
//!
//! 本模块不依赖任何外部包或音频设备 API，与 `mw-ui::settings::audio` 保持一致的
//! 命名空间标识规则（`namespace:path`）和通道语义，确保底座音效与玩法包音效
//! 共用同一混音与回退路径。

use crate::SoundTable;
use std::collections::{BTreeMap, BTreeSet};

/// 把浮点音量收敛到 `0.0..=1.0`。`NaN` 视为 `0.0`，避免异常值进入混音输出。
pub(crate) fn clamp_unit(v: f32) -> f32 {
    if v.is_nan() {
        0.0
    } else {
        v.clamp(0.0, 1.0)
    }
}

/// 混音通道分类，每类拥有独立音量。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Channel {
    /// 背景音乐。
    Music,
    /// 环境声（风、雨、洞穴等）。
    Ambient,
    /// 方块挖掘、放置与破坏音效。
    Blocks,
    /// 脚步、落地、入水等移动音效。
    Movement,
    /// 生物与角色发声。
    Creatures,
    /// 界面点击与提示音。
    Ui,
}

impl Channel {
    /// 全部混音通道，按设置页顺序排列。
    pub const ALL: [Channel; 6] = [
        Self::Music,
        Self::Ambient,
        Self::Blocks,
        Self::Movement,
        Self::Creatures,
        Self::Ui,
    ];

    /// 通道数组下标（`0..6`）。
    pub(crate) const fn index(self) -> usize {
        match self {
            Self::Music => 0,
            Self::Ambient => 1,
            Self::Blocks => 2,
            Self::Movement => 3,
            Self::Creatures => 4,
            Self::Ui => 5,
        }
    }

    /// 配置与序列化使用的稳定键名。
    pub const fn key(self) -> &'static str {
        match self {
            Self::Music => "music",
            Self::Ambient => "ambient",
            Self::Blocks => "blocks",
            Self::Movement => "movement",
            Self::Creatures => "creatures",
            Self::Ui => "ui",
        }
    }

    /// 按稳定键名解析通道。
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "music" => Some(Self::Music),
            "ambient" => Some(Self::Ambient),
            "blocks" => Some(Self::Blocks),
            "movement" => Some(Self::Movement),
            "creatures" => Some(Self::Creatures),
            "ui" => Some(Self::Ui),
            _ => None,
        }
    }
}

/// 校验音效标识是否符合 `namespace:path` 规范。
pub fn is_valid_sound_id(id: &str) -> bool {
    let Some((ns, path)) = id.split_once(':') else {
        return false;
    };
    if ns.is_empty() || path.is_empty() || path.contains(':') {
        return false;
    }
    let ns_ok = ns
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'));
    if !ns_ok {
        return false;
    }
    let path_chars_ok = path.bytes().all(|b| {
        b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b'.' | b'/')
    });
    if !path_chars_ok {
        return false;
    }
    path.split('/')
        .all(|seg| !seg.is_empty() && seg.split('.').all(|part| !part.is_empty()))
}

/// 一条已登记音效的元数据。
#[derive(Clone, Debug, PartialEq)]
pub struct SoundDef {
    /// 命名空间音效 ID，如 `base:step.stone`。
    pub id: String,
    /// 所属混音通道。
    pub channel: Channel,
    /// 同名音效的最短触发间隔（毫秒）。
    pub cooldown_ms: u32,
    /// 可选最大衰减距离；`None` 表示不分方位或全局音。
    pub max_distance: Option<f32>,
    /// 可选回退音效 ID，资源缺失时按链尝试。
    pub fallback_id: Option<String>,
}

impl SoundDef {
    /// 构造默认元数据：80ms 冷却、无最大听距限制、无回退 ID。
    pub fn new(id: impl Into<String>, channel: Channel) -> Self {
        Self {
            id: id.into(),
            channel,
            cooldown_ms: crate::mixer::DEFAULT_COOLDOWN_MS,
            max_distance: None,
            fallback_id: None,
        }
    }
}

/// 声音登记表。使用有序映射保证遍历顺序确定。
#[derive(Clone, Debug, Default)]
pub struct SoundRegistry {
    defs: BTreeMap<String, SoundDef>,
}

impl SoundRegistry {
    /// 创建空的声音登记表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 登记一条音效定义。
    ///
    /// 校验失败时返回中文错误：非法 ID、重复 ID、非法距离、非法回退 ID 或自回退。
    pub fn register(&mut self, def: SoundDef) -> Result<(), String> {
        if !is_valid_sound_id(&def.id) {
            return Err(format!("非法音效 ID：{}", def.id));
        }
        if self.defs.contains_key(&def.id) {
            return Err(format!("音效 ID 已存在：{}", def.id));
        }
        if let Some(dist) = def.max_distance {
            if !dist.is_finite() || dist < 0.0 {
                return Err(format!("音效 {} 的最大距离无效：{dist}", def.id));
            }
        }
        if let Some(ref fb) = def.fallback_id {
            if !is_valid_sound_id(fb) {
                return Err(format!("音效 {} 的回退 ID 非法：{fb}", def.id));
            }
            if fb == &def.id {
                return Err(format!("音效 {} 不能回退到自身", def.id));
            }
        }
        self.defs.insert(def.id.clone(), def);
        Ok(())
    }

    /// 按 ID 查找音效定义。
    pub fn get(&self, id: &str) -> Option<&SoundDef> {
        self.defs.get(id)
    }

    /// 沿 `fallback_id` 解析回退链，内置已访问集合以防环回死循环。
    pub fn resolve_chain<'a>(&'a self, id: &'a str) -> Vec<&'a SoundDef> {
        let mut chain = Vec::new();
        let mut visited = BTreeSet::new();
        let mut current = Some(id);
        while let Some(key) = current {
            if !visited.insert(key) {
                break;
            }
            let Some(def) = self.defs.get(key) else {
                break;
            };
            chain.push(def);
            current = def.fallback_id.as_deref();
        }
        chain
    }

    /// 沿回退链在 [`SoundTable`] 中查找首个可用音频文件，兼容去除 `base:` 前缀的旧键名。
    pub fn resolve_file(&self, id: &str, table: &SoundTable, counter: usize) -> Option<String> {
        let chain = self.resolve_chain(id);
        if !chain.is_empty() {
            for def in chain {
                if let Some(file) = pick_from_table(table, &def.id, counter) {
                    return Some(file.to_string());
                }
            }
            return None;
        }
        pick_from_table(table, id, counter).map(str::to_string)
    }

    /// 按确定性顺序遍历已登记的全部音效。
    pub fn iter(&self) -> impl Iterator<Item = (&str, &SoundDef)> {
        self.defs.iter().map(|(k, v)| (k.as_str(), v))
    }

    /// 已登记的音效数量。
    pub fn len(&self) -> usize {
        self.defs.len()
    }

    /// 登记表是否为空。
    pub fn is_empty(&self) -> bool {
        self.defs.is_empty()
    }
}

fn pick_from_table<'a>(table: &'a SoundTable, id: &str, counter: usize) -> Option<&'a str> {
    table.pick(id, counter).or_else(|| {
        id.strip_prefix("base:")
            .and_then(|short| table.pick(short, counter))
    })
}

/// 线性距离衰减系数（`0.0..=1.0`）。
///
/// 当声源位置、听者位置或最大听距任一缺失时返回 `1.0`（不衰减）；
/// 若坐标非有限、最大听距非正或距离不小于最大听距，返回 `0.0`。
pub fn attenuation(
    source: Option<[f32; 3]>,
    listener: Option<[f32; 3]>,
    max_distance: Option<f32>,
) -> f32 {
    let (Some(src), Some(lis), Some(max_dist)) = (source, listener, max_distance) else {
        return 1.0;
    };
    if !max_dist.is_finite() || max_dist <= 0.0 {
        return 0.0;
    }
    let dx = src[0] - lis[0];
    let dy = src[1] - lis[1];
    let dz = src[2] - lis[2];
    let dist = (dx * dx + dy * dy + dz * dz).sqrt();
    if !dist.is_finite() || dist >= max_dist {
        0.0
    } else {
        (1.0 - dist / max_dist).clamp(0.0, 1.0)
    }
}
