//! 野生/自然植物（仙人掌、藤蔓、芦苇）的确定性垂向生长规则与状态跟踪。

use mw_crops::plant::{
    jitter_percent, jittered_duration, pos_subject, roll_chance, CompostResult, PlantBlock,
    PURPOSE_COMPOST_BOOST, PURPOSE_WILD_HEIGHT, PURPOSE_WILD_PACING,
};
use mw_world::BlockPos;
use std::collections::BTreeMap;

/// 自然植物受阻后的重试间隔基准（毫秒）。
pub const WILD_RETRY_MS: u64 = 15_000;

/// 受跟踪的自然植物种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WildPlantKind {
    /// 仙人掌：向上生长 2~4 格，需沙基座与水平四邻空旷。
    Cactus,
    /// 藤蔓：向下垂长 3~6 格，悬于实心/树叶/藤蔓下。
    Vine,
    /// 芦苇：向上生长 2~4 格，需土/沙基座且基座水平邻水。
    Reed,
    /// 采过的野浆果丛：到时重新结果。
    Berry,
}

impl WildPlantKind {
    /// 存档编码（1 到 4）。
    pub const fn code(self) -> u8 {
        match self {
            Self::Cactus => 1,
            Self::Vine => 2,
            Self::Reed => 3,
            Self::Berry => 4,
        }
    }

    /// 从存档编码还原。
    pub const fn from_code(code: u8) -> Option<Self> {
        match code {
            1 => Some(Self::Cactus),
            2 => Some(Self::Vine),
            3 => Some(Self::Reed),
            4 => Some(Self::Berry),
            _ => None,
        }
    }

    /// 对应的方块名称。
    pub const fn block_name(self) -> &'static str {
        match self {
            Self::Cactus => "base:cactus",
            Self::Vine => "base:leaf_vine",
            Self::Reed => "base:reed",
            Self::Berry => super::data::BERRY_BUSH_PICKED,
        }
    }

    /// 对应的手持物品键名。
    pub const fn item_key(self) -> &'static str {
        match self {
            Self::Cactus => "cactus",
            Self::Vine => "leaf_vine",
            Self::Reed => "reed",
            Self::Berry => "wild_berry_bush",
        }
    }

    /// 从方块名解析种类。
    pub fn from_block(name: &str) -> Option<Self> {
        match name {
            "base:cactus" => Some(Self::Cactus),
            "base:leaf_vine" => Some(Self::Vine),
            "base:reed" => Some(Self::Reed),
            super::data::BERRY_BUSH_PICKED => Some(Self::Berry),
            _ => None,
        }
    }

    /// 从物品键名解析种类。
    pub fn from_item(key: &str) -> Option<Self> {
        match key {
            "cactus" => Some(Self::Cactus),
            "leaf_vine" => Some(Self::Vine),
            "reed" => Some(Self::Reed),
            _ => None,
        }
    }

    /// 单段生长基准耗时（毫秒）。
    pub const fn base_ms(self) -> u64 {
        match self {
            Self::Cactus => 60_000,
            Self::Vine => 75_000,
            Self::Reed => 45_000,
            Self::Berry => 600_000,
        }
    }

    /// 判断 `base` 方块是否符合该植物的附着/基座要求。
    pub fn is_base_ok(self, base: &str) -> bool {
        match self {
            Self::Berry => true,
            Self::Cactus => matches!(base, "base:sand" | "base:red_sand"),
            Self::Vine => {
                base != "base:air"
                    && super::data::crop_stage_of(base).is_none()
                    && !super::sapling::is_sapling_block(base)
            }
            Self::Reed => matches!(
                base,
                "base:dirt"
                    | "base:grass"
                    | "base:sand"
                    | "base:red_sand"
                    | "base:silt"
                    | "base:topsoil_loam"
            ),
        }
    }
}

/// 单株自然植物的持久化状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WildPlantState {
    /// 植物种类。
    pub kind: WildPlantKind,
    /// 种植或开始跟踪的游戏时间（毫秒）。
    pub planted_ms: u64,
    /// 该株确定的目标最大高度/长度。
    pub max_height: u8,
    /// 下一次生长尝试时刻（毫秒）。
    pub due_ms: u64,
    /// 当前受阻原因。
    pub blocked: Option<PlantBlock>,
}

