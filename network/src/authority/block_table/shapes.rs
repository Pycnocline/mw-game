//! 不满一格的实心方块挡人的盒子。权威端不读资源包，清单由客户端测试
//! `client/play/tests/walk_shapes.rs` 从默认资源包生成并核对，不手改。

use mw_world::state::Aabb;
use std::collections::BTreeMap;
use std::sync::LazyLock;

static SHAPES: LazyLock<BTreeMap<&'static str, Vec<Aabb>>> = LazyLock::new(|| {
    include_str!("walk_shapes.txt")
        .lines()
        .filter_map(|line| {
            let (name, boxes) = line.split_once('\t')?;
            Some((name, boxes.split(';').filter_map(parse).collect()))
        })
        .collect()
});

fn parse(text: &str) -> Option<Aabb> {
    let mut n = text.split(' ').map(str::parse::<u8>);
    let mut next = || n.next()?.ok();
    let min = [next()?, next()?, next()?];
    let max = [next()?, next()?, next()?];
    Some(Aabb::new(min, max))
}

/// `name` 在清单里的盒子，单位 1/32 格；整格方块不在清单里。
pub(super) fn partial_boxes(name: &str) -> Option<&'static [Aabb]> {
    SHAPES.get(name).map(Vec::as_slice)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_parses_and_the_bed_is_low() {
        let text = include_str!("walk_shapes.txt");
        for line in text.lines() {
            let (name, boxes) = line.split_once('\t').unwrap();
            assert_eq!(
                partial_boxes(name).map(<[_]>::len),
                Some(boxes.split(';').count())
            );
        }
        for name in mw_sandbox::bed::names() {
            let boxes = partial_boxes(&name).unwrap();
            assert!(boxes.iter().all(|b| b.max[1] < 32), "{name}");
        }
    }
}
