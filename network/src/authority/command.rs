//! 实时权威命令与回执的规范编码与解码。所有内容标识均为稳定名称。

use anyhow::{Context, Result};
use mw_world::ChunkPos;

pub(crate) const CMD_REQUEST: &[u8; 4] = b"MWC1";
pub(crate) const MAX_CMD_LEN: usize = 4096;
/// `Use` 的放置环境编码取它表示“不带环境”：按手持方块原样放，线上用旧的定长编码。
pub const LOOK_NONE: u8 = mw_world::LOOK_NONE;

/// 客户端可提交至实时权威服务端的写操作命令。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuthorityCommand {
    /// 在指定世界方块坐标放置稳定名称对应的方块。
    PlaceBlock {
        /// 世界方块坐标 `[x, y, z]`。
        pos: [i32; 3],
        /// 稳定方块名称（例如 `"base:stone"`）。
        block: String,
    },
    /// 背包槽位操作，只作用于发令玩家自己的服务端背包。
    ///
    /// `kind`：0 点选、1 拖放、2 快速移动、3 选中快捷栏；4 起与 `mw_actions` 的背包操作同号：
    /// 4 副手、收纳包、升级槽、背部槽与合成格点选（合成格是 `slot2` 4），5 整理，6 切换锁定，
    /// 7 清合成格，8 从光标放下若干件。`expect_rev` 为客户端所见的玩家修订，
    /// 与服务端不符则整条拒绝，0 表示不核对。
    Inv {
        /// 操作种类。
        kind: u8,
        /// 主格号。
        slot: u16,
        /// 副格号，仅拖放用。
        slot2: u16,
        /// 按键。
        button: u8,
        /// 客户端预期的玩家修订。
        expect_rev: u64,
    },
    /// 挖掘方块。工具取服务端权威手持，不收客户端槽号。
    ///
    /// `expect_chunk_rev` 是客户端所见的目标区块修订，与服务端不符则整条拒绝，0 表示不核对。
    Break {
        /// 被挖方块的世界坐标。
        pos: [i32; 3],
        /// 命中面：0 为 +x，1 为 -x，2 为 +y，3 为 -y，4 为 +z，5 为 -z。
        face: u8,
        /// 客户端预期的目标区块修订。
        expect_chunk_rev: u64,
    },
    /// 使用方块：放置手持方块、开门。`pos` 是被点击的方块，放置位置为其 `face` 面的相邻格。
    ///
    /// `look` 是放置环境的一字节编码（`mw_world::Placement::to_code`），服务端据此在状态族
    /// （台阶、楼梯、朝向方块）里选变体；[`LOOK_NONE`] 表示按手持方块原样放，线上编码与旧版逐字节相同。
    Use {
        /// 被点击方块的世界坐标。
        pos: [i32; 3],
        /// 命中面，编号同 [`Self::Break`]。
        face: u8,
        /// 使用的手，目前只有 0（主手）。
        hand: u8,
        /// 放置环境编码，或 [`LOOK_NONE`]。
        look: u8,
        /// 客户端预期的目标区块修订，0 表示不核对。
        expect_chunk_rev: u64,
    },
    /// 拾取地面掉落堆。目标区块由服务端按掉落所在位置判定。
    Pickup {
        /// 掉落编号。
        drop_id: u64,
        /// 客户端预期的掉落域修订，0 表示不核对。
        expect_drop_rev: u64,
    },
    /// 近战攻击一个生物（选装战斗包）。伤害取服务端权威手持物，不收客户端的数值；
    /// 目标是否在触及范围内、是不是敌怪都由服务端核对。没有目标区块，写权限不适用。
    Attack {
        /// 被攻击生物的编号。
        actor_id: u64,
    },
    /// 用手持物喂工作犬（选装战斗包）。手持物、触达与进度都由服务端判定。
    FeedHound {
        /// 工作犬的生物编号。
        actor_id: u64,
    },
    /// 箱包互转或光标点选箱格，作用于发令玩家与目标容器。
    ///
    /// `kind`：0 取出整份、1 放入手持、2 左键点选箱格、3 右键点选箱格、4 从光标放下 `count` 件。
    /// `expect_rev` 是客户端所见的容器修订，与服务端不符则整条拒绝，0 表示不核对。
    Container {
        /// 容器方块的世界坐标。
        pos: [i32; 3],
        /// 转移方式。
        kind: u8,
        /// 箱格序号。
        slot: u16,
        /// 件数。
        count: u32,
        /// 客户端预期的容器修订。
        expect_rev: u64,
    },
    /// 吃主背包第 `slot` 格的食物一份：饮食域核对能吃，玩家域扣一件，同一次提交。
    /// 只作用于发令玩家自己；饱腹已满、轻松强度、创造模式或不是食物都整条拒绝。
    Eat {
        /// 主背包格号，只决定吃的是什么，实际按物品键从背包后部往前扣一件。
        slot: u16,
    },
    /// 切换木门：`lower` 是下半格，上下两半在同一次提交里一起改。
    Door {
        /// 下半格的世界坐标。
        lower: [i32; 3],
        /// 客户端预期的目标区块修订，0 表示不核对。
        expect_chunk_rev: u64,
    },
    /// 右键状态方块（开合、转导线、凿裂纹面）：钥匙、镐与门洞内的人都取服务端权威状态。
    Interact {
        /// 被点击方块的世界坐标。
        pos: [i32; 3],
    },
    /// 睡在床上：绑定个人重生点；服务器上只有发令玩家在线时才跳到下一次日出（白天或天气不允许时只绑定）。
    Sleep {
        /// 床的世界坐标。
        bed: [i32; 3],
    },
    /// 取合成格成品，规则同 `mw_actions::Action::Craft`，只作用于发令玩家自己的服务端合成格与背包。
    Craft {
        /// 合成格边长，2（随身）或 3（工作台）。
        dim: u8,
        /// 0 做一份放到光标，1 反复做直到背包放不下。
        mode: u8,
    },
    /// 关窗：合成格与光标上的物品退回背包，放不下的留在原处。没有可退的也算成功。
    GridClear,
    /// 丢出手持格（`from` 0）或光标（`from` 1）上的 `count` 件，方向由 `aim` 给出。
    Throw {
        /// 来源：0 手持格，1 光标。
        from: u8,
        /// 丢出件数，至少 1。
        count: u32,
        /// 水平角与俯仰角，`mw_actions::encode_aim` 的编码。
        aim: [u16; 2],
    },
    /// 创造物品栏取物，只有创造模式能用。
    Palette {
        /// 物品表序号；垃圾格操作不用。
        item: u32,
        /// 0 左键、1 右键、2 放进背包、3 垃圾格、4 取满。
        button: u8,
    },
    /// 工厂窗口操作：往机器放入物品（`kind` 0）、给发电机加燃料（1）或从机器取走成品（2）。
    ///
    /// 件数按机器空位、背包现有量与输出口库存截断，回执的修订是提交后的工厂域修订。
    /// `expect_rev` 是客户端所见的工厂域修订，与服务端不符则整条拒绝，0 表示不核对。
    Factory {
        /// 机器方块的世界坐标。
        pos: [i32; 3],
        /// 操作种类编码，见 `mw_mod_factory::Kind::code`。
        kind: u8,
        /// 物品稳定名称，不带命名空间前缀。
        item: String,
        /// 请求件数，至少 1。
        count: u32,
        /// 客户端预期的工厂域修订。
        expect_rev: u64,
    },
    /// 死后重生：体征与饱腹恢复，回到绑定且仍在的床边，否则回到出生点。只有死亡中的发令玩家能用。
    Respawn,
    /// 玩家意图：只说要做什么，数值由服务端从权威状态推出（见 `mw_packs::translate_intent`）。
    Intent {
        /// 目标系统标识。
        system: String,
        /// 动作名。
        verb: String,
        /// 动作参数（格号、研究项之类）。
        arg: String,
    },
}

