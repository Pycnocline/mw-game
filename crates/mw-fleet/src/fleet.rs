//! 车队本体：每辆载具的空间编号、朝向和姿态。
use crate::heading::Heading;
use crate::helm::Helm;
use crate::mirror::Spin;
use mw_motion::{Pose, Quat};
use mw_physics::{
    frame_sample_from_pose, FrameSample, GravitySample, PhysicsError, UniformGravity,
};
use mw_space_store::SpaceKey;
use mw_vehicle::{
    Cell3, Controls, CraftId, DeckContactReport, Memory, OriginAndCenter, RingDeck, Status, Tune,
    World as Physics,
};
use mw_world::{BlockId, BlockPos};
use std::collections::BTreeMap;

/// 每秒多少步。
pub(crate) const RATE: u64 = 60;

/// 掉下来的一格，宿主按方块决定掉什么。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lost {
    /// 是什么方块。
    pub block: BlockId,
    /// 掉在世界哪里。
    pub at: [f32; 3],
    /// 原来在哪个空间的哪一格。里面装着东西时，宿主照此找到内容。
    pub from: (SpaceKey, BlockPos),
}

/// 载具此刻归谁管。
pub(crate) enum State {
    /// 在物理世界里。
    Live(CraftId),
    /// 周围没加载，原地冻结。姿态是空间的。
    Frozen(Pose, Memory),
    /// 联机时照服务端给的姿态摆放。
    Mirrored(Pose, Spin),
}

pub(crate) struct Berth {
    pub state: State,
    pub heading: Heading,
    /// 核心在空间哪一格。断下来的部分没有核心，也没法开。
    pub core: Option<BlockPos>,
    /// 是否由 [`Fleet::loose`] 创建：锁转动、不自碎、不撞碎地形。
    pub loose: bool,
    /// 空间坐标的包围盒，两头都包含。
    pub bounds: (Cell3, Cell3),
    /// 上一步的姿态，画面在两步之间补。
    pub before: Pose,
}

/// 一个维度里的全部载具。
pub struct Fleet {
    pub(crate) physics: Physics,
    pub(crate) berths: BTreeMap<SpaceKey, Berth>,
    /// 排好了、还没轮到的操作。
    pub(crate) helms: BTreeMap<SpaceKey, Helm>,
    /// 走到第几步。第一次推进时才知道。
    pub(crate) done: Option<u64>,
    /// 画面在上一步和这一步之间的什么位置，0 到 1。
    pub(crate) blend: f64,
}

impl Fleet {
    /// 空车队。
    #[must_use]
    pub fn new(tune: Tune) -> Self {
        Self {
            physics: Physics::new(1.0 / RATE as f32, tune),
            berths: BTreeMap::new(),
            helms: BTreeMap::new(),
            done: None,
            blend: 1.0,
        }
    }

