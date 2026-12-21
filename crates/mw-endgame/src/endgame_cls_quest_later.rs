//! 终局任务章：12 项任务的判定与进度（#637，首版之后）。
//!
//! 任务只用观察、制作、放置、抵达、交付五种目标，由游戏事件判定，不收缴物品，
//! 不强制顺序。一次性事件走 [`Book::on_event`]，需要读状态的两项（核心保持点着、塔内四层）
//! 走 [`Book::observe_core`] 与 [`Book::observe_tower`]。每项任务只完成一次。
//! 任务条目的 id 与目标说明在分片 `endgame-cls-quest-later`。

use crate::star_core::Core;
use crate::vault_tower::Tower;

/// “点燃恒星核心”要求核心持续点着的毫秒数：10 分钟。
pub const IGNITE_HOLD_MS: u64 = 600_000;
/// “储能塔扩到四层”要求塔内同时装有的层数。
pub const VAULT_LAYERS: u8 = 4;

/// 任务目标的五种类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 观察：看到某个现象。
    Observe,
    /// 制作：某物品或流体首次产出。
    Craft,
    /// 放置：某状态成立。
    Place,
    /// 抵达：到访某地。
    Arrive,
    /// 交付：设备完成一批或订单。
    Deliver,
}

/// 终局章的 12 项任务。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quest {
    /// 取得首份区域样本。
    FirstSample,
    /// 完成首批解析。
    FirstResolve,
    /// 点燃恒星核心并保持 10 分钟。
    Ignite,
    /// 产出首块热锭。
    FirstHotIngot,
    /// 产出首份等离子流。
    FirstPlasma,
    /// 完成首批催化。
    FirstCatalyst,
    /// 再生首批残液。
    FirstRegen,
    /// 储能塔扩到四层。
    VaultLayers,
    /// 收集首份星际微粒。
    FirstParticle,
    /// 压成首颗致密核。
    FirstDenseCore,
    /// 点亮一个整族。
    FamilySet,
    /// 完成原初合金订单。
    PrimalOrder,
}

impl Quest {
    /// 建议顺序，也是任务书里的排列顺序。
    pub const ORDER: [Quest; 12] = [
        Quest::FirstSample,
        Quest::FirstResolve,
        Quest::Ignite,
        Quest::FirstHotIngot,
        Quest::FirstPlasma,
        Quest::FirstCatalyst,
        Quest::FirstRegen,
        Quest::VaultLayers,
        Quest::FirstParticle,
        Quest::FirstDenseCore,
        Quest::FamilySet,
        Quest::PrimalOrder,
    ];

    /// 登记 id。
    pub fn item_id(self) -> &'static str {
        match self {
            Quest::FirstSample => "base:endgame_quest_first_sample",
            Quest::FirstResolve => "base:endgame_quest_first_resolve",
            Quest::Ignite => "base:endgame_quest_ignite",
            Quest::FirstHotIngot => "base:endgame_quest_first_hot_ingot",
            Quest::FirstPlasma => "base:endgame_quest_first_plasma",
            Quest::FirstCatalyst => "base:endgame_quest_first_catalyst",
            Quest::FirstRegen => "base:endgame_quest_first_regen",
            Quest::VaultLayers => "base:endgame_quest_vault_layers",
            Quest::FirstParticle => "base:endgame_quest_first_particle",
            Quest::FirstDenseCore => "base:endgame_quest_first_dense_core",
            Quest::FamilySet => "base:endgame_quest_family_set",
            Quest::PrimalOrder => "base:endgame_quest_primal_order",
        }
    }

    /// 目标类型。
    pub fn kind(self) -> Kind {
        match self {
            Quest::FirstSample => Kind::Arrive,
            Quest::FirstResolve | Quest::FirstCatalyst | Quest::PrimalOrder => Kind::Deliver,
            Quest::Ignite | Quest::VaultLayers => Kind::Place,
            Quest::FirstHotIngot
            | Quest::FirstPlasma
            | Quest::FirstParticle
            | Quest::FirstDenseCore => Kind::Craft,
            Quest::FirstRegen | Quest::FamilySet => Kind::Observe,
        }
    }

    fn bit(self) -> u16 {
        1 << Quest::ORDER.iter().position(|&q| q == self).unwrap()
    }
}

