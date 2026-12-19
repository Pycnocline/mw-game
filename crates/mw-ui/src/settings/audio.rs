//! 音频分类音量、失焦静音设置与开放声音登记表。
//!
//! 本模块不依赖音频后端或具体玩法包：玩法包与资源包使用 `namespace:path`
//! 字符串键登记音效元数据，设置层负责旧配置兼容、越界收敛与有效增益计算。

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// 把浮点音量收敛到 `0.0..=1.0`。`NaN` 视为 `0.0`，避免异常值进入混音输出。
fn clamp_unit(v: f32) -> f32 {
    if v.is_nan() {
        0.0
    } else {
        v.clamp(0.0, 1.0)
    }
}

/// 混音通道分类，每类拥有独立音量滑条。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SoundChannel {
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

impl SoundChannel {
    /// 全部混音通道，按设置页推荐顺序排列。
    pub const ALL: [SoundChannel; 6] = [
        Self::Music,
        Self::Ambient,
        Self::Blocks,
        Self::Movement,
        Self::Creatures,
        Self::Ui,
    ];

    /// 面向玩家的本地化通道名称。
    pub fn label(self) -> String {
        let key = match self {
            Self::Music => "settings.audio.music",
            Self::Ambient => "settings.audio.ambient",
            Self::Blocks => "settings.audio.blocks",
            Self::Movement => "settings.audio.movement",
            Self::Creatures => "settings.audio.creatures",
            Self::Ui => "settings.audio.ui",
        };
        crate::i18n::tr(key)
    }

    /// 序列化与配置使用的稳定键名。
    pub fn key(self) -> &'static str {
        match self {
            Self::Music => "music",
            Self::Ambient => "ambient",
            Self::Blocks => "blocks",
            Self::Movement => "movement",
            Self::Creatures => "creatures",
            Self::Ui => "ui",
        }
    }
}

/// 各混音通道音量与失焦静音选项。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioSettings {
    /// 音乐音量，`0.0..=1.0`。
    pub music: f32,
    /// 环境音音量，`0.0..=1.0`。
    pub ambient: f32,
    /// 方块音效音量，`0.0..=1.0`。
    pub blocks: f32,
    /// 移动音效音量，`0.0..=1.0`。
    pub movement: f32,
    /// 生物音效音量，`0.0..=1.0`。
    pub creatures: f32,
    /// 界面音效音量，`0.0..=1.0`。
    pub ui: f32,
    /// 窗口失去焦点时是否静音。
    pub mute_unfocused: bool,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            music: 1.0,
            ambient: 1.0,
            blocks: 1.0,
            movement: 1.0,
            creatures: 1.0,
            ui: 1.0,
            mute_unfocused: false,
        }
    }
}

impl AudioSettings {
    /// 将所有通道音量收敛到 `0.0..=1.0`；`NaN` 会被重置为 `0.0`。
    pub fn clamped(self) -> Self {
        Self {
            music: clamp_unit(self.music),
            ambient: clamp_unit(self.ambient),
            blocks: clamp_unit(self.blocks),
            movement: clamp_unit(self.movement),
            creatures: clamp_unit(self.creatures),
            ui: clamp_unit(self.ui),
            mute_unfocused: self.mute_unfocused,
        }
    }

    /// 读取指定通道的当前音量。
    pub fn channel_volume(&self, ch: SoundChannel) -> f32 {
        match ch {
            SoundChannel::Music => self.music,
            SoundChannel::Ambient => self.ambient,
            SoundChannel::Blocks => self.blocks,
            SoundChannel::Movement => self.movement,
            SoundChannel::Creatures => self.creatures,
            SoundChannel::Ui => self.ui,
        }
    }

    /// 设置指定通道音量并收敛到 `0.0..=1.0`。
    pub fn set_channel_volume(&mut self, ch: SoundChannel, v: f32) {
        let v = clamp_unit(v);
        match ch {
            SoundChannel::Music => self.music = v,
            SoundChannel::Ambient => self.ambient = v,
            SoundChannel::Blocks => self.blocks = v,
            SoundChannel::Movement => self.movement = v,
            SoundChannel::Creatures => self.creatures = v,
            SoundChannel::Ui => self.ui = v,
        }
    }

    /// 计算总音量、通道音量与失焦状态叠加后的最终增益（`0.0..=1.0`）。
    pub fn effective_gain(&self, master: f32, ch: SoundChannel, focused: bool) -> f32 {
        if !focused && self.mute_unfocused {
            return 0.0;
        }
        clamp_unit(master) * clamp_unit(self.channel_volume(ch))
    }
}

/// 校验音效标识是否符合 `namespace:path` 规范。
fn is_valid_sound_id(id: &str) -> bool {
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
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SoundDef {
    /// 命名空间音效 ID，如 `base:step.stone`。
    pub id: String,
    /// 所属混音通道。
    pub channel: SoundChannel,
    /// 同名音效的最短触发间隔（毫秒）。
    pub cooldown_ms: u32,
    /// 可选最大衰减距离；`None` 表示不分方位或全局音。
    pub max_distance: Option<f32>,
    /// 可选回退音效 ID，资源缺失时按链尝试。
    pub fallback_id: Option<String>,
}

/// 声音登记表。使用有序映射保证遍历结果确定。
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
    /// 校验失败时会返回中文错误原因：非法 ID、重复 ID、非法距离或回退到自身。
    pub fn register(&mut self, def: SoundDef) -> Result<(), String> {
        if !is_valid_sound_id(&def.id) {
            return Err(crate::i18n::tr_args(
                "settings.audio.err.invalid_id",
                &[("id", &def.id)],
            ));
        }
        if self.defs.contains_key(&def.id) {
            return Err(crate::i18n::tr_args(
                "settings.audio.err.duplicate_id",
                &[("id", &def.id)],
            ));
        }
        if let Some(dist) = def.max_distance {
            if !dist.is_finite() || dist < 0.0 {
                let dist_s = dist.to_string();
                return Err(crate::i18n::tr_args(
                    "settings.audio.err.invalid_distance",
                    &[("id", &def.id), ("dist", &dist_s)],
                ));
            }
        }
        if let Some(ref fb) = def.fallback_id {
            if !is_valid_sound_id(fb) {
                return Err(crate::i18n::tr_args(
                    "settings.audio.err.invalid_fallback",
                    &[("id", &def.id), ("fb", fb)],
                ));
            }
            if fb == &def.id {
                return Err(crate::i18n::tr_args(
                    "settings.audio.err.self_fallback",
                    &[("id", &def.id)],
                ));
            }
        }
        self.defs.insert(def.id.clone(), def);
        Ok(())
    }

    /// 按 ID 查找音效定义。
    pub fn get(&self, id: &str) -> Option<&SoundDef> {
        self.defs.get(id)
    }

    /// 沿 `fallback_id` 解析回退链，自动防环避免死循环。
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

    /// 已登记的音效数量。
    pub fn len(&self) -> usize {
        self.defs.len()
    }

    /// 登记表是否为空。
    pub fn is_empty(&self) -> bool {
        self.defs.is_empty()
    }
}