fn roll_max_height(kind: WildPlantKind, seed: i64, pos: BlockPos, now: u64) -> u8 {
    let subject = pos_subject(pos.x, pos.y, pos.z);
    match kind {
        WildPlantKind::Cactus | WildPlantKind::Reed => {
            match jitter_percent(seed as u64, subject, now, PURPOSE_WILD_HEIGHT, 0, 3) {
                0 => 2,
                1 | 2 => 3,
                _ => 4,
            }
        }
        WildPlantKind::Berry => 1,
        WildPlantKind::Vine => {
            jitter_percent(seed as u64, subject, now, PURPOSE_WILD_HEIGHT, 3, 6) as u8
        }
    }
}

fn next_duration(kind: WildPlantKind, seed: i64, pos: BlockPos, now: u64) -> u64 {
    jittered_duration(
        kind.base_ms(),
        seed as u64,
        pos_subject(pos.x, pos.y, pos.z),
        now,
        PURPOSE_WILD_PACING,
        70,
        130,
    )
}

/// 受跟踪的自然植物集合：根部坐标到生长状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WildPlants(pub(super) BTreeMap<BlockPos, WildPlantState>);

impl WildPlants {
    /// 开始跟踪一株自然植物。
    pub fn register(&mut self, pos: BlockPos, kind: WildPlantKind, now: u64, seed: i64) {
        let max_height = roll_max_height(kind, seed, pos, now);
        let due_ms = now.saturating_add(next_duration(kind, seed, pos, now));
        self.0.insert(
            pos,
            WildPlantState {
                kind,
                planted_ms: now,
                max_height,
                due_ms,
                blocked: None,
            },
        );
    }

    /// 移除指定位置的自然植物跟踪。
    pub fn remove(&mut self, pos: BlockPos) -> bool {
        self.0.remove(&pos).is_some()
    }

    /// 查询指定位置的自然植物状态。
    pub fn view(&self, pos: BlockPos) -> Option<WildPlantState> {
        self.0.get(&pos).copied()
    }

    /// 列出已到期且所在区块已读入的根部位置，不移出集合。
    pub fn due_positions(&self, now: u64, loaded: impl Fn(BlockPos) -> bool) -> Vec<BlockPos> {
        self.0
            .iter()
            .filter(|(&pos, state)| state.due_ms <= now && loaded(pos))
            .map(|(&pos, _)| pos)
            .collect()
    }

    /// 取出并移出已到期且所在区块已读入的自然植物。
    pub fn take_due(
        &mut self,
        now: u64,
        loaded: impl Fn(BlockPos) -> bool,
    ) -> Vec<(BlockPos, WildPlantState)> {
        let keys = self.due_positions(now, loaded);
        keys.into_iter()
            .filter_map(|pos| self.0.remove(&pos).map(|state| (pos, state)))
            .collect()
    }

    /// 生长一节后重新安排下一节的到期时间。
    pub fn reschedule_after_growth(
        &mut self,
        pos: BlockPos,
        now: u64,
        seed: i64,
        mut state: WildPlantState,
    ) {
        state.blocked = None;
        state.due_ms = now.saturating_add(next_duration(state.kind, seed, pos, now));
        self.0.insert(pos, state);
    }

    /// 受阻时记录原因并按短间隔重试。
    pub fn mark_blocked(
        &mut self,
        pos: BlockPos,
        now: u64,
        seed: i64,
        mut state: WildPlantState,
        reason: PlantBlock,
    ) {
        let retry = jittered_duration(
            WILD_RETRY_MS,
            seed as u64,
            pos_subject(pos.x, pos.y, pos.z),
            now,
            PURPOSE_WILD_PACING,
            80,
            120,
        );
        state.blocked = Some(reason);
        state.due_ms = now.saturating_add(retry);
        self.0.insert(pos, state);
    }

    /// 对自然植物施用堆肥催熟：60% 立刻到期，40% 剩余时间减半。
    pub fn compost(&mut self, pos: BlockPos, now: u64, seed: i64) -> CompostResult {
        let Some(state) = self.0.get_mut(&pos) else {
            return CompostResult::NotApplicable;
        };
        let advance = roll_chance(
            seed as u64,
            pos_subject(pos.x, pos.y, pos.z),
            now,
            PURPOSE_COMPOST_BOOST,
            600,
        );
        if advance {
            state.blocked = None;
            state.due_ms = now;
            CompostResult::AdvancedStage
        } else {
            let rem = state.due_ms.saturating_sub(now);
            if rem == 0 {
                return CompostResult::NotApplicable;
            }
            let cut = rem.div_ceil(2);
            state.due_ms = state.due_ms.saturating_sub(cut).max(now);
            CompostResult::Shortened(cut)
        }
    }
}
