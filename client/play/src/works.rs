//! 一个维度里没做完的工程：飞行机任务和一键搭建，随维度存档。
//!
//! 另存“走开后继续施工”的开关。
//! 存的是还没做的格子和填方材料的方块名；飞行机位置不存，读档后从工程仓重新出发。
//! 正在施工的格子排回队首。一键搭建的队列沿用 `mw-construct` 的存档格式。

use crate::saving::Saving;
use mw_crew::{Crew, Task};
use mw_save::StateStore;
use mw_world::{BlockId, BlockRegistry, Registry};
use std::collections::HashSet;
use std::sync::Arc;

/// 状态域名。
const DOMAIN: &str = "works";
const VERSION: u8 = 3;

/// 一个维度的工程。
pub(crate) struct Works {
    /// 存档时按名字写方块用；远程局为空，不存。
    registry: Option<Arc<Registry>>,
    /// 指挥台的工程单位。
    pub(crate) crew: Crew,
    /// 它们放置时用的方块。
    pub(crate) material: Option<BlockId>,
    /// 进行中的多方块一键搭建。
    #[cfg(feature = "factory")]
    pub(crate) mega: Option<crate::megabuild::Mega>,
    /// 走开后是否继续施工。
    pub(crate) keep: bool,
    /// 现在为工地留住的区块，和离下次重挑还有多久；不存盘。
    pub(crate) held: HashSet<mw_world::ChunkPos>,
    pub(crate) held_ms: u32,
}

impl Default for Works {
    fn default() -> Self {
        Self {
            registry: None,
            crew: Crew::default(),
            material: None,
            #[cfg(feature = "factory")]
            mega: None,
            keep: true,
            held: HashSet::new(),
            held_ms: 0,
        }
    }
}

impl Works {
    /// 读本维度的工程；没有存档或读不出时从空开始。
    pub(crate) fn open(registry: &Arc<Registry>, saving: Option<&Saving>) -> Self {
        let read = saving.map(|s| s.with_store(|st| st.read_state(DOMAIN)));
        let mut works = match read {
            Some(Ok(Some(bytes))) => Self::decode(&bytes, registry).unwrap_or_else(|| {
                eprintln!("存档里的工程任务读不出，已丢弃");
                Self::default()
            }),
            Some(Err(e)) => {
                eprintln!("读不出工程任务：{e}");
                Self::default()
            }
            _ => Self::default(),
        };
        works.registry = Some(registry.clone());
        works
    }

    /// 写本维度的状态域，没有工程就删掉。
    pub(crate) fn save(&self, store: &mut dyn StateStore) -> Result<(), String> {
        let Some(registry) = self.registry.as_deref() else {
            return Ok(());
        };
        match self.encode(registry) {
            Some(bytes) => store.write_state(DOMAIN, &bytes),
            None => store.remove_state(DOMAIN),
        }
        .map_err(|e| e.to_string())
    }

    fn encode(&self, registry: &Registry) -> Option<Vec<u8>> {
        let tasks = self.crew.pending();
        #[cfg(feature = "factory")]
        let mega = self.mega.as_ref().map(|m| m.encode(registry));
        #[cfg(not(feature = "factory"))]
        let mega = None::<&[u8]>.map(<[u8]>::to_vec);
        if tasks.is_empty() && mega.is_none() && self.keep {
            return None;
        }
        let mut out = vec![VERSION, u8::from(self.keep)];
        let home = self.crew.home().unwrap_or_default();
        out.extend(home.iter().flat_map(|v| v.to_le_bytes()));
        let name = self
            .material
            .and_then(|id| registry.def(id))
            .map_or("", |d| d.name.as_str());
        out.extend((name.len() as u16).to_le_bytes());
        out.extend(name.as_bytes());
        out.extend((tasks.len() as u32).to_le_bytes());
        for t in tasks {
            out.extend(t.pos.iter().flat_map(|v| v.to_le_bytes()));
            out.push(u8::from(t.fill));
        }
        if let Some(mega) = mega {
            out.extend(mega);
        }
        Some(out)
    }

    fn decode(mut data: &[u8], registry: &Registry) -> Option<Self> {
        fn take<'a>(data: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
            let (head, tail) = data.split_at_checked(n)?;
            *data = tail;
            Some(head)
        }
        fn int(data: &mut &[u8]) -> Option<i32> {
            Some(i32::from_le_bytes(take(data, 4)?.try_into().ok()?))
        }
        fn cell(data: &mut &[u8]) -> Option<[i32; 3]> {
            Some([int(data)?, int(data)?, int(data)?])
        }
        if take(&mut data, 1)? != [VERSION] {
            return None;
        }
        let keep = take(&mut data, 1)? != [0];
        let home = cell(&mut data)?;
        let len = u16::from_le_bytes(take(&mut data, 2)?.try_into().ok()?);
        let name = std::str::from_utf8(take(&mut data, len.into())?).ok()?;
        let mut works = Self {
            material: registry.lookup(name),
            keep,
            ..Self::default()
        };
        let count = int(&mut data)?;
        let mut tasks = Vec::new();
        for _ in 0..count {
            let pos = cell(&mut data)?;
            let fill = take(&mut data, 1)? != [0];
            tasks.push(Task { pos, fill });
        }
        if !tasks.is_empty() {
            works.crew.order(home, tasks);
        }
        #[cfg(feature = "factory")]
        if !data.is_empty() {
            works.mega = crate::megabuild::Mega::decode(data, registry);
        }
        Some(works)
    }
}
