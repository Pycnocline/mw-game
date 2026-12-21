//! 共用的吸物箱调度。只保存名单、位置与拍期，掉落和物品始终由动作两端的域持有。

mod codec;
mod events;
mod search;

use mw_logistics::logistics_misc_later::{VACUUM_INTERVAL_MS as PERIOD, WIDE_CARD_MAX};
use mw_world::{BlockId, BlockPos, BlockRegistry, ChunkPos};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

pub use search::VacuumCandidate;

/// 独立存档域。旧存档靠首次加载区块发现箱子。
pub const VACUUM: &str = "workshop_vacuum";
/// 吸物箱方块键。
pub const VACUUM_BLOCK: &str = "base:chest_vacuum";
/// 从当前容器采集物品种类的名单卡，物品键沿用物品表裸名。
pub const SNAPSHOT_CARD: &str = "filter_card_snapshot";

/// 宿主可使用标准、取样或扩容名单卡对吸物箱取样。物品表使用裸名。
pub fn is_vacuum_card(key: &str) -> bool {
    matches!(
        key.strip_prefix("base:").unwrap_or(key),
        "filter_card" | SNAPSHOT_CARD | "filter_card_wide"
    )
}

/// 取箱内槽位顺序的前若干种物品。先按卡容量截断，再规范化，日志与存档使用同一顺序。
pub fn vacuum_samples(card: &str, names: impl IntoIterator<Item = String>) -> Vec<String> {
    let limit = match card.strip_prefix("base:").unwrap_or(card) {
        "filter_card" => mw_logistics::logistics_misc_1::CARD_MAX,
        SNAPSHOT_CARD => mw_logistics::logistics_misc_later::VACUUM_SLOTS,
        "filter_card_wide" => WIDE_CARD_MAX,
        _ => return Vec::new(),
    };
    let mut samples = Vec::new();
    for item in names {
        if let Err(index) = samples.binary_search(&item) {
            samples.insert(index, item);
            if samples.len() == limit {
                break;
            }
        }
    }
    samples
}

type Cell = [i32; 3];

fn block([x, y, z]: Cell) -> BlockPos {
    BlockPos::new(x, y, z)
}

struct Chest {
    pos: Cell,
    first: Option<u64>,
    allow: Option<Arc<[String]>>,
}

// 只要有初始相位和已处理到的时间，就能在常数时间求出下一拍。
// 时钟末尾不足一拍时返回 None，不能在最大时间上重复触发。
fn next(first: Option<u64>, through: u64) -> Option<u64> {
    let first = first?;
    if first > through {
        Some(first)
    } else {
        through.checked_add(PERIOD - (through - first) % PERIOD)
    }
}

/// 一份维度内的吸取计划。按区块维护静止的箱子，同一拍期只挂一个计数。
#[derive(Default)]
pub struct VacuumSite {
    kind: Option<BlockId>,
    chunks: HashMap<ChunkPos, Vec<Chest>>,
    due: BTreeMap<u64, usize>,
    through: u64,
}

impl VacuumSite {
    /// 从当前方块表识别吸物箱。未安装对应玩法包时忽略世界事件。
    pub fn new(registry: &dyn BlockRegistry) -> Self {
        Self {
            kind: registry.lookup(VACUUM_BLOCK),
            ..Self::default()
        }
    }

    fn register(&mut self, chest: Chest) -> bool {
        let group = self.chunks.entry(block(chest.pos).chunk()).or_default();
        let Err(i) = group.binary_search_by_key(&chest.pos, |c| c.pos) else {
            return false;
        };
        if let Some(ms) = next(chest.first, self.through) {
            *self.due.entry(ms).or_default() += 1;
        }
        group.insert(i, chest);
        true
    }

    /// 放下后满一个周期才工作。重复登记不会重置卡片或拍期。
    pub fn place(&mut self, pos: Cell, now_ms: u64) -> bool {
        self.register(Chest {
            pos,
            first: now_ms.max(self.through).checked_add(PERIOD),
            allow: None,
        })
    }

    /// 拆除时撤销后续吸取。原有内容物由宿主按普通箱子的破坏规则结算。
    pub fn remove(&mut self, pos: Cell) -> bool {
        let chunk = block(pos).chunk();
        let Some(group) = self.chunks.get_mut(&chunk) else {
            return false;
        };
        let Ok(i) = group.binary_search_by_key(&pos, |c| c.pos) else {
            return false;
        };
        let chest = group.remove(i);
        if group.is_empty() {
            self.chunks.remove(&chunk);
        }
        if let Some(ms) = next(chest.first, self.through) {
            if let Some(n) = self.due.get_mut(&ms) {
                *n -= 1;
                if *n == 0 {
                    self.due.remove(&ms);
                }
            }
        }
        true
    }

    fn get(&self, pos: Cell) -> Option<&Chest> {
        let group = self.chunks.get(&block(pos).chunk())?;
        let i = group.binary_search_by_key(&pos, |c| c.pos).ok()?;
        Some(&group[i])
    }

    /// 是否仍有吸物箱。
    pub fn contains(&self, pos: Cell) -> bool {
        self.get(pos).is_some()
    }

    /// 全部箱子位置，按坐标排序，供存档与诊断使用。
    pub fn positions(&self) -> impl Iterator<Item = Cell> {
        let mut cells: Vec<_> = self.chunks.values().flatten().map(|c| c.pos).collect();
        cells.sort_unstable();
        cells.into_iter()
    }

    /// 未插卡为 None。空卡只拒收，不能当成不设限。
    pub fn allow(&self, pos: Cell) -> Option<&[String]> {
        self.get(pos)?.allow.as_deref()
    }

    /// 更新已有吸物箱的物品键名单。键不含堆叠附加数据。
    pub fn set_allow(&mut self, pos: Cell, mut names: Option<Vec<String>>) -> bool {
        let Some(group) = self.chunks.get_mut(&block(pos).chunk()) else {
            return false;
        };
        let Ok(i) = group.binary_search_by_key(&pos, |c| c.pos) else {
            return false;
        };
        if let Some(items) = &mut names {
            items.sort_unstable();
            items.dedup();
            if items.len() > WIDE_CARD_MAX || items.iter().any(String::is_empty) {
                return false;
            }
        }
        group[i].allow = names.map(Arc::from);
        true
    }

    /// 首次用卡记录箱内样品，再次使用清除过滤。返回是否成功应用。
    pub fn toggle_card(&mut self, pos: Cell, names: impl IntoIterator<Item = String>) -> bool {
        let filter = self
            .allow(pos)
            .is_none()
            .then(|| names.into_iter().collect());
        self.set_allow(pos, filter)
    }

    /// 下一次需要取掉落位置快照的绝对游戏时间。
    pub fn next_due_ms(&self) -> Option<u64> {
        self.due.first_key_value().map(|(&ms, _)| ms)
    }

    /// 空地面或重放已结算的时段。只处理到期的相位，不逐箱或逐拍遍历。
    pub fn skip_to(&mut self, until_ms: u64) {
        while self.next_due_ms().is_some_and(|t| t <= until_ms) {
            let (t, n) = self.due.pop_first().unwrap();
            if let Some(at) = next(Some(t), until_ms) {
                *self.due.entry(at).or_default() += n;
            }
        }
        self.through = self.through.max(until_ms);
    }
}
