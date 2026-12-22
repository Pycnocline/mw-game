//! 两次运行的逐刻状态比对：哪些系统在变，从哪一刻起两边不一样，之后怎样扩散。

mod text;

use std::collections::{BTreeMap, BTreeSet};

/// 从开跑算起的毫秒，和那一刻各系统的状态。
pub type Track = Vec<(u64, BTreeMap<String, Vec<u8>>)>;

/// 一次比对的结果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// 用的是哪份存档。
    pub world: String,
    /// 两边各怎么跑的。
    pub runs: [String; 2],
    /// 先是整段粗查；有不同时，后面跟着对出问题那一段的细查。
    pub parts: Vec<Part>,
}

/// 一段时间里每个系统的比对。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Part {
    /// 核对的时刻，从开跑算起的毫秒。
    pub times: Vec<u64>,
    /// 先不同的系统在前，其次是变得多的。
    pub rows: Vec<Row>,
}

/// 一个系统。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// 存档里的域名。
    pub name: String,
    /// 与 [`Part::times`] 逐项对应。
    pub marks: Vec<Mark>,
    /// 第一处不同。
    pub first: Option<First>,
}

/// 某一刻一个系统的情况。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// 两边相同，和上一次核对时也相同。
    Still,
    /// 两边相同，但和上一次核对时不同。
    Moved,
    /// 两边不同。
    Differs,
}

/// 一个系统第一次不同时的样子。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct First {
    /// [`Part::times`] 的下标。
    pub at: usize,
    /// 两边各有多少字节；没有这个系统时为 `None`。
    pub sizes: [Option<usize>; 2],
    /// 第一个不同的字节。
    pub offset: usize,
}

impl Part {
    /// 比对两份。核对时刻须逐项相同，多出来的不看。
    pub fn new(a: &Track, b: &Track) -> Self {
        let pairs = || a.iter().zip(b);
        let names: BTreeSet<&String> = pairs()
            .flat_map(|((_, a), (_, b))| a.keys().chain(b.keys()))
            .collect();
        let row = |name: &String| {
            let mut first = None;
            let mut before = None;
            let mut marks = Vec::new();
            for (at, ((_, a), (_, b))) in pairs().enumerate() {
                let (a, b) = (a.get(name), b.get(name));
                marks.push(if a != b {
                    first.get_or_insert_with(|| First::new(at, a, b));
                    Mark::Differs
                } else if before.is_some_and(|old| old != a) {
                    Mark::Moved
                } else {
                    Mark::Still
                });
                before = Some(a);
            }
            Row {
                name: name.clone(),
                marks,
                first,
            }
        };
        let mut rows: Vec<Row> = names.into_iter().map(row).collect();
        rows.sort_by_key(|r| {
            let first = r.first.map_or(usize::MAX, |f| f.at);
            (first, std::cmp::Reverse(r.moves()))
        });
        Self {
            times: pairs().map(|((at, _), _)| *at).collect(),
            rows,
        }
    }

    /// 最早出现不同的时刻（毫秒），和那一刻不同的系统。
    pub fn first(&self) -> Option<(u64, &[Row])> {
        let at = self.rows.first()?.first?.at;
        let same = |r: &Row| r.first.is_some_and(|f| f.at == at);
        let count = self.rows.iter().take_while(|r| same(r)).count();
        Some((*self.times.get(at)?, &self.rows[..count]))
    }

    /// 变过或不同的系统有几个。全都没动时，“一致”说明不了什么。
    pub fn moved(&self) -> usize {
        self.rows.iter().filter(|r| r.moves() > 0).count()
    }
}

impl Row {
    /// 变过或不同的时刻有几个。
    pub fn moves(&self) -> usize {
        self.marks.iter().filter(|m| **m != Mark::Still).count()
    }
}

impl First {
    fn new(at: usize, a: Option<&Vec<u8>>, b: Option<&Vec<u8>>) -> Self {
        let bytes = a.into_iter().flatten().zip(b.into_iter().flatten());
        let offset = bytes.take_while(|(x, y)| x == y).count();
        Self {
            at,
            sizes: [a.map(Vec::len), b.map(Vec::len)],
            offset,
        }
    }
}

#[cfg(test)]
mod tests;