    /// 一辆也没有。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.berths.is_empty()
    }

    /// 物理参数，例如能不能撞坏地形。
    pub fn tune_mut(&mut self) -> &mut Tune {
        &mut self.physics.tune
    }

    /// 注入统一重力场（来自 `mw-physics`），车队与载具共享同一外场。
    pub fn set_gravity_field(&mut self, field: UniformGravity) {
        self.physics.set_gravity_field(field);
    }

    /// 注入统一重力样本（供出生地、跑道与机舱共享同一来源）。
    ///
    /// # Errors
    ///
    /// 重力加速度含非有限值时返回 [`PhysicsError::InvalidValue`]。
    pub fn set_gravity_sample(&mut self, sample: GravitySample) -> Result<(), PhysicsError> {
        self.physics.set_gravity_sample(sample)
    }

    /// 查询指定世界位置与时刻的统一重力样本。
    #[must_use]
    pub fn gravity_sample(&self, at: [f64; 3], time_ms: u64) -> GravitySample {
        self.physics.gravity_sample(at, time_ms)
    }

    /// 读取由实际物理步生成的载具空间参考系样本；冻结、镜像或重置时加速度为零。
    ///
    /// 严禁使用 [`Self::shown`] 或插值混合量估算加速度。
    #[must_use]
    pub fn frame_sample(&self, key: SpaceKey) -> Option<FrameSample> {
        let b = self.berths.get(&key)?;
        match &b.state {
            State::Live(id) => {
                let s = self.physics.frame_sample(*id)?;
                Some(FrameSample {
                    time_ms: s.time_ms,
                    origin: s.origin,
                    gravity_local: b.heading.back_way(s.gravity_local),
                    origin_accel_local: b.heading.back_way(s.origin_accel_local),
                    spin_local: b.heading.back_way(s.spin_local),
                    spin_accel_local: b.heading.back_way(s.spin_accel_local),
                })
            }
            State::Frozen(pose, _) | State::Mirrored(pose, _) => {
                let time_ms = self.done.unwrap_or(0) * 1000 / RATE;
                let g = self.physics.gravity_sample(pose.at, time_ms).accel;
                Some(frame_sample_from_pose(time_ms, pose, g, [0.0; 3], [0.0; 3]))
            }
        }
    }

    /// 读取物理格子原点与质心的运动状态（冻结或镜像时返回 `None`）。
    #[must_use]
    pub fn origin_and_center(&self, key: SpaceKey) -> Option<OriginAndCenter> {
        let State::Live(id) = self.berths.get(&key)?.state else {
            return None;
        };
        self.physics.origin_and_center(id)
    }

    /// 重置载具的物理步采样锚点（传送、断开或重载后调用）。
    pub fn reset_motion_anchor(&mut self, key: SpaceKey) {
        if let Some(Berth {
            state: State::Live(id),
            ..
        }) = self.berths.get(&key)
        {
            self.physics.reset_motion_anchor(*id);
        }
    }

    /// 全部载具，按编号。
    pub fn keys(&self) -> impl Iterator<Item = SpaceKey> + '_ {
        self.berths.keys().copied()
    }

    /// 空间的姿态：空间里的点怎么换到世界。
    #[must_use]
    pub fn pose(&self, key: SpaceKey) -> Option<Pose> {
        self.berths.get(&key).map(|b| self.pose_of(b))
    }

    pub(crate) fn pose_of(&self, b: &Berth) -> Pose {
        match &b.state {
            State::Live(id) => self
                .physics
                .pose(*id)
                .map_or(b.before, |p| b.heading.to_space(&p)),
            State::Frozen(pose, _) | State::Mirrored(pose, _) => *pose,
        }
    }

    /// 画面用的姿态，在最近两步之间平滑过渡。镜头和座位也用它，才不会抖。
    #[must_use]
    pub fn shown(&self, key: SpaceKey) -> Option<Pose> {
        let b = self.berths.get(&key)?;
        Some(between(&b.before, &self.pose_of(b), self.blend))
    }

    /// 核心在空间哪一格；断下来的部分没有。
    #[must_use]
    pub fn core(&self, key: SpaceKey) -> Option<BlockPos> {
        self.berths.get(&key)?.core
    }

    /// 出发时定下的车头朝向，空间坐标。
    #[must_use]
    pub fn heading(&self, key: SpaceKey) -> Option<Heading> {
        self.berths.get(&key).map(|b| b.heading)
    }

    /// 占着空间里的哪个范围，两头都包含。
    #[must_use]
    pub fn bounds(&self, key: SpaceKey) -> Option<([i32; 3], [i32; 3])> {
        self.berths.get(&key).map(|b| b.bounds)
    }

    /// 仪表盘。冻结时没有。
    #[must_use]
    pub fn status(&self, key: SpaceKey) -> Option<Status> {
        match self.berths.get(&key)?.state {
            State::Live(id) => self.physics.status(id),
            State::Frozen(..) | State::Mirrored(..) => None,
        }
    }

    /// 驾驶。没人开时交一份默认的，等于拉手刹。
    ///
    /// 马上生效，之前用 [`Fleet::plan`] 排好的作废。
    pub fn control(&mut self, key: SpaceKey, controls: Controls) {
        self.helms.remove(&key);
        self.set_levers(key, controls);
    }

    pub(crate) fn set_levers(&mut self, key: SpaceKey, controls: Controls) {
        if let Some(id) = self.live(key) {
            self.physics.control(id, controls);
        }
    }

    /// 在物理世界里的编号；冻结和镜像的没有。
    pub(crate) fn live(&self, key: SpaceKey) -> Option<CraftId> {
        match self.berths.get(&key)?.state {
            State::Live(id) => Some(id),
            State::Frozen(..) | State::Mirrored(..) => None,
        }
    }

    /// 驾驶员此刻的操作，没人开时是默认的。
    #[must_use]
    pub fn controls(&self, key: SpaceKey) -> Option<Controls> {
        match &self.berths.get(&key)?.state {
            State::Live(id) => Some(self.physics.memory(*id)?.controls),
            State::Frozen(_, memory) => Some(memory.controls),
            State::Mirrored(_, spin) => Some(spin.controls),
        }
    }

    /// 设置本物理步参与内甲板接触与摩擦求解的旋转大环列表。
    pub fn set_ring_decks(&mut self, decks: Vec<RingDeck>) {
        self.physics.set_ring_decks(decks);
    }

    /// 清空当前注册的旋转大环列表。
    pub fn clear_ring_decks(&mut self) {
        self.physics.clear_ring_decks();
    }

    /// 最近一次物理步产生的全部内甲板接触求解快照。
    #[must_use]
    pub fn last_deck_contacts(&self) -> &[DeckContactReport] {
        self.physics.last_deck_contacts()
    }

    /// 世界的一格变了。
    pub fn ground_changed(&mut self, at: BlockPos) {
        if !self.berths.is_empty() {
            self.physics.ground_changed([at.x, at.y, at.z]);
        }
    }
}

/// 在两个姿态之间取一个，`k` 从 0 到 1。
pub(crate) fn between(a: &Pose, b: &Pose, k: f64) -> Pose {
    let dot: f64 = (0..4).map(|i| a.turn.0[i] * b.turn.0[i]).sum();
    // 同一个朝向有正负两种写法，取近的那种。
    let sign = if dot < 0.0 { -1.0 } else { 1.0 };
    let mix = |a: f64, b: f64| a + (b - a) * k;
    let turn: [f64; 4] = std::array::from_fn(|i| mix(a.turn.0[i] * sign, b.turn.0[i]));
    let size = turn.iter().map(|v| v * v).sum::<f64>().sqrt();
    Pose {
        at: std::array::from_fn(|i| mix(a.at[i], b.at[i])),
        turn: if size > 1e-9 {
            Quat(turn.map(|v| v / size))
        } else {
            b.turn
        },
        ..*b
    }
}
