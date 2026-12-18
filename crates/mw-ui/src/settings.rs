use serde::{Deserialize, Serialize};

/// 玩家设置。缺失的字段取默认值，越界的值会被收回范围，旧文件仍可读取。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// 视距，区块数。
    pub render_distance: u32,
    /// 垂直视野，度。
    pub fov: f32,
    pub sensitivity: f32,
    pub gui_scale: f32,
    pub master_volume: f32,
    pub vsync: bool,
    pub show_fps: bool,
    /// 开发者探针：开放本机只读诊断接口，下次启动生效。
    pub dev_probe: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            render_distance: 12,
            fov: 75.0,
            sensitivity: 1.0,
            gui_scale: 2.0,
            master_volume: 0.8,
            vsync: true,
            show_fps: false,
            dev_probe: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    RenderDistance,
    Fov,
    Sensitivity,
    GuiScale,
    Volume,
    Vsync,
    ShowFps,
    DevProbe,
}

pub const FIELDS: [(Field, &str); 8] = [
    (Field::RenderDistance, "视距"),
    (Field::Fov, "视野"),
    (Field::Sensitivity, "鼠标灵敏度"),
    (Field::GuiScale, "界面缩放"),
    (Field::Volume, "总音量"),
    (Field::Vsync, "垂直同步"),
    (Field::ShowFps, "显示帧率"),
    (Field::DevProbe, "开发者探针（重启生效）"),
];

impl Settings {
    pub fn clamped(mut self) -> Self {
        self.render_distance = self.render_distance.clamp(2, 32);
        self.fov = self.fov.clamp(50.0, 110.0);
        self.sensitivity = self.sensitivity.clamp(0.1, 3.0);
        self.gui_scale = self.gui_scale.clamp(1.0, 3.0);
        self.master_volume = self.master_volume.clamp(0.0, 1.0);
        self
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("设置可序列化")
    }

    /// 文件损坏时返回错误，由调用方决定是否改用默认值。
    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str::<Settings>(text).map(Settings::clamped)
    }

    pub fn is_toggle(f: Field) -> bool {
        matches!(f, Field::Vsync | Field::ShowFps | Field::DevProbe)
    }

    pub fn toggle(&mut self, f: Field) {
        match f {
            Field::Vsync => self.vsync = !self.vsync,
            Field::ShowFps => self.show_fps = !self.show_fps,
            Field::DevProbe => self.dev_probe = !self.dev_probe,
            _ => {}
        }
    }

    /// 滑块位置，0 至 1。开关返回 0 或 1。
    pub fn fraction(&self, f: Field) -> f32 {
        match f {
            Field::RenderDistance => (self.render_distance as f32 - 2.0) / 30.0,
            Field::Fov => (self.fov - 50.0) / 60.0,
            Field::Sensitivity => (self.sensitivity - 0.1) / 2.9,
            Field::GuiScale => (self.gui_scale - 1.0) / 2.0,
            Field::Volume => self.master_volume,
            Field::Vsync => self.vsync as u8 as f32,
            Field::ShowFps => self.show_fps as u8 as f32,
            Field::DevProbe => self.dev_probe as u8 as f32,
        }
    }

    pub fn set_fraction(&mut self, f: Field, t: f32) {
        let t = t.clamp(0.0, 1.0);
        match f {
            Field::RenderDistance => self.render_distance = (2.0 + t * 30.0).round() as u32,
            Field::Fov => self.fov = (50.0 + t * 60.0).round(),
            Field::Sensitivity => self.sensitivity = ((0.1 + t * 2.9) * 20.0).round() / 20.0,
            Field::GuiScale => self.gui_scale = ((1.0 + t * 2.0) * 2.0).round() / 2.0,
            Field::Volume => self.master_volume = (t * 20.0).round() / 20.0,
            Field::Vsync | Field::ShowFps | Field::DevProbe => {}
        }
    }

    pub fn value_text(&self, f: Field) -> String {
        match f {
            Field::RenderDistance => format!("{} 区块", self.render_distance),
            Field::Fov => format!("{}°", self.fov),
            Field::Sensitivity => format!("{:.2}", self.sensitivity),
            Field::GuiScale => format!("{:.1}×", self.gui_scale),
            Field::Volume => format!("{}%", (self.master_volume * 100.0).round()),
            Field::Vsync => if self.vsync { "开" } else { "关" }.into(),
            Field::ShowFps => if self.show_fps { "开" } else { "关" }.into(),
            Field::DevProbe => if self.dev_probe { "开" } else { "关" }.into(),
        }
    }
}
