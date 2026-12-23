//! 主线程提交给联机工作线程的命令，以及到线上命令的映射。

use crate::AuthorityCommand;

/// 由主线程提交给联机工作线程的命令。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionCmd {
    /// 在指定世界坐标放置稳定方块名对应的方块。
    PlaceBlock {
        /// 世界方块坐标 `[x, y, z]`。
        pos: [i32; 3],
        /// 稳定方块注册名（如 `"base:stone"`）。
        block: String,
    },
    /// 挖掘指定世界坐标的方块。工具与掉落都由服务端按权威背包判定。
    BreakBlock {
        /// 世界方块坐标 `[x, y, z]`。
        pos: [i32; 3],
    },
    /// 拾取地面掉落堆。
    Pickup {
        /// 场景里的掉落编号。
        drop_id: u64,
    },
    /// 箱包互转或光标点选箱格。种类含义见 [`AuthorityCommand::Container`]。
    Container {
        /// 容器方块坐标。
        pos: [i32; 3],
        /// 转移方式。
        kind: u8,
        /// 箱格序号。
        slot: u16,
        /// 件数。
        count: u32,
        /// 客户端所见的容器修订，0 表示不核对。
        expect_rev: u64,
    },
    /// 背包槽位操作，只作用于自己的服务端背包。种类与槽位含义见 [`AuthorityCommand::Inv`]。
    Inv {
        /// 0 点选、1 拖放、2 快速移动、3 选中快捷栏。
        kind: u8,
        /// 主格号。
        slot: u16,
        /// 副格号，仅拖放用。
        slot2: u16,
        /// 按键。
        button: u8,
        /// 客户端所见的玩家修订，0 表示不核对。
        expect_rev: u64,
    },
    /// 吃主背包第 `slot` 格的食物一份。映射见 `cmd_life`。
    Eat {
        /// 主背包格号。
        slot: u16,
    },
    /// 用手持物喂工作犬。
    FeedHound {
        /// 工作犬编号。
        actor_id: u64,
    },
    /// 照料牲畜：挤奶、剪毛、手喂繁殖或催熟幼体。
    TendAnimal {
        /// 牲畜编号。
        actor_id: u64,
    },
    /// 村民的请来、买卖和送走。见 [`AuthorityCommand::Village`]。
    Village {
        /// 操作号。
        op: u8,
        /// 村民编号。
        id: u64,
        /// 落脚点（毫米）。
        pos_mm: [i32; 3],
        /// 货单条目名。
        offer: String,
    },
    /// 船的放置与上、下、收。见 [`AuthorityCommand::Boat`]。
    Boat {
        /// 操作号。
        op: u8,
        /// 实体编号。
        id: u64,
        /// 放置点（毫米）。
        pos_mm: [i32; 3],
    },
    /// 载具的出发、上、下、停和放下整车。见 [`AuthorityCommand::Vehicle`]。
    Vehicle {
        /// 操作号。
        op: u8,
        /// 载具编号，放下整车时是朝向。
        id: u32,
        /// 出发时核心的坐标，或放下整车的位置。
        pos: [i32; 3],
    },
    /// 站在载具或大环上挖一格或放一格。见 [`AuthorityCommand::Deck`]。
    Deck(mw_network::authority::DeckEdit),
    /// 指挥台上的工程命令。见 [`AuthorityCommand::Crew`]。
    Crew {
        /// 指挥台方块的世界坐标。
        post: [i32; 3],
        /// 具体命令。
        order: mw_network::authority::CrewOrder,
    },
    /// 右键状态方块（开合、转导线、凿裂纹面）。
    Interact {
        /// 被点击方块的世界坐标。
        pos: [i32; 3],
    },
    /// 区域建造器右键：选区两角与是否潜行。
    Area(Option<[[i32; 3]; 2]>, bool),
    /// 给一片信号芯片装内容。见 [`AuthorityCommand::Chip`]。
    Chip {
        /// 芯片的世界坐标。
        pos: [i32; 3],
        /// 内容从哪来。
        from: mw_network::authority::ChipSource,
    },
    /// 切换木门，`lower` 是下半格。映射见 `cmd_life`。
    Door {
        /// 下半格的世界坐标。
        lower: [i32; 3],
    },
    /// 睡在床上：绑定重生点，只有自己在线且夜里才跳夜。映射见 `cmd_life`。
    Sleep {
        /// 床的世界坐标。
        bed: [i32; 3],
    },
    /// 近战攻击一个生物。命中、伤害、掉落与击杀奖励都由服务端按权威状态判定。
    Attack {
        /// 目标生物编号。
        actor_id: u64,
    },
    /// 死后重生：服务端复原体征并把玩家放回床边或出生点，确认后客户端按新位置重新入场。映射见 `cmd_life`。
    Respawn,
    /// 取合成格成品。映射见 `cmd_craft`。
    Craft {
        /// 合成格边长，2（随身）或 3（工作台）。
        dim: u8,
        /// 0 做一份放到光标，1 反复做直到背包放不下。
        mode: u8,
    },
    /// 关窗：合成格与光标上的物品退回背包。
    GridClear,
    /// 丢出手持格（`from` 0）或光标（`from` 1）上的 `count` 件。
    Throw {
        /// 来源：0 手持格，1 光标。
        from: u8,
        /// 件数。
        count: u32,
        /// 水平角与俯仰角，`mw_actions::encode_aim` 的编码。
        aim: [u16; 2],
    },
    /// 创造物品栏取物，只有创造模式能用。
    Palette {
        /// 物品表序号。
        item: u32,
        /// 按键，见 [`AuthorityCommand::Palette`]。
        button: u8,
    },
    /// 库网终端上的操作。
    Vault {
        /// 终端方块的世界坐标。
        pos: [i32; 3],
        /// 具体操作。
        op: mw_network::authority::VaultOp,
    },
    /// 工厂窗口操作：放入机器、给发电机加燃料、从机器取走成品。映射见 `cmd_factory`。
    Factory {
        /// 机器方块的世界坐标。
        pos: [i32; 3],
        /// 操作种类编码，见 `mw_mod_factory::Kind::code`：0 放入、1 加燃料、2 取走。
        kind: u8,
        /// 物品稳定名称。
        item: String,
        /// 请求件数，至少 1。
        count: u32,
        /// 客户端所见的工厂域修订，0 表示不核对。
        expect_rev: u64,
    },
    /// 点击方块的一面放置手持方块，带放置环境编码；服务端据此选状态族变体。
    UseBlock {
        /// 被点击方块的世界坐标。
        pos: [i32; 3],
        /// 命中面。
        face: u8,
        /// 放置环境编码，`LOOK_NONE` 表示按手持方块原样放。
        look: u8,
    },
    /// 玩家意图：数值由服务端推出，见 [`AuthorityCommand::Intent`]。
    Intent {
        /// 目标系统标识。
        system: String,
        /// 动作名。
        verb: String,
        /// 动作参数。
        arg: String,
    },
}

