//! 玩家设置结构与 JSON 序列化。缺失的字段取默认值，越界的值会被收回范围。

mod appearance;
pub mod audio;
mod block_pack;
mod control;
mod cover;
mod fields;
mod live;
mod particles;
mod shaders;
#[cfg(test)]
mod tests;
mod text;
mod upscale;

pub use appearance::{Appearance, UiBrightness, UiStyle};
pub use block_pack::BlockPack;
pub use cover::GroundCover;
pub use fields::{Field, FIELDS, FPS_CAPS};
pub use live::FrameGenLive;
pub use particles::ParticleDensity;
pub use shaders::ShaderTier;
pub use upscale::{UpscaleMethod, UpscaleSettings};

use serde::{Deserialize, Serialize};

fn default_locale() -> String {
    crate::i18n::DEFAULT_LOCALE.to_owned()
}

fn default_true() -> bool {
    true
}

fn default_one() -> u32 {
    1
}

/// 视距和细节距离的上限（区块）。
pub const MAX_VIEW_CHUNKS: u32 = 64;
/// 模拟距离在视距允许时的下限（区块）。
pub const MIN_SIM_CHUNKS: u32 = 4;
/// 模拟距离的桌面默认值上限（区块）。
pub const DEFAULT_SIM_CHUNKS: u32 = 8;
/// 视距超过它时，设置页提示内存和加载代价。
pub const HEAVY_VIEW_CHUNKS: u32 = 32;
/// 配置里线程数的上限，只挡住明显写错的值。
pub const MAX_THREADS: u32 = 1024;

/// 给定渲染距离时，模拟距离的默认推荐值：`min(render_distance, 8)`。
pub const fn default_sim_distance(render_distance: u32) -> u32 {
    if render_distance < DEFAULT_SIM_CHUNKS {
        render_distance
    } else {
        DEFAULT_SIM_CHUNKS
    }
}

/// 给定渲染距离时，模拟距离的合法闭区间 `[lo, hi]`。
/// 当渲染距离低于 [`MIN_SIM_CHUNKS`] 时，上下界同时跟随渲染距离收敛。
pub const fn sim_distance_bounds(render_distance: u32) -> (u32, u32) {
    let hi = if render_distance < 1 {
        1
    } else {
        render_distance
    };
    let lo = if hi < MIN_SIM_CHUNKS {
        hi
    } else {
        MIN_SIM_CHUNKS
    };
    (lo, hi)
}

