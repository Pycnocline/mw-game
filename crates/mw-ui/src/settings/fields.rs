//! 玩家设置的字段枚举、档位常量和界面标签键。

/// 可在设置页中展示与编辑的设置字段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    /// 视距（区块）。
    RenderDistance,
    /// 细节距离（区块）。
    DetailDistance,
    /// 模拟距离（区块）。
    SimulationDistance,
    /// 垂直视野（度）。
    Fov,
    /// 鼠标灵敏度。
    Sensitivity,
    /// 界面缩放（0 为自动）。
    GuiScale,
    /// 总音量。
    Volume,
    /// 音乐音量。
    AudioMusic,
    /// 环境音音量。
    AudioAmbient,
    /// 方块音效音量。
    AudioBlocks,
    /// 移动音效音量。
    AudioMovement,
    /// 生物音效音量。
    AudioCreatures,
    /// 界面音效音量。
    AudioUi,
    /// 失焦静音。
    MuteUnfocused,
    /// 垂直同步。
    Vsync,
    /// 光影档位。
    Shaders,
    /// 材质包（下次进世界生效）。
    BlockPack,
    /// 蓬松树叶。
    BushyLeaves,
    /// 装饰草疏密。
    GroundCover,
    /// 通用粒子密度。
    Particles,
    /// 高档光影的光晕与自动曝光。
    Glow,
    /// 最高档光影的景深。
    DepthBlur,
    GlobalLight,
    /// 渲染比例。
    RenderScale,
    /// 时域超分开关。
    Upscale,
    /// 超分算法。
    UpscaleMethod,
    /// 超分锐化。
    Sharpness,
    /// 插帧。
    FrameGen,
    /// 帧率上限（0 为不限）。
    FpsCap,
    /// 显示帧率。
    ShowFps,
    /// 准星信息面板。
    LookPanel,
    UiStyle,
    UiBrightness,
    /// 物品高级提示。
    AdvancedTips,
    /// 开发者探针（重启生效）。
    DevProbe,
    /// 线程预算自动分配。
    ThreadAuto,
    /// 手动模拟线程数。
    SimThreads,
    /// 手动区块线程数。
    ChunkThreads,
    /// 界面语言。
    Language,
    /// 潜行 / 飞行下降的按住或切换模式。
    SneakMode,
    /// 疾跑的按住或切换模式。
    SprintMode,
    /// 反转鼠标垂直视角。
    InvertMouseY,
    /// 反转手柄垂直视角。
    InvertPadY,
    /// 镜头随载具倾斜。
    VehicleTilt,
    /// 附近爆炸时镜头震动。
    BlastShake,
    /// 切换式攻击 / 挖掘。
    ToggleAttack,
    /// 切换式使用 / 放置。
    ToggleUse,
    /// 手柄摇杆径向死区。
    StickDeadzone,
    /// 手柄扳机数字触发阈值。
    TriggerThreshold,
}

/// 帧率上限的档位，最后一档 0 表示不限。
pub const FPS_CAPS: [u32; 9] = [30, 60, 90, 120, 144, 165, 240, 360, 0];

/// 设置字段与界面标签键（语言包里的 `settings.field.*`）。
pub const FIELDS: [(Field, &str); 49] = [
    (Field::RenderDistance, "settings.field.render_distance"),
    (Field::DetailDistance, "settings.field.detail_distance"),
    (
        Field::SimulationDistance,
        "settings.field.simulation_distance",
    ),
    (Field::Fov, "settings.field.fov"),
    (Field::Sensitivity, "settings.field.sensitivity"),
    (Field::GuiScale, "settings.field.gui_scale"),
    (Field::Volume, "settings.field.volume"),
    (Field::AudioMusic, "settings.field.audio_music"),
    (Field::AudioAmbient, "settings.field.audio_ambient"),
    (Field::AudioBlocks, "settings.field.audio_blocks"),
    (Field::AudioMovement, "settings.field.audio_movement"),
    (Field::AudioCreatures, "settings.field.audio_creatures"),
    (Field::AudioUi, "settings.field.audio_ui"),
    (Field::MuteUnfocused, "settings.field.mute_unfocused"),
    (Field::Vsync, "settings.field.vsync"),
    (Field::Shaders, "settings.field.shaders"),
    (Field::BlockPack, "settings.field.block_pack"),
    (Field::BushyLeaves, "settings.field.bushy_leaves"),
    (Field::GroundCover, "settings.field.ground_cover"),
    (Field::Particles, "settings.field.particles"),
    (Field::Glow, "settings.field.glow"),
    (Field::GlobalLight, "settings.field.global_light"),
    (Field::DepthBlur, "settings.field.depth_blur"),
    (Field::RenderScale, "settings.field.render_scale"),
    (Field::Upscale, "settings.field.upscale"),
    (Field::UpscaleMethod, "settings.field.upscale_method"),
    (Field::Sharpness, "settings.field.sharpness"),
    (Field::FrameGen, "settings.field.frame_gen"),
    (Field::FpsCap, "settings.field.fps_cap"),
    (Field::ShowFps, "settings.field.show_fps"),
    (Field::LookPanel, "settings.field.look_panel"),
    (Field::UiStyle, "settings.field.ui_style"),
    (Field::UiBrightness, "settings.field.ui_brightness"),
    (Field::AdvancedTips, "settings.field.advanced_tips"),
    (Field::DevProbe, "settings.field.dev_probe"),
    (Field::ThreadAuto, "settings.field.thread_auto"),
    (Field::SimThreads, "settings.field.sim_threads"),
    (Field::ChunkThreads, "settings.field.chunk_threads"),
    (Field::Language, "settings.field.language"),
    (Field::SneakMode, "settings.field.sneak_mode"),
    (Field::SprintMode, "settings.field.sprint_mode"),
    (Field::InvertMouseY, "settings.field.invert_mouse_y"),
    (Field::InvertPadY, "settings.field.invert_pad_y"),
    (Field::VehicleTilt, "settings.field.vehicle_tilt"),
    (Field::BlastShake, "settings.field.blast_shake"),
    (Field::ToggleAttack, "settings.field.toggle_attack"),
    (Field::ToggleUse, "settings.field.toggle_use"),
    (Field::StickDeadzone, "settings.field.stick_deadzone"),
    (Field::TriggerThreshold, "settings.field.trigger_threshold"),
];
