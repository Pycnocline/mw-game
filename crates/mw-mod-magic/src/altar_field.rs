//! 祭台周围的世界：扫描植物给储量评分、认地上摆出来的法阵，生长仪式把法阵里的作物催长一阶。
//!
//! 站点不碰世界，经请求箱读格子、带 `expect` 写格子（见 `mw_runtime::sites::world_link`）。
//! 评分见 `ritual-circles.md`：同一种植物最多算 6 格，乘权重后求和。数值暂定，待平衡。
//! 扫描范围先取半径 4、上下共四层；设计里的半径 8 要读的格数太多。

use mw_rites::magic_ritual_circles_1::CIRCLES;
use mw_rites::magic_ritual_circles_2::CIRCLE_MARK;
use mw_rites::Plant;
use mw_runtime::sites::world_link::Outbox;
use std::collections::BTreeMap;

/// 重新扫描植物与法阵的间隔（游戏毫秒）。摆完法阵最多等这么久就认出来。
pub(crate) const SCAN_MS: u64 = 3_000;
/// 宿主对读不到的格子给的名字。
const UNREAD: &str = "?";
/// 本轮扫描有格子读不到；要能进存档，所以写成合法标识。
const BLIND: &str = "base:unread";
/// 生长仪式耗的储量。
pub(crate) const GROWTH_COST: u32 = 1_500;
/// 生长仪式要的供奉物（不带 `base:`）与件数。
pub(crate) const GROWTH_OFFERING: (&str, u32) = ("herb_bundle", 1);

/// 作物阶段方块：前三阶可以催长一阶。与农耕玩法包的阶段方块同名（模组之间不依赖，只认名字）。
const CROP: [&str; 4] = [
    "base:crop_wheat_s1",
    "base:crop_wheat_s2",
    "base:crop_wheat_s3",
    "base:crop_wheat_s4",
];

/// 计入评分的植物与权重；不是植物为 0。
fn weight(block: &str) -> u32 {
    let name = block.strip_prefix("base:").unwrap_or(block);
    let has = |part: &str| name.contains(part);
    if has("flower")
        || has("fern")
        || has("mushroom")
        || has("cactus")
        || has("reed")
        || has("vine")
    {
        3
    } else if name.starts_with("leaves") || name.starts_with("sapling_") || has("crop_") {
        2
    } else if name == "grass_tuft" || name == "dry_bush" || has("_moss") {
        1
    } else {
        0
    }
}

/// 半径 `radius` 的法阵要摆满的格子：到祭台的距离四舍五入后等于半径的一圈，与祭台同层。
fn ring(radius: i32) -> Vec<[i32; 3]> {
    let (low, high) = ((2 * radius - 1).pow(2), (2 * radius + 1).pow(2));
    let mut out = layer(radius, 0..=0);
    out.retain(|[x, _, z]| (low..high).contains(&(4 * (x * x + z * z))));
    out
}

fn layer(radius: i32, ys: std::ops::RangeInclusive<i32>) -> Vec<[i32; 3]> {
    let mut out = Vec::new();
    for y in ys {
        for z in -radius..=radius {
            out.extend((-radius..=radius).map(|x| [x, y, z]));
        }
    }
    out
}

/// 祭台挂着的世界事务。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Field {
    pub out: Outbox,
    /// 距下次扫描还有多久。
    pub wait_ms: u64,
    /// 本轮扫描还没答复的读请求编号。
    pub scan: Vec<u32>,
    /// 本轮扫描到的各种植物格数。
    pub tally: BTreeMap<String, u32>,
    /// 还没答复的法阵读请求：编号与它是 [`CIRCLES`] 的第几圈。
    pub rings: Vec<(u32, u8)>,
    /// 摆满了的法阵圈，第几位对应 [`CIRCLES`] 的第几圈。
    pub complete: u8,
    /// 生长仪式还没答复的读请求编号。
    pub grow: Vec<u32>,
    /// 等请求箱有空位再写的作物：偏移与现在的阶段（1 起）。
    pub queue: Vec<([i32; 3], u8)>,
}