pub(super) fn chunk_of_block(pos: &[i32; 3]) -> ChunkPos {
    let [x, y, z] = pos.map(|c| c.div_euclid(mw_world::CHUNK_SIZE));
    ChunkPos::new(x, y, z)
}

impl AuthorityCommand {
    /// 返回该命令作用的目标区块坐标，供服务端鉴权校验。
    pub fn chunk_pos(&self) -> ChunkPos {
        match self {
            // 背包与拾取在命令里没有坐标：拾取的区块由服务端按掉落位置判定。
            Self::Inv { .. }
            | Self::Pickup { .. }
            | Self::Eat { .. }
            | Self::Attack { .. }
            | Self::FeedHound { .. }
            | Self::Craft { .. }
            | Self::GridClear
            | Self::Throw { .. }
            | Self::Palette { .. }
            | Self::Respawn
            | Self::Intent { .. } => ChunkPos::new(0, 0, 0),
            Self::Door { lower: pos, .. } | Self::Sleep { bed: pos } | Self::Interact { pos } => {
                chunk_of_block(pos)
            }
            Self::PlaceBlock { pos, .. }
            | Self::Break { pos, .. }
            | Self::Use { pos, .. }
            | Self::Factory { pos, .. }
            | Self::Container { pos, .. } => chunk_of_block(pos),
        }
    }

