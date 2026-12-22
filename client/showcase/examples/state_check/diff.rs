//! 两份逐刻状态的比对。

use crate::run::Pace;
use std::collections::{BTreeMap, BTreeSet};

/// 从开跑算起的毫秒，和那一刻各系统的状态。
pub type Track = Vec<(u64, BTreeMap<String, Vec<u8>>)>;

#[derive(Debug, PartialEq)]
pub struct Domain {
    pub name: String,
    /// 两边各有多少字节；没有这个系统时为 `None`。
    pub sizes: [Option<usize>; 2],
    /// 第一个不同的字节。
    pub offset: usize,
}

#[derive(Debug, PartialEq)]
pub struct Difference {
    pub at_ms: u64,
    pub domains: Vec<Domain>,
}

/// 第一处不同。两份的核对时刻由同一个窗口排出，逐项对应。
pub fn first_difference(a: &Track, b: &Track) -> Option<Difference> {
    a.iter().zip(b).find_map(|((at_ms, a), (_, b))| {
        let names: BTreeSet<_> = a.keys().chain(b.keys()).collect();
        let domains: Vec<_> = names
            .into_iter()
            .filter_map(|n| domain(n, a.get(n), b.get(n)))
            .collect();
        (!domains.is_empty()).then_some(Difference {
            at_ms: *at_ms,
            domains,
        })
    })
}

/// 从头到尾变过的系统有几个。全都没动时，“一致”说明不了什么。
pub fn moved(track: &Track) -> usize {
    let [(_, first), .., (_, last)] = track.as_slice() else {
        return 0;
    };
    let names: BTreeSet<_> = first.keys().chain(last.keys()).collect();
    names
        .into_iter()
        .filter(|n| first.get(*n) != last.get(*n))
        .count()
}

fn domain(name: &str, a: Option<&Vec<u8>>, b: Option<&Vec<u8>>) -> Option<Domain> {
    if a == b {
        return None;
    }
    let bytes = |v: Option<&Vec<u8>>| v.cloned().unwrap_or_default();
    let (x, y) = (bytes(a), bytes(b));
    let same = x.iter().zip(&y).take_while(|(x, y)| x == y).count();
    Some(Domain {
        name: name.to_owned(),
        sizes: [a.map(Vec::len), b.map(Vec::len)],
        offset: same,
    })
}

impl Difference {
    pub fn print(&self, a: Pace, b: Pace) {
        println!(
            "不一致：开跑后第 {} 毫秒，{a} 与 {b} 第一次不同",
            self.at_ms
        );
        let size = |s: Option<usize>| s.map_or("没有".to_owned(), |n| format!("{n} 字节"));
        for d in &self.domains {
            let [x, y] = d.sizes.map(size);
            println!("  {}：{x} / {y}，从第 {} 字节起不同", d.name, d.offset);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: u64, items: &[(&str, &[u8])]) -> (u64, BTreeMap<String, Vec<u8>>) {
        (
            ms,
            items
                .iter()
                .map(|(n, b)| ((*n).to_owned(), b.to_vec()))
                .collect(),
        )
    }

    #[test]
    fn reports_the_earliest_moment_and_every_system_that_differs_then() {
        let a = vec![
            at(0, &[("p", b"1"), ("q", b"abc")]),
            at(50, &[("p", b"1"), ("q", b"abc")]),
        ];
        assert_eq!(first_difference(&a, &a), None);
        assert_eq!(moved(&a), 0);
        let b = vec![
            at(0, &[("p", b"1"), ("q", b"abc")]),
            at(50, &[("q", b"abd"), ("r", b"")]),
        ];
        assert_eq!(moved(&b), 3);
        let d = first_difference(&a, &b).unwrap();
        assert_eq!(d.at_ms, 50);
        let got: Vec<_> = d
            .domains
            .iter()
            .map(|d| (d.name.as_str(), d.sizes, d.offset))
            .collect();
        assert_eq!(
            got,
            [
                ("p", [Some(1), None], 0),
                ("q", [Some(3); 2], 2),
                ("r", [None, Some(0)], 0)
            ]
        );
    }
}
