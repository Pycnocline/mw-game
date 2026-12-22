//! 景观里的坡顶小屋。

use super::{Site, Span};

impl Site<'_> {
    /// 一间坡顶小屋，屋脊沿 `v`；`us`、`vs` 是墙的外沿，`floor` 是地板所在格，`high` 是墙高。
    /// 墙脚一圈石头，四角立柱，墙面用 `wall` 砌，开窗。
    pub(super) fn house(
        &mut self,
        us: Span,
        vs: Span,
        (floor, high): (i64, i64),
        wall: &str,
    ) -> Result<(), String> {
        let (u0, u1, v0, v1) = (*us.start(), *us.end(), *vs.start(), *vs.end());
        let top = floor + high;
        self.fill(us.clone(), floor - 3..=floor, vs.clone(), "cobble")?;
        let mut panes = Vec::new();
        for v in vs {
            for u in us.clone() {
                let (side, end) = (u == u0 || u == u1, v == v0 || v == v1);
                for y in floor + 1..=top {
                    let middle = y == floor + 2 || y == floor + 3;
                    let window = middle
                        && ((side && (v - v0) % 4 == 2 && v < v1 - 1)
                            || (end && (u - u0) % 4 == 2 && u < u1 - 1));
                    let name = match (side, end) {
                        (true, true) => "log",
                        (false, false) => "air",
                        _ if y == floor + 1 => "cobble",
                        // 窗洞空着，玻璃装在里面一格，看得出墙的厚度。
                        _ if window => "air",
                        _ => wall,
                    };
                    self.put(u, y, v, name)?;
                    if window {
                        let inward = |at: i64, low: i64, on: bool| match on {
                            true => at + if at == low { 1 } else { -1 },
                            false => at,
                        };
                        panes.push((inward(u, u0, side), y, inward(v, v0, end)));
                    }
                }
            }
        }
        for (u, y, v) in panes {
            self.put(u, y, v, "glass")?;
        }
        // 每升一格收进一格，屋檐四面各挑出一格。
        for step in 0..=(u1 - u0) / 2 + 1 {
            let (a, b, y) = (u0 - 1 + step, u1 + 1 - step, top + step);
            for v in v0 - 1..=v1 + 1 {
                self.put(a, y, v, "planks")?;
                self.put(b, y, v, "planks")?;
                let gable = v == v0 || v == v1;
                if gable && step > 0 {
                    for u in a + 1..b {
                        self.put(u, y, v, wall)?;
                    }
                }
            }
        }
        // 屋里点一盏灯，傍晚能看见窗里的暖光。
        self.put((u0 + u1) / 2, floor + 3, (v0 + v1) / 2, "vault_lamp_lit")
    }
}
