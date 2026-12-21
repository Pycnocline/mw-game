//! 设备集合固定时，整页的申请与限额恒定。只有授权数受分组与截止点影响。
use crate::{Grid, LoadReq, Power, TermStatus};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Work {
    Keep,
    Validate,
    Difference,
    Granted,
    Denied,
}

pub(super) struct Input<'a> {
    rows: [&'a [LoadReq]; 2],
    dirty: bool,
    grants: [usize; 2],
    work: Work,
}

impl<'a> Input<'a> {
    pub fn new(active: &'a [LoadReq], pending: &'a [LoadReq], dirty: bool) -> Self {
        Self {
            rows: [active, pending],
            dirty,
            grants: [0; 2],
            work: Work::Keep,
        }
    }

    pub fn len(&self) -> usize {
        self.rows[0].len() + self.rows[1].len()
    }

    /// 返回需要读的端口数，供调度方判断是否值得并行。
    pub fn prepare(
        &mut self,
        old: &mut Page,
        reset: bool,
        fixed: bool,
        left: &mut [usize; 2],
    ) -> usize {
        for (i, budget) in left.iter_mut().enumerate() {
            self.grants[i] = (*budget).min(self.rows[i].len());
            *budget -= self.grants[i];
        }
        let dirty = self.dirty || old.lens != self.rows.map(<[LoadReq]>::len);
        if reset || (dirty && !fixed) {
            self.work = Work::Validate;
            return self.len();
        }
        let n = self.grants[0] + self.grants[1];
        let all_or_none = n == 0 || n == self.len();
        if (all_or_none && n == old.grants[0] + old.grants[1])
            || (!dirty && self.grants == old.grants)
        {
            // 重排后下一轮的差量须从本次分组开始。
            old.remember(self);
            return 0;
        }
        let denied = self.len() - n;
        let changed =
            self.grants[0].abs_diff(old.grants[0]) + self.grants[1].abs_diff(old.grants[1]);
        if !dirty && changed < n.min(denied) {
            self.work = Work::Difference;
            changed
        } else if n <= denied {
            self.work = Work::Granted;
            n
        } else {
            self.work = Work::Denied;
            denied
        }
    }

    pub fn changed(&self) -> bool {
        self.work != Work::Keep
    }
}

pub(super) struct Branch {
    pub requested: Power,
    pub granted: Power,
    pub limit: Power,
}

impl Branch {
    pub fn new(limit: Power) -> Self {
        Self {
            requested: 0,
            granted: 0,
            limit,
        }
    }
}

#[derive(Clone)]
struct Counts {
    requested: u32,
    granted: u32,
    limit: u32,
}

const EMPTY: Counts = Counts {
    requested: 0,
    granted: 0,
    limit: u32::MAX,
};

pub(super) struct Page {
    counts: Vec<Counts>,
    lens: [usize; 2],
    grants: [usize; 2],
    valid: bool,
}

impl Page {
    pub fn new(width: usize) -> Self {
        Self {
            counts: vec![EMPTY; width],
            lens: [0; 2],
            grants: [0; 2],
            valid: false,
        }
    }

    pub fn len(&self) -> usize {
        self.lens[0] + self.lens[1]
    }

    fn remember(&mut self, row: &Input<'_>) {
        self.lens = row.rows.map(<[LoadReq]>::len);
        self.grants = row.grants;
    }

    pub fn subtract(&self, totals: &mut [Branch], row: &Input<'_>) {
        for (t, c) in totals.iter_mut().zip(&self.counts) {
            if row.work == Work::Validate {
                t.requested -= u64::from(c.requested);
            }
            t.granted -= u64::from(c.granted);
        }
    }

    pub fn add(&self, totals: &mut [Branch], row: &Input<'_>) -> Option<()> {
        if !self.valid {
            return None;
        }
        for (t, c) in totals.iter_mut().zip(&self.counts) {
            if row.work == Work::Validate {
                t.requested += u64::from(c.requested);
                // 历史最窄端口只可能保守回退，下轮重建即重新计算。
                t.limit = t.limit.min(u64::from(c.limit));
            }
            t.granted += u64::from(c.granted);
        }
        Some(())
    }

    pub fn refresh(&mut self, row: &Input<'_>, grid: &Grid, links: &[usize], q: Power) {
        self.valid = self.recount(row, grid, links, q).is_some();
        self.remember(row);
    }

    fn recount(&mut self, row: &Input<'_>, grid: &Grid, links: &[usize], q: Power) -> Option<()> {
        match row.work {
            Work::Validate => self.counts.fill(EMPTY),
            Work::Granted => self.counts.iter_mut().for_each(|c| c.granted = 0),
            Work::Denied => self.counts.iter_mut().for_each(|c| c.granted = c.requested),
            _ => {}
        }
        for (i, group) in row.rows.iter().enumerate() {
            let n = row.grants[i];
            let old = self.grants[i];
            let subset = match row.work {
                Work::Validate => *group,
                Work::Granted => &group[..n],
                Work::Denied => &group[n..],
                Work::Difference => &group[old.min(n)..old.max(n)],
                Work::Keep => continue,
            };
            for (rank, load) in subset.iter().enumerate() {
                let c = self.counts.get_mut(*links.get(load.port.node)?)?;
                if row.work == Work::Validate {
                    if load.demand != q || grid.topology().load_status(load) != TermStatus::Ok {
                        return None;
                    }
                    c.requested += 1;
                    c.granted += u32::from(rank < n);
                    c.limit = c.limit.min(load.port.capacity() as u32);
                } else if row.work == Work::Denied || (row.work == Work::Difference && n < old) {
                    c.granted = c.granted.checked_sub(1)?;
                } else {
                    c.granted += 1;
                }
            }
        }
        Some(())
    }
}
