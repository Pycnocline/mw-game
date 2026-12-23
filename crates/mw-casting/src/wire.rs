//! 联机用的两种写法：客户端把整张砂床写进一段短文本交给服务端；服务端把砂床和手艺簿
//! 写成窗口字节回给客户端。规则仍在本 crate，两边不另抄一份。

use crate::grid::{Cut, H, W};
use crate::layout::{LAYOUTS, MAX_TIN};
use crate::save::Beds;
use crate::Bed;
use mw_coord::Coord;

/// 窗口字节的开头，与机器、储罐窗口区分。
pub const WINDOW: u8 = b'B';
/// 每个字符装六格。
const BITS: usize = 6;
/// 第一个字符代表全零。
const ZERO: u8 = b'0';

fn cells() -> impl Iterator<Item = (u8, u8)> {
    (0..H).flat_map(|y| (0..W).map(move |x| (x, y)))
}

/// `at` 处的砂床写成一段不超过 128 字节的文本。
pub fn bed_text(at: [Coord; 3], bed: &Bed) -> String {
    let all: Vec<bool> = cells().map(|c| bed.cut().get(c)).collect();
    let cut: String = all
        .chunks(BITS)
        .map(|six| {
            let v = six.iter().rev().fold(0, |v, &on| v * 2 + u8::from(on));
            char::from(ZERO + v)
        })
        .collect();
    let [x, y, z] = at;
    format!("{x},{y},{z},{},{},{cut}", bed.layout_index(), bed.tin)
}

/// 读回 [`bed_text`]；不合规则时报错。
pub fn parse_bed(text: &str) -> Result<([Coord; 3], Bed), String> {
    let bad = || "砂床文本不对".to_owned();
    // 图样字符里含有逗号以外的任意符号，放在最后整段取。
    let parts: Vec<&str> = text.splitn(6, ',').collect();
    let [x, y, z, layout, tin, cut] = parts[..] else {
        return Err(bad());
    };
    let num = |s: &str| s.parse::<Coord>().map_err(|_| bad());
    let at = [num(x)?, num(y)?, num(z)?];
    let layout: usize = layout.parse().map_err(|_| bad())?;
    let tin: u32 = tin.parse().map_err(|_| bad())?;
    let count = usize::from(W) * usize::from(H);
    if layout >= LAYOUTS.len() || tin > MAX_TIN || cut.len() != count.div_ceil(BITS) {
        return Err(bad());
    }
    let mut bed = Bed {
        layout,
        tin,
        cut: Cut::default(),
    };
    let values = cut.bytes().map(|b| b.wrapping_sub(ZERO));
    for (chunk, v) in cells().collect::<Vec<_>>().chunks(BITS).zip(values) {
        if v >= 1 << BITS {
            return Err(bad());
        }
        for (i, &cell) in chunk.iter().enumerate() {
            if (v >> i) & 1 == 1 && !bed.dig(cell, true) {
                return Err("砂床的槽压住了铸模或浇口".to_owned());
            }
        }
    }
    Ok((at, bed))
}

/// `at` 处的砂床和 `beds` 的手艺簿，写成窗口字节。
pub fn window(beds: &Beds, at: [Coord; 3]) -> Vec<u8> {
    let mut one = Beds::default();
    one.set(at, beds.get(at));
    one.learn_from(beds);
    let mut out = vec![WINDOW];
    out.extend(one.encode());
    out
}

/// 读回 [`window`]；开头不是砂床窗口时返回 `None`。
pub fn read_window(data: &[u8]) -> Option<Result<Beds, String>> {
    let (&first, rest) = data.split_first()?;
    (first == WINDOW).then(|| Beds::decode(rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dug_bed_survives_the_round_trip_and_fits_one_field() {
        let mut bed = Bed {
            tin: 3,
            ..Bed::default()
        };
        for x in 1..20 {
            bed.dig((x, 8), true);
        }
        let at = [Coord::MIN, -5, Coord::MAX];
        let text = bed_text(at, &bed);
        assert!(text.len() <= 128, "{}", text.len());
        assert_eq!(parse_bed(&text), Ok((at, bed.clone())));

        let mut beds = Beds::default();
        beds.set(at, bed);
        let bytes = window(&beds, at);
        assert_eq!(read_window(&bytes), Some(Ok(beds)));
        assert_eq!(read_window(b"K"), None);
    }
}
