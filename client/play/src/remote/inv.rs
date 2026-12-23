//! 联机背包与拾取：服务端背包的解码，以及把本机的选格和靠近掉落物转成待发命令。
//!
//! 本机背包只是服务端背包的预测副本：界面操作先在本机生效并同时发给服务端，之后以
//! 服务端快照为准。这里不碰网络，由宿主取走 [`RemoteCmd`] 再发出。

use crate::VoxelGame;
use mw_items::{ItemRegistry, PlayerInv};
use std::collections::BTreeMap;

/// 一次拾取请求在多久内不重复发出。
const ASK_AGAIN_MS: u32 = 1_000;
/// 本机判断“靠近”的半径，米。小于服务端的触达上限，避免被拒后反复重试。
const NEAR_M: f32 = 1.8;

/// 本帧要发给服务端的命令。字段含义同联机背包命令。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RemoteCmd {
    /// 拾取地面掉落堆。
    Pickup {
        /// 掉落编号。
        drop_id: u64,
    },
    /// 近战攻击一个敌怪，伤害与击杀结算在服务端。
    Attack {
        /// 目标生物编号。
        actor_id: u64,
    },
    /// 用手持物喂工作犬，结果由服务端用聊天栏告知。
    FeedHound {
        /// 工作犬编号。
        actor_id: u64,
    },
    /// 用手持物照料牲畜（挤奶、剪毛或喂食），结果由服务端告知。
    TendAnimal { actor_id: u64 },
    /// 背包槽位操作。
    Inv {
        /// 0 点选、1 拖放、2 快速移动、3 选中快捷栏。
        kind: u8,
        /// 主格号。
        slot: u16,
        /// 副格号，仅拖放用。
        slot2: u16,
        /// 按键。
        button: u8,
    },
    /// 取合成格成品。
    Craft {
        /// 合成格边长，2 或 3。
        dim: u8,
        /// 0 做一份放到光标，1 反复做直到背包放不下。
        mode: u8,
    },
    /// 丢出手持格（0）或光标（1）上的若干件。
    Throw {
        /// 来源：0 手持格，1 光标。
        from: u8,
        /// 件数。
        count: u32,
        /// 水平角与俯仰角，[`crate::encode_aim`] 的编码。
        aim: [u16; 2],
    },
    /// 创造物品栏取物。
    Palette {
        /// 物品表序号。
        item: u32,
        /// 按键。
        button: u8,
    },
    /// 村民：请来（`op` 0）、按条目成交（1）、送走（2）。
    Village {
        /// 操作号。
        op: u8,
        /// 村民编号，请来时为 0。
        id: u64,
        /// 落脚点（毫米），其余操作为零。
        pos_mm: [i32; 3],
        /// 货单条目名。
        offer: String,
    },
    /// 载具命令：放船（`op` 0）、上（1）、下（2）、收（3）、放矿车（4）。
    Boat {
        /// 操作号。
        op: u8,
        /// 船的实体编号，放置时为 0。
        id: u64,
        /// 放置点（毫米），其余操作为零。
        pos_mm: [i32; 3],
    },
    /// 载具的出发（`op` 0）、坐上（1）、下来（2）、停车（3）、放下整车（4）。
    Vehicle {
        /// 操作号。
        op: u8,
        /// 载具编号，放下整车时是朝向，出发和下来时为 0。
        id: u32,
        /// 出发时核心的坐标，或放下整车的位置，其余操作为零。
        pos: [i32; 3],
    },
    /// 站在载具上挖一格或放一格。
    Deck(mw_fleet::DeckEdit),
    /// 指挥台上的工程命令，结论与进展由服务端用聊天栏告知。
    Crew {
        /// 指挥台方块坐标。
        post: [i32; 3],
        /// 具体命令。
        order: mw_crew::Order,
    },
    /// 箱包互转或光标点选箱格。
    Container {
        /// 容器方块坐标。
        pos: [i32; 3],
        /// 0 取出整份、1 放入手持、2 左键点选、3 右键点选、4 从光标放下。
        kind: u8,
        /// 箱格序号。
        slot: u16,
        /// 件数。
        count: u32,
    },
    /// 吃主背包第 `slot` 格的食物一份。
    Eat {
        /// 主背包格号。
        slot: u16,
    },
    /// 切换木门，`lower` 是下半格。
    Door {
        /// 下半格的世界坐标。
        lower: [i32; 3],
    },
    /// 右键状态方块：开合、转导线或凿裂纹面，由服务端裁决。
    Interact {
        /// 方块坐标。
        pos: [i32; 3],
    },
    /// 区域建造器右键：选区两角与是否潜行，其余由服务端取。
    Area(Option<[[i32; 3]; 2]>, bool),
    /// 给一片信号芯片装内容，由服务端裁决。
    Chip {
        /// 芯片坐标。
        pos: [i32; 3],
        /// 内容从哪来。
        from: mw_circuit::ChipSource,
    },
    /// 睡在 `bed` 处的床上。
    Sleep {
        /// 床的世界坐标。
        bed: [i32; 3],
    },
    /// 用手持名单卡切换吸物箱过滤。服务端重新校验主手和目标。
    VacuumCard {
        /// 被点击的吸物箱坐标。
        pos: [i32; 3],
    },
    /// 手持工具对方块使用。服务端重新校验主手和目标。
    ToolUse {
        /// 被点击的方块坐标。
        pos: [i32; 3],
    },
    /// 顺带做的农活（按住扫过的格、周围八格）：发的命令同 `ToolUse`，服务端拒绝时不提示。
    FarmSweep {
        /// 使用的方块坐标。
        pos: [i32; 3],
    },
    /// 死后重生。
    Respawn,
    /// 玩家意图（研究登记、解锁之类），结论由服务端用聊天栏告知。
    Intent {
        /// 目标系统标识。
        system: String,
        /// 动作名。
        verb: String,
        /// 动作参数。
        arg: String,
    },
}

