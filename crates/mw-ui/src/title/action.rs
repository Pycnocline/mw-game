//! 标题菜单向宿主交出的动作。

use crate::settings::Settings;

/// 试玩页里的一类场景，宿主用 `Title::with_trials` 交给标题菜单。
pub struct TrialGroup {
    pub id: &'static str,
    /// 场景标识，按显示顺序。
    pub trials: Vec<&'static str>,
}

/// 新建世界时可选的世界配置类型。与运行时的 `WorldProfile` 解耦。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WorldProfileKind {
    /// 稳定世界：单线程、已验证规则。
    #[default]
    Stable,
    /// 测试世界：可启用区域并行与实验规则，不保证兼容稳定世界。
    Test,
    /// 废城探险：按稳定世界的规则运行，地图换成固定的失电街区。
    Expedition,
}

impl WorldProfileKind {
    /// 按稳定、测试、废城探险的顺序轮换。
    pub fn next(self) -> Self {
        match self {
            Self::Stable => Self::Test,
            Self::Test => Self::Expedition,
            Self::Expedition => Self::Stable,
        }
    }

    /// 对应的本地化文案键。
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Stable => "ui.title.profile_stable",
            Self::Test => "ui.title.profile_test",
            Self::Expedition => "ui.title.profile_expedition",
        }
    }
}

/// 新建世界时可选的编译期玩法包开关集合。与运行时的 `PackConfig` 解耦。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PackSelection {
    /// 是否启用工厂玩法包。
    pub factory: bool,
    /// 是否启用库网玩法包（启用时自动包含工厂玩法包）。
    pub vault: bool,
    /// 是否启用农耕玩法包。
    pub farm: bool,
    /// 是否启用畜牧玩法包。
    pub husbandry: bool,
    /// 是否启用战斗玩法包。
    pub combat: bool,
}

impl Default for PackSelection {
    fn default() -> Self {
        Self {
            factory: true,
            vault: true,
            farm: true,
            husbandry: true,
            combat: true,
        }
    }
}

impl PackSelection {
    /// 纯底座空包配置：关闭全部可选玩法包。
    pub const fn sandbox_only() -> Self {
        Self {
            factory: false,
            vault: false,
            farm: false,
            husbandry: false,
            combat: false,
        }
    }

    /// 切换指定序号（0=工厂，1=库网，2=农耕，3=畜牧，4=战斗）的开关。
    pub fn toggle(&mut self, index: usize) {
        match index {
            0 => {
                self.factory = !self.factory;
                if !self.factory {
                    self.vault = false;
                }
            }
            1 => {
                self.vault = !self.vault;
                if self.vault {
                    self.factory = true;
                }
            }
            2 => self.farm = !self.farm,
            3 => self.husbandry = !self.husbandry,
            4 => self.combat = !self.combat,
            _ => {}
        }
    }

    /// 在建档页只显示宿主可用的选项，显示位置和开关编号可能不同。
    pub(super) fn indices(self) -> impl Iterator<Item = usize> {
        (0..5).filter(move |&index| self.get(index))
    }

    /// 读取指定序号玩法包当前是否启用。
    pub const fn get(self, index: usize) -> bool {
        match index {
            0 => self.factory,
            1 => self.vault,
            2 => self.farm,
            3 => self.husbandry,
            4 => self.combat,
            _ => false,
        }
    }

    /// 返回指定序号玩法包的本地化名称键。
    pub const fn label_key(index: usize) -> &'static str {
        match index {
            0 => "ui.title.pack_factory",
            1 => "ui.title.pack_vault",
            2 => "ui.title.pack_farm",
            3 => "ui.title.pack_husbandry",
            _ => "ui.title.pack_combat",
        }
    }
}

/// 联机走哪种协议。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConnectMode {
    /// 先 QUIC，连不上就用 TCP。
    #[default]
    Auto,
    /// 只用 QUIC（UDP）。
    Quic,
    /// 只用 TCP。
    Tcp,
}

impl ConnectMode {
    /// 按自动、QUIC、TCP 的顺序轮换。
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
        /// 地形是否选了超平坦。废城探险的固定地图恒为 `false`。
        flat: bool,
        /// 新建世界选定的可选玩法包开关。
        packs: PackSelection,
    },
    /// 载入最近一次游玩的世界。
    Continue,
    /// 现搭并进入一个功能试玩场景。
    OpenTrial {
        /// 场景标识，来自 `Title::with_trials`。
        id: &'static str,
    },
    /// 打开世界管理列表中选中的世界。
    OpenWorld {
        /// 目标世界标识。
        slug: String,
    },
    /// 请求用账号进入远程服务端。密码仅在内存传递。
    ConnectServer {
        /// 服务端地址，`主机` 或 `主机:端口`。
        addr: String,
        /// 账号名。
        name: String,
        /// 密码；为空表示用这台电脑记住的登录。
        password: String,
        /// 邀请码，服主没设时留空。
        invite: String,
        /// 为真时注册新账号，否则登录。
        register: bool,
        /// 走哪种协议。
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
    /// 在系统的文件管理器里打开存档根目录。
    OpenSaveFolder,
    /// 设置页点了“性能测试…”。
    PerfTest,
    /// 设置改动，随时生效。
    SettingsChanged(Box<Settings>),
    /// 离开设置页，调用方应把设置落盘。
    SettingsDone(Box<Settings>),
    /// 玩家关闭标题页的新崩溃提示横幅，调用方应记录该文件已读。
    DismissCrashBanner {
        /// 被关闭的崩溃报告文件名。
        file_name: String,
    },
    /// 退出游戏。
    Exit,
}
