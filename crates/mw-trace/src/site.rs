//! 打点位置：名字与源码位置，第一次用到时登记并得到编号。

use crate::capture::SiteInfo;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, PoisonError};

/// 最多登记这么多个位置，防止把会变的文字当名字时无限增长。超出的归到编号 0。
const MAX_SITES: usize = 4096;

static SITES: Mutex<Vec<&'static Site>> = Mutex::new(Vec::new());
/// 固定占编号 0。
static OVERFLOW: Site = Site {
    name: "（位置太多）",
    file: "",
    line: 0,
    id: AtomicU32::new(1),
};
static NAMED: Mutex<BTreeMap<&'static str, &'static Site>> = Mutex::new(BTreeMap::new());

/// 一个打点位置，放在静态变量里。通常由 [`zone!`](crate::zone) 生成。
pub struct Site {
    name: &'static str,
    file: &'static str,
    line: u32,
    /// 编号加一；0 表示还没登记。
    id: AtomicU32,
}

impl Site {
    /// 建立一个还没登记的位置。
    pub const fn new(name: &'static str, file: &'static str, line: u32) -> Self {
        Self {
            name,
            file,
            line,
            id: AtomicU32::new(0),
        }
    }

    /// 按名字取位置，同名返回同一个。给名字在运行时才知道的打点用，如各系统的名字；
    /// 要查表，比静态的位置慢。
    pub fn named(name: &'static str) -> &'static Self {
        let mut named = NAMED.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(site) = named.get(name) {
            return site;
        }
        if named.len() >= MAX_SITES {
            return &OVERFLOW;
        }
        // 位置要活到进程结束，数量有上限。
        let site: &'static Self = Box::leak(Box::new(Self::new(name, "", 0)));
        named.insert(name, site);
        site
    }

    #[inline]
    pub(crate) fn id(&'static self) -> u32 {
        match self.id.load(Relaxed) {
            0 => self.register(),
            id => id - 1,
        }
    }

    #[cold]
    fn register(&'static self) -> u32 {
        let mut sites = SITES.lock().unwrap_or_else(PoisonError::into_inner);
        if sites.is_empty() {
            sites.push(&OVERFLOW);
        }
        // 等锁期间可能已经由别的线程登记。
        let known = self.id.load(Relaxed);
        if known != 0 {
            return known - 1;
        }
        let id = if sites.len() < MAX_SITES {
            sites.push(self);
            sites.len() as u32 - 1
        } else {
            0
        };
        self.id.store(id + 1, Relaxed);
        id
    }
}

/// 全部已登记的位置，下标就是编号。
pub(crate) fn all() -> Vec<SiteInfo> {
    let sites = SITES.lock().unwrap_or_else(PoisonError::into_inner);
    let info = |s: &&'static Site| SiteInfo {
        name: s.name.to_owned(),
        file: s.file.to_owned(),
        line: s.line,
    };
    sites.iter().map(info).collect()
}