/// 游戏事件，由各设备在发生时报告。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// 玩家到访区域并取得样本。
    SampleCored,
    /// 解析炉完成一批，产物已被取走。
    ResolveTaken,
    /// 熔炼舱产出星熔合金锭。
    HotIngotMade,
    /// 等离子舱出流。
    PlasmaMade,
    /// 催化熔炉完成一批。
    CatalystBatchDone,
    /// 残液被还原为催化液。
    ResidueRegenerated,
    /// 收集器或阵列产出星际微粒。
    ParticleMade,
    /// 压成一颗致密核。
    DenseCoreMade,
    /// 图鉴里某一族全部点亮。
    FamilyLit,
    /// 原初合金订单交付。
    PrimalOrderDelivered,
}

impl Event {
    fn quest(self) -> Quest {
        match self {
            Event::SampleCored => Quest::FirstSample,
            Event::ResolveTaken => Quest::FirstResolve,
            Event::HotIngotMade => Quest::FirstHotIngot,
            Event::PlasmaMade => Quest::FirstPlasma,
            Event::CatalystBatchDone => Quest::FirstCatalyst,
            Event::ResidueRegenerated => Quest::FirstRegen,
            Event::ParticleMade => Quest::FirstParticle,
            Event::DenseCoreMade => Quest::FirstDenseCore,
            Event::FamilyLit => Quest::FamilySet,
            Event::PrimalOrderDelivered => Quest::PrimalOrder,
        }
    }
}

/// 可存档的进度。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Saved {
    /// 已完成任务的位集，位序即 [`Quest::ORDER`]。
    pub done: u16,
    /// 核心已连续点着的毫秒数。
    pub lit_ms: u64,
}

/// 任务书里的终局章。
#[derive(Clone, Debug, Default)]
pub struct Book {
    s: Saved,
}

impl Book {
    fn finish(&mut self, q: Quest) -> Option<Quest> {
        let fresh = self.s.done & q.bit() == 0;
        self.s.done |= q.bit();
        fresh.then_some(q)
    }

    /// 报告一次性事件，返回本次新完成的任务（已完成过则为 `None`）。
    pub fn on_event(&mut self, ev: Event) -> Option<Quest> {
        self.finish(ev.quest())
    }

    /// 核心推进 `dt_ms` 毫秒后调用：点着则累计，熄着则清零；累计满 10 分钟完成“点燃”。
    pub fn observe_core(&mut self, core: &Core, dt_ms: u64) -> Option<Quest> {
        if !core.lit() {
            self.s.lit_ms = 0;
            return None;
        }
        self.s.lit_ms += dt_ms;
        (self.s.lit_ms >= IGNITE_HOLD_MS)
            .then(|| self.finish(Quest::Ignite))
            .flatten()
    }

    /// 观察储能塔：塔内同时有四层时完成“扩到四层”，完成后加减层不影响。
    pub fn observe_tower(&mut self, tower: &Tower) -> Option<Quest> {
        (tower.layers() >= VAULT_LAYERS)
            .then(|| self.finish(Quest::VaultLayers))
            .flatten()
    }

    /// 任务是否已完成。
    pub fn done(&self, q: Quest) -> bool {
        self.s.done & q.bit() != 0
    }

    /// 已完成的任务，按建议顺序。
    pub fn completed(&self) -> Vec<Quest> {
        Quest::ORDER.into_iter().filter(|&q| self.done(q)).collect()
    }

    /// 建议顺序里第一个未完成的任务；不强制顺序，只作任务书的提示。
    pub fn next_suggested(&self) -> Option<Quest> {
        Quest::ORDER.into_iter().find(|&q| !self.done(q))
    }

    /// 12 项是否全部完成。
    pub fn chapter_complete(&self) -> bool {
        self.completed().len() == Quest::ORDER.len()
    }

    /// 存档。
    pub fn save(&self) -> Saved {
        self.s
    }

    /// 读档。
    pub fn load(&mut self, s: Saved) {
        self.s = s;
    }
}