/// 玩家设置。缺失的字段取默认值，越界的值会被收回范围，旧文件仍可读取。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// 当前界面语言标识（例如 `zh_cn`、`en_us`）。
    #[serde(default = "default_locale")]
    pub locale: String,
    /// 视距，区块数。
    pub render_distance: u32,
    /// 细节距离，区块数：这个范围内用完整网格，更远的按距离合并成粗网格。
    pub detail_distance: u32,
    /// 模拟距离，区块数：超出此范围的画面内局部模拟冻结并保持可见。
    pub simulation_distance: u32,
    /// 垂直视野，度。
    pub fov: f32,
    /// 创造飞行速度，方块每秒；0 是自动（越空旷越快）。游戏里按住调速键改。
    pub fly_speed: f32,
    /// 鼠标灵敏度倍率。
    pub sensitivity: f32,
    /// 界面缩放；0 为自动，按窗口大小选放得下的最大整数倍。
    pub gui_scale: f32,
    /// 总音量，`0.0..=1.0`。
    pub master_volume: f32,
    /// 是否开启垂直同步。
    pub vsync: bool,
    /// 光影档位。
    pub shaders: ShaderTier,
    /// 材质包，下次进世界生效。
    pub block_pack: BlockPack,
    /// 近处的树叶画成伸出方块的叶簇。
    pub bushy_leaves: bool,
    /// 地面装饰草的疏密，实际画多少见 [`Settings::shown_cover`]。
    pub ground_cover: GroundCover,
    /// 通用粒子密度（全部 / 减少 / 关闭）。
    pub particles: ParticleDensity,
    /// 光晕与自动曝光，只在高档光影下起作用。真机耗时量过之前默认关。
    pub glow: bool,
    /// 景深，只在最高档光影下起作用：只虚焦点后面的背景，手边的东西始终清楚。默认关。
    pub depth_blur: bool,
    /// 光追全局光照，只有最高档光影有。
    pub global_light: bool,
    /// 渲染比例与超分。
    pub upscale: UpscaleSettings,
    /// 界面风格与明暗。
    pub appearance: Appearance,
    /// 帧率上限；0 为不限。
    pub fps_cap: u32,
    /// 是否在左上角显示帧率。
    pub show_fps: bool,
    /// 准星信息面板：看着方块、机器或掉落物时在屏幕上方显示名称、id 等。
    pub look_panel: bool,
    /// 物品悬停提示里加“高级信息”：id、类别、堆叠上限。
    pub advanced_tips: bool,
    /// 开发者探针：开放本机只读诊断接口，下次启动生效。
    pub dev_probe: bool,
    /// 线程预算是否自动分配（下次进世界生效）。
    #[serde(default = "default_true")]
    pub thread_auto: bool,
    /// 手动模拟线程数（仅测试世界生效，1..=64）。
    #[serde(default = "default_one")]
    pub sim_threads: u32,
    /// 手动区块生成/光照/网格线程数（1..=64）。
    #[serde(default = "default_one")]
    pub chunk_threads: u32,
    /// 按键绑定。
    pub keys: crate::keybinds::KeyBinds,
    /// 轮盘各格的动作 id，空串为空格。
    #[serde(default = "crate::quick::default_wheel")]
    pub wheel: Vec<String>,
    /// 手柄按键绑定。
    #[serde(default)]
    pub pad_binds: crate::keybinds::gamepad::PadBinds,
    /// 可达性与手柄辅助输入设置。
    #[serde(default)]
    pub accessibility: crate::keybinds::accessibility::Accessibility,
    /// 音频分类音量与失焦静音设置。
    pub audio: audio::AudioSettings,
    /// 选中的音频输出设备名；`None` 表示系统默认设备。
    #[serde(default)]
    pub output_device: Option<String>,
    /// 查询栏收藏的物品标识，按收藏顺序。
    #[serde(default)]
    pub bookmarks: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            locale: default_locale(),
            render_distance: 12,
            detail_distance: 10,
            simulation_distance: default_sim_distance(12),
            fov: 75.0,
            fly_speed: 0.0,
            sensitivity: 1.0,
            gui_scale: 0.0,
            master_volume: 0.8,
            vsync: true,
            shaders: ShaderTier::default(),
            block_pack: BlockPack::default(),
            bushy_leaves: true,
            ground_cover: GroundCover::default(),
            particles: ParticleDensity::default(),
            glow: false,
            depth_blur: false,
            global_light: true,
            upscale: UpscaleSettings::default(),
            appearance: Appearance::default(),
            fps_cap: 0,
            show_fps: false,
            look_panel: true,
            advanced_tips: false,
            dev_probe: false,
            thread_auto: true,
            sim_threads: 1,
            chunk_threads: 1,
            keys: Default::default(),
            wheel: crate::quick::default_wheel(),
            pad_binds: Default::default(),
            accessibility: Default::default(),
            audio: audio::AudioSettings::default(),
            output_device: None,
            bookmarks: Vec::new(),
        }
    }
}

impl Settings {
    /// 将所有数值与子结构字段收敛到合法范围。
    pub fn clamped(mut self) -> Self {
        self.locale = crate::i18n::Locale::parse(&self.locale)
            .map_or_else(|_| default_locale(), |l| l.as_str().to_owned());
        self.render_distance = self.render_distance.clamp(2, MAX_VIEW_CHUNKS);
        self.detail_distance = self.detail_distance.clamp(2, MAX_VIEW_CHUNKS);
        let (sim_lo, sim_hi) = sim_distance_bounds(self.render_distance);
        self.simulation_distance = self.simulation_distance.clamp(sim_lo, sim_hi);
        self.fov = self.fov.clamp(50.0, 110.0);
        self.fly_speed = if self.fly_speed > 0.0 {
            self.fly_speed.clamp(2.0, 200.0)
        } else {
            0.0
        };
        self.sensitivity = self.sensitivity.clamp(0.1, 3.0);
        if self.gui_scale > 0.0 {
            self.gui_scale = self.gui_scale.clamp(1.0, 3.0);
        } else {
            self.gui_scale = 0.0;
        }
        self.master_volume = self.master_volume.clamp(0.0, 1.0);
        self.sim_threads = self.sim_threads.clamp(1, MAX_THREADS);
        self.chunk_threads = self.chunk_threads.clamp(1, MAX_THREADS);
        self.accessibility = self.accessibility.clamped();
        self.audio = self.audio.clamped();
        self.upscale = self.upscale.clamped();
        self.upscale.needs_smoothing = self.shaders.needs_smoothing();
        self.output_device = self
            .output_device
            .map(|d| d.trim().to_owned())
            .filter(|d| !d.is_empty());
        if !FPS_CAPS.contains(&self.fps_cap) {
            self.fps_cap = 0;
        }
        self
    }

    /// 序列化为格式化的 JSON 字符串。
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("settings must be serializable")
    }

    /// 文件损坏时返回错误，由调用方决定是否改用默认值。
    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        let value: serde_json::Value = serde_json::from_str(text)?;
        let missing_sim = value
            .as_object()
            .is_some_and(|map| !map.contains_key("simulation_distance"));
        let mut settings: Settings = serde_json::from_value(value)?;
        if missing_sim {
            settings.simulation_distance = default_sim_distance(settings.render_distance);
        }
        Ok(settings.clamped())
    }
}