impl Field {
    /// 时间到且没有别的事务时发起一轮扫描。
    pub fn tick(&mut self, dt_ms: u64) -> bool {
        self.wait_ms = self.wait_ms.saturating_sub(dt_ms);
        if self.wait_ms > 0 || !self.out.pending().is_empty() || !self.queue.is_empty() {
            return false;
        }
        self.wait_ms = SCAN_MS;
        self.tally.clear();
        for cells in layer(4, -1..=2).chunks(64) {
            // 请求箱空着，六批放得下。
            if let Ok(id) = self.out.read(cells.to_vec()) {
                self.scan.push(id);
            }
        }
        for (i, (_, radius, _)) in CIRCLES.iter().enumerate() {
            if let Ok(id) = self.out.read(ring(*radius as i32)) {
                self.rings.push((id, i as u8));
            }
        }
        true
    }

    /// 摆满了的法阵里最大的半径；一圈都没摆满是 0。
    pub fn circle(&self) -> u32 {
        let done = |i: &usize| self.complete & (1 << i) != 0;
        (0..CIRCLES.len())
            .rev()
            .find(done)
            .map_or(0, |i| CIRCLES[i].1)
    }

    /// 发起生长仪式要读的格子（半径 `radius` 的圆内）；请求箱没空位时报错，什么都不动。
    pub fn start_growth(&mut self, radius: i32) -> Result<(), String> {
        if !self.grow.is_empty() || !self.queue.is_empty() {
            return Err("上一次仪式还没做完".into());
        }
        let mut cells = layer(radius, 0..=0);
        cells.retain(|[x, _, z]| x * x + z * z <= radius * radius);
        let mut out = self.out.clone();
        let mut ids = Vec::new();
        for chunk in cells.chunks(64) {
            ids.push(out.read(chunk.to_vec())?);
        }
        (self.out, self.grow) = (out, ids);
        Ok(())
    }

    /// 处理读答复；扫描全部回来时返回新的植物评分。
    pub fn on_read(&mut self, args: &[&str]) -> Result<Option<Vec<Plant>>, String> {
        let id: u32 = args.first().and_then(|a| a.parse().ok()).ok_or("缺编号")?;
        let (offsets, names) = self.out.take_read(args)?;
        if let Some(at) = self.rings.iter().position(|r| r.0 == id) {
            let bit = 1 << self.rings.remove(at).1;
            if names.iter().all(|n| n == CIRCLE_MARK) {
                self.complete |= bit;
            } else if names.iter().all(|n| n != UNREAD) {
                self.complete &= !bit;
            }
            self.write_queued();
            return Ok(None);
        }
        if let Some(at) = self.grow.iter().position(|&g| g == id) {
            self.grow.remove(at);
            for (offset, name) in offsets.iter().zip(&names) {
                if let Some(i) = CROP[..3].iter().position(|c| c == name) {
                    self.queue.push((*offset, i as u8 + 1));
                }
            }
            self.write_queued();
            return Ok(None);
        }
        let at = self
            .scan
            .iter()
            .position(|&s| s == id)
            .ok_or("多余的答复")?;
        self.scan.remove(at);
        for name in names.iter().filter(|n| weight(n) > 0) {
            *self.tally.entry(name.clone()).or_default() += 1;
        }
        // 有读不到的格子（区块没载入）时记个标记，这一轮作废：看不见不等于没有植物。
        if names.iter().any(|n| n == UNREAD) {
            self.tally.insert(BLIND.to_owned(), 1);
        }
        self.write_queued();
        let done = self.scan.is_empty() && !self.tally.contains_key(BLIND);
        Ok(done.then(|| {
            self.tally
                .iter()
                .map(|(name, &count)| Plant {
                    count,
                    weight: weight(name),
                })
                .collect()
        }))
    }

    /// 处理写答复，接着写排队的作物。
    pub fn on_done(&mut self, args: &[&str]) -> Result<(), String> {
        self.out.take_write(args)?;
        self.write_queued();
        Ok(())
    }

    fn write_queued(&mut self) {
        while let Some(&(offset, stage)) = self.queue.first() {
            let (now, next) = (CROP[usize::from(stage) - 1], CROP[usize::from(stage)]);
            if self.out.write(offset, next, Some(now)).is_err() {
                break;
            }
            self.queue.remove(0);
        }
    }
}
