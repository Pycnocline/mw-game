//! 标题菜单向宿主交出的动作与联机传输模式选项。

use crate::settings::Settings;

/// 联机连接页可选的传输模式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectMode {
    /// 先尝试 QUIC，超时或不可达时回退到加密 TCP。
    Auto,
    /// 仅使用 QUIC。
    Quic,
    /// 仅使用加密 TCP。
    Tcp,
}

impl ConnectMode {
    /// 按 `Auto -> QUIC -> TCP -> Auto` 顺序切换。
    pub fn next(self) -> Self {
        match self {
            Self::Auto => Self::Quic,
            Self::Quic => Self::Tcp,
            Self::Tcp => Self::Auto,
        }
    }

    /// 对应的本地化文案键。
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Auto => "ui.title.connect_mode_auto",
            Self::Quic => "ui.title.connect_mode_quic",
            Self::Tcp => "ui.title.connect_mode_tcp",
        }
    }
}

/// 新建世界时可选的世界配置类型。与运行时的 `WorldProfile` 解耦。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WorldProfileKind {
    /// 稳定世界：单线程、已验证规则。
    #[default]
    Stable,
    /// 测试世界：可启用区域并行与实验规则，不保证兼容稳定世界。
    Test,
}

impl WorldProfileKind {
    /// 在稳定与测试之间切换。
    pub fn next(self) -> Self {
        match self {
            Self::Stable => Self::Test,
            Self::Test => Self::Stable,
        }
    }

    /// 对应的本地化文案键。
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Stable => "ui.title.profile_stable",
            Self::Test => "ui.title.profile_test",
        }
    }
}

/// 标题菜单交给游戏处理的结果。
#[derive(Clone, Debug, PartialEq)]
pub enum TitleAction {
    /// 创建并进入新世界。`seed_text` 是玩家在新建页输入的种子文字，留空表示随机；
    /// 数字与文字怎么换成种子由调用方决定。
    CreateWorld {
        /// 玩家输入的种子文字，已去掉首尾空白。
        seed_text: String,
        /// 新建世界选定的配置类型。
        profile: WorldProfileKind,
    },
    /// 载入最近一次游玩的世界。
    Continue,
    /// 打开世界管理列表中选中的世界。
    OpenWorld {
        /// 目标世界标识。
        slug: String,
    },
    /// 请求连接至远程实时权威服务端。`ticket` 为原始 64 位十六进制或文件路径，仅内存传递。
    ConnectServer {
        /// 服务端地址（`ip:port`）。
        addr: String,
        /// SPKI SHA-256 指纹（私服）或公网域名。
        trust: String,
        /// 票据（64 位十六进制）或本地票据文件路径。
        ticket: String,
        /// 传输模式。
        mode: ConnectMode,
    },
    /// 重命名世界显示名。
    RenameWorld {
        /// 目标世界标识。
        slug: String,
        /// 新的显示名。
        new_name: String,
    },
    /// 复制世界存档。
    CopyWorld {
        /// 源世界标识。
        slug: String,
    },
    /// 手动创建世界备份。
    BackupWorld {
        /// 目标世界标识。
        slug: String,
    },
    /// 从指定备份恢复世界。
    RestoreBackup {
        /// 目标世界标识。
        slug: String,
        /// 要恢复的备份目录名。
        backup: String,
    },
    /// 二次确认后删除世界存档。
    DeleteWorld {
        /// 目标世界标识。
        slug: String,
        /// 玩家输入的确认标识，必须与 `slug` 一致。
        confirm_slug: String,
    },
    /// 设置改动，随时生效。
    SettingsChanged(Settings),
    /// 离开设置页，调用方应把设置落盘。
    SettingsDone(Settings),
    /// 玩家关闭标题页的新崩溃提示横幅，调用方应记录该文件已读。
    DismissCrashBanner {
        /// 被关闭的崩溃报告文件名。
        file_name: String,
    },
    /// 退出游戏。
    Exit,
}
