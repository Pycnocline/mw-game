//! 长方体清单：大型造型数据的文本格式。脚本写出端是 `tools/box_list.py`，游戏内是 [`write`]。
//!
//! 一行一项，空行和 `#` 开头的行忽略：
//! - `> 组名`：之后的长方体归这一组；之前的归空组名。
//! - `= 键`：之后的长方体都用这个键（方块名或造型键，由读取方解释）。
//! - `x0 y0 z0 x1 y1 z1`：两角都含在内的长方体。
//! - 末尾加 `m`：同时在 x 取反的位置再放一份，长方体自己占住的格子不重复算。

use std::collections::BTreeMap;

/// 清单展开后的一格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoxCell<'a> {
    /// 所在组名，没分组时为空。
    pub group: &'a str,
    /// 这一格的键。
    pub key: &'a str,
    /// 坐标 `[x, y, z]`。
    pub at: [i32; 3],
}

/// 展开清单里的全部格子。组按出现次序排列，组内按 `y`、`z`、`x` 从小到大。
///
/// # Errors
///
/// 有看不懂的行时返回带原文的说明。
pub fn parse(text: &str) -> Result<Vec<BoxCell<'_>>, String> {
    let mut out = Vec::new();
    let (mut group, mut key, mut start) = ("", None, 0);
    for line in text.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix("> ") {
            sort(&mut out[start..]);
            (group, key, start) = (name, None, out.len());
        } else if let Some(name) = line.strip_prefix("= ") {
            key = Some(name);
        } else {
            let bad = || format!("长方体清单有坏行：{line}");
            let ([x0, y0, z0, x1, y1, z1], mirrored) = row(line).ok_or_else(bad)?;
            let key = key.ok_or_else(bad)?;
            let mut fill = |from: i32, to: i32| {
                for y in y0..=y1 {
                    for z in z0..=z1 {
                        out.extend((from..=to).map(|x| BoxCell {
                            group,
                            key,
                            at: [x, y, z],
                        }));
                    }
                }
            };
            fill(x0, x1);
            if mirrored {
                // 倒影里落在原长方体内的那一段跳过；倒影整个在左边时不受影响。
                if -x0 > x1 {
                    fill((-x1).max(x1 + 1), -x0);
                } else {
                    fill(-x1, (-x0).min(x0 - 1));
                }
            }
        }
    }
    sort(&mut out[start..]);
    Ok(out)
}

/// 把格子写成清单正文（不分组、不用镜像）。长方体先沿 x、再沿 z、再沿 y 尽量扩大。
#[must_use]
pub fn write<'a>(cells: impl IntoIterator<Item = ([i32; 3], &'a str)>) -> String {
    let mut left: BTreeMap<[i32; 3], &str> = cells
        .into_iter()
        .map(|([x, y, z], key)| ([y, z, x], key))
        .collect();
    let mut rows = Vec::new();
    while let Some((&low, &key)) = left.first_key_value() {
        let mut high = low;
        // 下标 2、1、0 依次是 x、z、y。
        for axis in [2, 1, 0] {
            loop {
                let (mut from, mut to) = (low, high);
                (from[axis], to[axis]) = (high[axis] + 1, high[axis] + 1);
                if !span(from, to).all(|p| left.get(&p) == Some(&key)) {
                    break;
                }
                high[axis] += 1;
            }
        }
        for p in span(low, high) {
            left.remove(&p);
        }
        rows.push((key, low, high));
    }
    rows.sort_unstable();
    let (mut text, mut last) = (String::new(), None);
    for (key, [y0, z0, x0], [y1, z1, x1]) in rows {
        if last.replace(key) != Some(key) {
            text.push_str(&format!("= {key}\n"));
        }
        text.push_str(&format!("{x0} {y0} {z0} {x1} {y1} {z1}\n"));
    }
    text
}

fn span(a: [i32; 3], b: [i32; 3]) -> impl Iterator<Item = [i32; 3]> {
    (a[0]..=b[0])
        .flat_map(move |y| (a[1]..=b[1]).flat_map(move |z| (a[2]..=b[2]).map(move |x| [y, z, x])))
}

fn sort(cells: &mut [BoxCell<'_>]) {
    cells.sort_unstable_by_key(|c| (c.at[1], c.at[2], c.at[0]));
}

/// 一行长方体：两角和是否镜像。
fn row(line: &str) -> Option<([i32; 6], bool)> {
    let mut fields = line.split(' ');
    let mut n = [0; 6];
    for v in &mut n {
        *v = fields.next()?.parse().ok()?;
    }
    let mirrored = match fields.next() {
        None => false,
        Some("m") => true,
        Some(_) => return None,
    };
    let ordered = (0..3).all(|a| n[a] <= n[a + 3]);
    (ordered && fields.next().is_none()).then_some((n, mirrored))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn xs(text: &str) -> Vec<i32> {
        parse(text).unwrap().iter().map(|c| c.at[0]).collect()
    }

    #[test]
    fn mirrored_boxes_never_repeat_a_cell() {
        assert_eq!(xs("= a\n-3 0 0 -2 0 0 m"), [-3, -2, 2, 3]);
        assert_eq!(xs("= a\n-2 0 0 0 0 0 m"), [-2, -1, 0, 1, 2]);
        assert_eq!(xs("= a\n-1 0 0 2 0 0 m"), [-2, -1, 0, 1, 2]);
        assert_eq!(xs("= a\n2 0 0 3 0 0 m"), [-3, -2, 2, 3]);
    }

    #[test]
    fn groups_keep_their_order_and_cells_sort_by_height_first() {
        let cells =
            parse("# 说明\n> b\n= k\n0 1 0 0 1 0\n5 0 0 5 0 0\n> a\n= j\n0 0 0 0 0 0").unwrap();
        let got: Vec<_> = cells.iter().map(|c| (c.group, c.key, c.at)).collect();
        let want = [
            ("b", "k", [5, 0, 0]),
            ("b", "k", [0, 1, 0]),
            ("a", "j", [0, 0, 0]),
        ];
        assert_eq!(got, want);
    }

    #[test]
    fn written_lists_read_back_cell_for_cell() {
        let mut cells: Vec<([i32; 3], &str)> = Vec::new();
        for x in -2..=2 {
            for y in 0..3 {
                for z in 0..2 {
                    let key = if y == 1 && x == 0 { "b" } else { "a" };
                    cells.push(([x, y, z], key));
                }
            }
        }
        cells.push(([7, 0, -1], "b"));
        let text = write(cells.iter().copied());
        let mut back: Vec<_> = parse(&text)
            .unwrap()
            .iter()
            .map(|c| (c.at, c.key))
            .collect();
        back.sort_unstable();
        cells.sort_unstable();
        assert_eq!(back, cells);
        assert!(text.lines().count() < 10, "{text}");
    }

    #[test]
    fn bad_lines_are_rejected() {
        for text in [
            "0 0 0 0 0 0",
            "= a\n1 0 0 0 0 0",
            "= a\n0 0 0 0 0",
            "= a\n0 0 0 0 0 0 q",
        ] {
            assert!(parse(text).is_err(), "{text}");
        }
    }
}