    /// 回执里的目标区块是否与本命令相符。拾取的区块只有服务端知道，客户端不核对。
    pub fn receipt_target_ok(&self, chunk: ChunkPos) -> bool {
        matches!(self, Self::Pickup { .. } | Self::Attack { .. }) || chunk == self.chunk_pos()
    }

    /// 需要区块写权限的目标区块；只改自己背包的命令没有。
    pub fn grant_chunk(&self) -> Option<ChunkPos> {
        match self {
            // 手持同频入口既不读写目标格，也不要求订阅远端箱区块。实体箱命令仍核对区块。
            Self::Factory {
                pos, kind, item, ..
            } if *pos == mw_mod_factory::frequency::HAND
                && *kind == mw_mod_factory::Kind::Configure.code()
                && mw_mod_factory::frequency::Command::parse(item).is_some() =>
            {
                None
            }
            Self::Inv { .. }
            | Self::Pickup { .. }
            | Self::Eat { .. }
            | Self::Attack { .. }
            | Self::FeedHound { .. }
            | Self::Craft { .. }
            | Self::GridClear
            | Self::Throw { .. }
            | Self::Palette { .. }
            | Self::Respawn
            | Self::Intent { .. } => None,
            Self::Door { .. }
            | Self::Sleep { .. }
            | Self::Interact { .. }
            | Self::PlaceBlock { .. }
            | Self::Break { .. }
            | Self::Use { .. }
            | Self::Factory { .. }
            | Self::Container { .. } => Some(self.chunk_pos()),
        }
    }

    pub(super) fn to_runtime_payload(&self) -> Vec<u8> {
        match self {
            Self::PlaceBlock { pos, block } => {
                format!("place {} {} {} {block}", pos[0], pos[1], pos[2]).into_bytes()
            }
            // 其余命令不经文本载荷，由宿主按各域暂存差量提交。
            _ => Vec::new(),
        }
    }
}

/// 实时权威服务端提交命令后返回的幂等回执。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandReceipt {
    /// 命令作用的目标区块坐标。
    pub chunk: ChunkPos,
    /// 命令生效时的地形系统修订号。
    pub revision: u64,
    /// 命令生效后的累计放置次数。
    pub placements: u64,
}

impl CommandReceipt {
    /// 编码为 28 字节规范小端序列。
    pub fn encode(self) -> [u8; 28] {
        let mut out = [0u8; 28];
        out[0..4].copy_from_slice(&self.chunk.x.to_le_bytes());
        out[4..8].copy_from_slice(&self.chunk.y.to_le_bytes());
        out[8..12].copy_from_slice(&self.chunk.z.to_le_bytes());
        out[12..20].copy_from_slice(&self.revision.to_le_bytes());
        out[20..28].copy_from_slice(&self.placements.to_le_bytes());
        out
    }

    /// 从 28 字节小端序列解码回执。
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        let raw: &[u8; 28] = bytes.try_into().context("invalid command receipt length")?;
        let chunk = ChunkPos::new(
            i32::from_le_bytes(raw[0..4].try_into()?),
            i32::from_le_bytes(raw[4..8].try_into()?),
            i32::from_le_bytes(raw[8..12].try_into()?),
        );
        let revision = u64::from_le_bytes(raw[12..20].try_into()?);
        let placements = u64::from_le_bytes(raw[20..28].try_into()?);
        Ok(Self {
            chunk,
            revision,
            placements,
        })
    }
}
