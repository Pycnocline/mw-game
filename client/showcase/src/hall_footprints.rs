//! 全量展示世界把样板厂房搭在一起：这里核对它们的占地（连墙外的柜、罐、管线和造型）不相碰。

use crate::running_hall::{Sample, ALL};

/// 占的范围：[西, 北, 东, 南]。
fn footprint(s: &Sample) -> [i32; 4] {
    let yard = s.yard.iter().flat_map(|&(a, b, _)| [a, b]);
    let cells = [[0; 3], s.print().last]
        .into_iter()
        .chain(s.parts.iter().map(|p| p.0))
        .chain(yard);
    cells.fold([i32::MAX, i32::MAX, i32::MIN, i32::MIN], |a, c| {
        let (x, z) = (s.origin.x + c[0], s.origin.z + c[2]);
        [a[0].min(x), a[1].min(z), a[2].max(x), a[3].max(z)]
    })
}

#[test]
fn samples_do_not_overlap() {
    for (i, a) in ALL.iter().enumerate() {
        for b in &ALL[i + 1..] {
            let (p, q) = (footprint(a), footprint(b));
            let apart = p[2] < q[0] || q[2] < p[0] || p[3] < q[1] || q[3] < p[1];
            assert!(apart, "{} {p:?} 与 {} {q:?} 重叠", a.id, b.id);
        }
    }
}
