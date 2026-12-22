//! 混音规则：六通道音量、失焦静音、距离衰减、冷却与发声数上限。只做决定，不出声。

use crate::registry::{attenuation, clamp_unit};
use crate::space::{place, Surroundings};
use crate::vary::{cooldown_ms, default_distance, family, hash, jitter, voice_ms, MAX_PER_FAMILY};
use crate::{Backend, Category, Channel, Cue, Play, Sound, SoundRegistry, SoundTable};
use std::collections::HashMap;

/// 同名音效的默认最短间隔毫秒：挖掘的重复声不会糊成一片。
pub(crate) const DEFAULT_COOLDOWN_MS: u32 = 80;
/// 同一时刻最多多少个声音在响（各类计时见 [`voice_ms`]）。
const MAX_VOICES: usize = 16;

/// 纯规则混音器：维护总音量、六通道音量、聚焦状态、听者位置、冷却与声音登记表。
pub struct Mixer {
    /// 总音量（`0.0..=1.0`）。
    pub master: f32,
    channels: [f32; 6],
    mute_unfocused: bool,
    focused: bool,
    listener: Option<[f32; 3]>,
    right: [f32; 2],
    surroundings: Surroundings,
    now_ms: u64,
    last: HashMap<String, u64>,
    last_file: HashMap<String, String>,
    /// 正在响的声音：结束时刻与类别。
    voices: Vec<(u64, String)>,
    table: SoundTable,
    registry: SoundRegistry,
    counter: usize,
}

impl Mixer {
    /// 使用给定的资源包音效表创建混音器。
    pub fn new(table: SoundTable) -> Self {
        Self {
            master: 1.0,
            channels: [1.0; 6],
            mute_unfocused: false,
            focused: true,
            listener: None,
            right: [1.0, 0.0],
            surroundings: Surroundings::default(),
            now_ms: 0,
            last: HashMap::new(),
            last_file: HashMap::new(),
            voices: Vec::new(),
            table,
            registry: SoundRegistry::new(),
            counter: 0,
        }
    }

    /// 设置总音量并收敛到 `0.0..=1.0`（`NaN` 视为 `0.0`）。
    pub fn set_master(&mut self, v: f32) {
        self.master = clamp_unit(v);
    }

    /// 设置指定通道音量并收敛到 `0.0..=1.0`（`NaN` 视为 `0.0`）。
    pub fn set_channel(&mut self, channel: Channel, v: f32) {
        self.channels[channel.index()] = clamp_unit(v);
    }

    /// 读取指定通道音量。
    pub fn channel_volume(&self, channel: Channel) -> f32 {
        self.channels[channel.index()]
    }

    /// 设置旧分类音量，内部映射到六通道 [`Channel`]。
    pub fn set_category(&mut self, c: Category, v: f32) {
        self.set_channel(c.channel(), v);
    }

    /// 设置窗口失焦时是否静音。
    pub fn set_mute_unfocused(&mut self, mute: bool) {
        self.mute_unfocused = mute;
    }

    /// 读取窗口失焦静音开关。
    pub fn mute_unfocused(&self) -> bool {
        self.mute_unfocused
    }