/// 命令的结论要不要告诉玩家。背包与拾取没有画面预测，抢拾失败很常见，所以默认不打扰。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tell {
    /// 成败都不提示，以服务端回来的背包为准。
    Quiet,
    /// 被拒时提示原因。
    Fail,
    /// 被拒时提示原因；成功时提示已睡下、重生点已绑到这张床。
    Slept,
    /// 被拒时提示原因，并让本机重新允许按键重试；成功时收起死亡画面。
    Respawn,
    /// 名单切换由服务端确认，客户端不预测箱内样品。
    VacuumCard,
    /// 上船：被拒时提示原因并让本机下来。
    Board,
    /// 使用方块（工厂命令）：被拒时不提示；成功时按回执里的编码提示结果。
    Use,
}

impl RemoteCmd {
    /// 这条命令的结论怎么告诉玩家。
    pub fn tell(&self) -> Tell {
        match self {
            Self::Eat { .. }
            | Self::Door { .. }
            | Self::ToolUse { .. }
            | Self::Interact { .. }
            | Self::Chip { .. } => Tell::Fail,
            // 成不成服务端都发一条话，本机不再另提示。
            Self::Area(..) => Tell::Quiet,
            Self::Sleep { .. } => Tell::Slept,
            Self::Boat { op: 1, .. } => Tell::Board,
            Self::Boat {
                op: 0 | 3 | 4 | 5, ..
            } => Tell::Fail,
            Self::Village { .. } => Tell::Fail,
            Self::VacuumCard { .. } => Tell::VacuumCard,
            Self::Respawn => Tell::Respawn,
            _ => Tell::Quiet,
        }
    }
}

/// 已选格与已问过的掉落。只存在于联机局。
#[derive(Default)]
pub(crate) struct Sync {
    /// 服务端已知的手持格；`None` 表示还没对过。
    pub(super) selected: Option<usize>,
    asked: BTreeMap<u64, u32>,
    /// 本帧选中、尚未发出的攻击目标。
    pub(super) attack: Option<u64>,
    /// 本帧攒下、尚未发出的使用类命令：进食、开门、睡觉。
    pub(super) uses: Vec<RemoteCmd>,
    /// 右键时记下、等机器内容回来再执行的快速操作。
    #[cfg(feature = "factory")]
    pub(super) quick: BTreeMap<mw_world::BlockPos, super::quick::Ask>,
    /// 蓝图和批量套配方排着的活儿。
    #[cfg(feature = "factory")]
    pub(super) jobs: Vec<super::build::Job>,
    /// 这一帧要发的机器查询。
    #[cfg(feature = "factory")]
    pub(super) queries: Vec<[i32; 3]>,
    /// 服务端通知过的死亡与重生请求的进度。
    pub(super) death: super::respawn::Death,
}

/// 解码服务端发来的背包。物品键对不上或数据损坏时返回错误，调用方应保留原背包。
pub fn decode_server_inventory(items: &ItemRegistry, data: &[u8]) -> Result<PlayerInv, String> {
    mw_player_store::decode_inv(items, data).map_err(|e| e.to_string())
}

impl VoxelGame {
    /// 收到服务端背包后调用：手持格以服务端为准，之后只在本机改选时才发选格命令。
    pub fn adopt_server_selection(&mut self, selected: usize) {
        self.player.hotbar.select(selected);
        if let Some(edits) = &mut self.remote_edits {
            edits.sync.selected = Some(selected);
        }
    }

    /// 本机手持格与服务端不一致时给出选格命令。服务端背包未到之前不发。
    pub fn remote_select_cmd(&mut self) -> Option<RemoteCmd> {
        let now = self.player.hotbar.selected();
        let sync = &mut self.remote_edits.as_mut()?.sync;
        if sync.selected? == now {
            return None;
        }
        sync.selected = Some(now);
        Some(RemoteCmd::Inv {
            kind: 3,
            slot: u16::try_from(now).ok()?,
            slot2: 0,
            button: 0,
        })
    }

    /// 取走本帧攒下的使用类命令，按发生先后。
    pub fn remote_use_cmds(&mut self) -> Vec<RemoteCmd> {
        self.remote_edits
            .as_mut()
            .map(|e| std::mem::take(&mut e.sync.uses))
            .unwrap_or_default()
    }

    /// 玩家附近、近期没有请求过的掉落堆。同一堆在冷却内不重复发，服务端按先后决定归属。
    pub fn remote_pickups(&mut self, dt_ms: u32) -> Vec<RemoteCmd> {
        let center = (self.player.body.pos + glam::DVec3::new(0., 0.9, 0.)).as_vec3();
        let (Some(life), Some(edits)) = (&self.remote_life, &mut self.remote_edits) else {
            return Vec::new();
        };
        let asked = &mut edits.sync.asked;
        asked.retain(|id, left| {
            *left = left.saturating_sub(dt_ms);
            *left > 0 && life.drops.contains_key(id)
        });
        let mut out = Vec::new();
        for (id, (_, _, drop)) in &life.drops {
            let at = glam::Vec3::from_array(drop.pos);
            if at.distance(center) <= NEAR_M && !asked.contains_key(id) {
                asked.insert(*id, ASK_AGAIN_MS);
                out.push(RemoteCmd::Pickup { drop_id: *id });
            }
        }
        out
    }
}