impl SessionCmd {
    pub(crate) fn into_authority(self) -> AuthorityCommand {
        match self {
            Self::PlaceBlock { pos, block } => AuthorityCommand::PlaceBlock { pos, block },
            // 命中面服务端不用于挖掘，这里固定取顶面；区块修订 0 表示不核对。
            Self::BreakBlock { pos } => AuthorityCommand::Break {
                pos,
                face: 2,
                expect_chunk_rev: 0,
            },
            Self::Pickup { drop_id } => AuthorityCommand::Pickup {
                drop_id,
                expect_drop_rev: 0,
            },
            Self::Container {
                pos,
                kind,
                slot,
                count,
                expect_rev,
            } => AuthorityCommand::Container {
                pos,
                kind,
                slot,
                count,
                expect_rev,
            },
            Self::Attack { actor_id } => AuthorityCommand::Attack { actor_id },
            Self::Boat { op, id, pos_mm } => AuthorityCommand::Boat { op, id, pos_mm },
            Self::Vehicle { op, id, pos } => AuthorityCommand::Vehicle { op, id, pos },
            Self::Deck(edit) => AuthorityCommand::Deck(edit),
            Self::Crew { post, order } => AuthorityCommand::Crew { post, order },
            Self::Village {
                op,
                id,
                pos_mm,
                offer,
            } => AuthorityCommand::Village {
                op,
                id,
                pos_mm,
                offer,
            },
            Self::Interact { pos } => AuthorityCommand::Interact { pos },
            Self::Chip { pos, from } => AuthorityCommand::Chip { pos, from },
            Self::Area(corners, sneak) => AuthorityCommand::Area { corners, sneak },
            Self::FeedHound { actor_id } => AuthorityCommand::FeedHound { actor_id },
            Self::TendAnimal { actor_id } => AuthorityCommand::TendAnimal { actor_id },
            Self::Inv {
                kind,
                slot,
                slot2,
                button,
                expect_rev,
            } => AuthorityCommand::Inv {
                kind,
                slot,
                slot2,
                button,
                expect_rev,
            },
            Self::Vault { pos, op } => AuthorityCommand::Vault { pos, op },
            Self::Factory {
                pos,
                kind,
                item,
                count,
                expect_rev,
            } => AuthorityCommand::Factory {
                pos,
                kind,
                item,
                count,
                expect_rev,
            },
            Self::Intent { system, verb, arg } => AuthorityCommand::Intent { system, verb, arg },
            life @ (Self::Eat { .. } | Self::Door { .. } | Self::Sleep { .. } | Self::Respawn) => {
                life.life_authority()
            }
            craft @ (Self::Craft { .. }
            | Self::GridClear
            | Self::Throw { .. }
            | Self::Palette { .. }
            | Self::UseBlock { .. }) => craft.craft_authority(),
        }
    }
}