    /// 设置窗口当前是否聚焦。
    pub fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }

    /// 读取窗口聚焦状态。
    pub fn focused(&self) -> bool {
        self.focused
    }

    /// 设置听者世界坐标（`None` 表示不做距离衰减）。
    pub fn set_listener(&mut self, pos: Option<[f32; 3]>) {
        self.listener = pos;
    }

    /// 设置听者右手方向的水平单位向量 `(x, z)`，决定左右声像。
    pub fn set_right(&mut self, right: [f32; 2]) {
        self.right = right;
    }

    /// 设置听者所在环境（水下、室内）。
    pub fn set_surroundings(&mut self, surroundings: Surroundings) {
        self.surroundings = surroundings;
    }

    /// 读取当前听者世界坐标。
    pub fn listener(&self) -> Option<[f32; 3]> {
        self.listener
    }

    /// 计算总音量、通道音量与失焦状态叠加后的最终增益（`0.0..=1.0`，`NaN` 安全）。
    pub fn effective_gain(&self, channel: Channel) -> f32 {
        if !self.focused && self.mute_unfocused {
            return 0.0;
        }
        clamp_unit(self.master) * clamp_unit(self.channel_volume(channel))
    }

    /// 替换资源包音效对应表。
    pub fn set_table(&mut self, table: SoundTable) {
        self.table = table;
    }

    /// 替换声音登记表。
    pub fn set_registry(&mut self, registry: SoundRegistry) {
        self.registry = registry;
    }

    /// 读取声音登记表。
    pub fn registry(&self) -> &SoundRegistry {
        &self.registry
    }

    /// 可变访问声音登记表。
    pub fn registry_mut(&mut self) -> &mut SoundRegistry {
        &mut self.registry
    }

    /// 资源包对应表（或登记表回退链）里有没有这个音效名/ID。
    pub fn has_sound(&self, key: &str) -> bool {
        if self.table.files(key).is_some() {
            return true;
        }
        self.registry.resolve_file(key, &self.table, 0).is_some()
    }

    /// 时间向前走。
    pub fn tick(&mut self, dt_ms: u32) {
        self.now_ms += u64::from(dt_ms);
        let now = self.now_ms;
        self.voices.retain(|(end, _)| *end > now);
    }

    /// 提交内置枚举提示。音量为 0、冷却内、发声数满了或超出听距都不播。
    pub fn submit(&mut self, cue: Cue) -> Option<Play> {
        let id = cue.sound.id();
        let key = cue.sound.key();
        let channel = cue.sound.channel();
        self.submit_inner(
            Some(cue.sound),
            id,
            key,
            channel,
            cue.at,
            cue.volume,
            cue.pitch,
        )
    }

    /// 提交任意命名空间音效（如玩法包登记的音效），与内置 [`Cue`] 共用同一混音路径。
    pub fn submit_id(
        &mut self,
        id: &str,
        channel: Channel,
        at: Option<[f32; 3]>,
        volume: f32,
        pitch: f32,
    ) -> Option<Play> {
        let key = id.strip_prefix("base:").unwrap_or(id).to_string();
        self.submit_inner(None, id.to_string(), key, channel, at, volume, pitch)
    }

    /// 按登记表元数据提交音效；未登记则返回 `None`。
    pub fn submit_def(
        &mut self,
        id: &str,
        at: Option<[f32; 3]>,
        volume: f32,
        pitch: f32,
    ) -> Option<Play> {
        let channel = self.registry.get(id)?.channel;
        self.submit_id(id, channel, at, volume, pitch)
    }

    #[allow(clippy::too_many_arguments)]
    fn submit_inner(
        &mut self,
        sound: Option<Sound>,
        id: String,
        key: String,
        fallback_channel: Channel,
        at: Option<[f32; 3]>,
        cue_volume: f32,
        pitch: f32,
    ) -> Option<Play> {
        let def = self.registry.get(&id);
        let channel = def.map_or(fallback_channel, |d| d.channel);
        let cooldown_ms = def.map_or_else(|| cooldown_ms(family(&key)), |d| d.cooldown_ms);
        let distance = def
            .and_then(|d| d.max_distance)
            .or_else(|| sound.and_then(default_distance));
        let dist_gain = attenuation(at, self.listener, distance);
        let (space, space_gain) = place(self.surroundings, channel, at, self.listener, self.right);
        let family = family(&key);
        let same = self.voices.iter().filter(|(_, f)| f == family).count();
        // 同类叠得越多，新加的越轻，连成一片也不会越来越响。
        let duck = 1.0 / (1.0 + same as f32).sqrt();
        let volume = clamp_unit(cue_volume) * self.effective_gain(channel) * dist_gain;
        if volume <= 0.001 {
            return None;
        }
        if self
            .last
            .get(&id)
            .is_some_and(|&t| self.now_ms < t + u64::from(cooldown_ms))
            || self.voices.len() >= MAX_VOICES
            || same >= MAX_PER_FAMILY
        {
            return None;
        }
        self.last.insert(id.clone(), self.now_ms);
        self.voices
            .push((self.now_ms + voice_ms(family), family.to_string()));
        self.counter += 1;
        let file = self.pick_file(&id);
        let pitch = if pitch.is_nan() { 1.0 } else { pitch };
        let (volume_jitter, pitch_jitter) = jitter(family, self.counter as u64);
        let volume = volume * space_gain * duck * volume_jitter;
        let pitch = (pitch * pitch_jitter).clamp(0.25, 4.0);
        Some(Play {
            sound,
            id,
            key,
            channel,
            file,
            at,
            volume: volume.min(1.0),
            pitch,
            space,
        })
    }

    /// 在几个变体里随机挑一个，尽量不和上一次重复。
    fn pick_file(&mut self, id: &str) -> Option<String> {
        let n = (hash(self.counter as u64) >> 32) as usize;
        let mut file = self.registry.resolve_file(id, &self.table, n)?;
        if self.last_file.get(id) == Some(&file) {
            file = self.registry.resolve_file(id, &self.table, n + 1)?;
        }
        self.last_file.insert(id.to_string(), file.clone());
        Some(file)
    }

    /// 提交内置提示并交给后端。
    pub fn emit(&mut self, cue: Cue, backend: &mut dyn Backend) -> bool {
        match self.submit(cue) {
            Some(p) => {
                backend.play(&p);
                true
            }
            None => false,
        }
    }

    /// 提交命名空间音效并交给后端。
    pub fn emit_id(
        &mut self,
        id: &str,
        channel: Channel,
        at: Option<[f32; 3]>,
        volume: f32,
        pitch: f32,
        backend: &mut dyn Backend,
    ) -> bool {
        match self.submit_id(id, channel, at, volume, pitch) {
            Some(p) => {
                backend.play(&p);
                true
            }
            None => false,
        }
    }
}
