//! 读数与燃料：压缩进度看板、解析炉状态面板、样本档案终端、星核燃料合成器与燃料储仓。

use crate::resolver::{Batch, Blocked, Intake, Resolver, RETURN_FLUID_ML, WORKING_FLUID_ML};
use crate::star_core::{Core, DIVISOR};
use crate::Key;
use std::collections::BTreeMap;

/// 看板的吸收速率窗口：10 分钟。
pub const BOARD_WINDOW_MS: u64 = 600_000;
/// 合成一批星核燃料要的原料份数。
pub const SYNTH_RAW: u64 = 100;
/// 合成一批的星际微粒份数。
pub const SYNTH_PARTICLES: u64 = 1;
/// 一批合成得到的星核燃料份数（提议 C）。
pub const SYNTH_FUEL: u64 = 50;

/// 压缩进度看板：按材料记最近 10 分钟的吸收。
#[derive(Clone, Debug, Default)]
pub struct Board {
    events: Vec<(u64, usize, u64)>,
}

impl Board {
    /// 记录 `at_ms` 时刻材料 `m` 吸收了 `n` 份。
    pub fn record(&mut self, at_ms: u64, m: usize, n: u64) {
        self.events.push((at_ms, m, n));
    }

    /// 材料 `m` 在 `now_ms` 前 10 分钟内吸收的份数。
    pub fn absorbed_10min(&self, m: usize, now_ms: u64) -> u64 {
        let from = now_ms.saturating_sub(BOARD_WINDOW_MS);
        self.events
            .iter()
            .filter(|e| e.1 == m && e.0 > from && e.0 <= now_ms)
            .map(|e| e.2)
            .sum()
    }

    /// 预计达标还要多久（毫秒，向上取整）；窗口内没有吸收则无法预计。
    pub fn eta_ms(&self, m: usize, remaining: u64, now_ms: u64) -> Option<u64> {
        let rate = self.absorbed_10min(m, now_ms);
        (rate > 0).then(|| (remaining * BOARD_WINDOW_MS).div_ceil(rate))
    }
}

/// 进度条：千分之几，超过目标按满算。
pub fn progress_permille(progress: u64, target: u64) -> u32 {
    if target == 0 {
        return 1000;
    }
    (progress.min(target) * 1000 / target) as u32
}

/// 解析炉状态面板的读数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolverStatus {
    /// 在制批次进度，千分之几；没有在制批次为 `None`。
    pub progress_permille: Option<u32>,
    /// 各产物余量，千分之一份。
    pub remainders: Vec<u32>,
    /// 每批的工质损耗，毫升。
    pub loss_ml_per_batch: u64,
    /// 不能开工的原因（空闲且检查不通过时）。
    pub gap: Option<Blocked>,
}

/// 读取状态面板。
pub fn resolver_status(r: &Resolver, intake: &Intake) -> ResolverStatus {
    let saved = r.save();
    ResolverStatus {
        progress_permille: r
            .active()
            .map(|a| (a.progress_ms as u64 * 1000 / a.rings.batch_ms() as u64) as u32),
        remainders: saved.remainders,
        loss_ml_per_batch: WORKING_FLUID_ML - RETURN_FLUID_ML,
        gap: r.check(intake).err().filter(|b| *b != Blocked::Busy),
    }
}

/// 样本档案：按区域记样本等级与累计产出。
#[derive(Clone, Debug, Default)]
pub struct SampleArchive {
    regions: BTreeMap<Key, (u8, BTreeMap<Key, u64>)>,
}

impl SampleArchive {
    /// 记一批解析的产出：`region` 为取样区域，`level` 为样本等级。
    pub fn record(&mut self, region: Key, level: u8, batch: &Batch) {
        let e = self
            .regions
            .entry(region)
            .or_insert((level, BTreeMap::new()));
        for &(item, n) in &batch.products {
            *e.1.entry(item).or_default() += n as u64;
        }
    }

    /// 区域的样本等级，没取过样为 `None`。
    pub fn level(&self, region: Key) -> Option<u8> {
        self.regions.get(&region).map(|e| e.0)
    }

    /// 区域某产物的累计产出。
    pub fn total(&self, region: Key, item: Key) -> u64 {
        self.regions
            .get(&region)
            .and_then(|e| e.1.get(&item))
            .copied()
            .unwrap_or(0)
    }

    /// 订单需要的区域里没取过样的，订单预览据此指出缺哪种样本。
    pub fn missing(&self, needed: &[Key]) -> Vec<Key> {
        needed
            .iter()
            .copied()
            .filter(|r| !self.regions.contains_key(r))
            .collect()
    }
}

/// 合成星核燃料（提议 C）：每 100 份原料加 1 份微粒得 50 份燃料。
/// 返回（合成批数，得到燃料，剩余原料，剩余微粒）。
pub fn synthesize(raw: u64, particles: u64) -> (u64, u64, u64, u64) {
    let n = (raw / SYNTH_RAW).min(particles / SYNTH_PARTICLES);
    (
        n,
        n * SYNTH_FUEL,
        raw - n * SYNTH_RAW,
        particles - n * SYNTH_PARTICLES,
    )
}

/// 储仓里的燃料按当前燃烧档还能烧多久，毫秒（整份，向下取整）；档位无效返回 `None`。
pub fn depot_burn_ms(stock: u64, level: u8, saving_pct: u32) -> Option<u64> {
    let k = level as u64;
    let rate = 10 * k * k * (100 - saving_pct.min(100) as u64);
    (rate > 0).then(|| stock * DIVISOR / rate)
}

/// 断供预警：可烧时长不到 `lead_ms` 毫秒就报警。
pub fn depot_alarm(stock: u64, level: u8, saving_pct: u32, lead_ms: u64) -> bool {
    depot_burn_ms(stock, level, saving_pct).is_some_and(|t| t < lead_ms)
}

/// 储仓向燃料口供料：补到核心库存 `target` 份为止，返回供出的份数。
pub fn feed_core(depot: &mut u64, core: &mut Core, target: u64) -> u64 {
    let n = target.saturating_sub(core.stock()).min(*depot);
    *depot -= n;
    core.feed(n);
    n
}
