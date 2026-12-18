//! 混音规则：音量分类、同名冷却、同时发声数上限。只做决定，不出声。

use crate::{Cue, Sound};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Category {
    Movement,
    Blocks,
    Player,
    Ui,
}

/// 要后端真正播放的一条指令。`file` 为空表示资源包里没有，后端用 [`crate::synth`] 的占位音。
#[derive(Clone, Debug, PartialEq)]
pub struct Play {
    pub sound: Sound,
    pub key: String,
    pub file: Option<String>,
    pub at: Option<[f32; 3]>,
    /// 已乘过总音量和分类音量，0..=1。
    pub volume: f32,
    pub pitch: f32,
}

/// 出声的一层。真正的声卡后端实现它；测试用 [`Recorder`]。
pub trait Backend {
    fn play(&mut self, play: &Play);
}

/// 把收到的指令记下来，不出声。没有声卡时也用它。
#[derive(Debug, Default)]
pub struct Recorder {
    pub played: Vec<Play>,
}

impl Backend for Recorder {
    fn play(&mut self, play: &Play) {
        self.played.push(play.clone());
    }
}

/// 同名音效的最短间隔毫秒：挖掘的重复声不会糊成一片。
const COOLDOWN_MS: u32 = 80;
/// 同一时刻最多多少个声音在响（每个声音按 `VOICE_MS` 计时）。
const MAX_VOICES: usize = 16;
const VOICE_MS: u32 = 400;

pub struct Mixer {
    pub master: f32,
    categories: HashMap<Category, f32>,
    now_ms: u64,
    last: HashMap<String, u64>,
    voices: Vec<u64>,
    table: crate::SoundTable,
    counter: usize,
}

impl Mixer {
    pub fn new(table: crate::SoundTable) -> Self {
        Self {
            master: 1.0,
            categories: HashMap::new(),
            now_ms: 0,
            last: HashMap::new(),
            voices: Vec::new(),
            table,
            counter: 0,
        }
    }

    pub fn set_category(&mut self, c: Category, v: f32) {
        self.categories.insert(c, v.clamp(0.0, 1.0));
    }

    pub fn set_table(&mut self, table: crate::SoundTable) {
        self.table = table;
    }

    /// 资源包对应表里有没有这个音效名。
    pub fn has_sound(&self, key: &str) -> bool {
        self.table.files(key).is_some()
    }

    /// 时间向前走。
    pub fn tick(&mut self, dt_ms: u32) {
        self.now_ms += u64::from(dt_ms);
        let now = self.now_ms;
        self.voices.retain(|&end| end > now);
    }

    /// 一个提示要不要播：音量为 0、冷却内、发声数满了都不播。
    pub fn submit(&mut self, cue: Cue) -> Option<Play> {
        let volume = cue.volume
            * self.master
            * self
                .categories
                .get(&cue.sound.category())
                .copied()
                .unwrap_or(1.0);
        if volume <= 0.001 {
            return None;
        }
        let key = cue.sound.key();
        if self
            .last
            .get(&key)
            .is_some_and(|&t| self.now_ms < t + u64::from(COOLDOWN_MS))
            || self.voices.len() >= MAX_VOICES
        {
            return None;
        }
        self.last.insert(key.clone(), self.now_ms);
        self.voices.push(self.now_ms + u64::from(VOICE_MS));
        self.counter += 1;
        let file = self.table.pick(&key, self.counter).map(str::to_string);
        Some(Play {
            sound: cue.sound,
            key,
            file,
            at: cue.at,
            volume: volume.min(1.0),
            pitch: cue.pitch.clamp(0.25, 4.0),
        })
    }

    /// 提交并交给后端。
    pub fn emit(&mut self, cue: Cue, backend: &mut dyn Backend) -> bool {
        match self.submit(cue) {
            Some(p) => {
                backend.play(&p);
                true
            }
            None => false,
        }
    }
}
