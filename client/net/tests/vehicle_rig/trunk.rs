//! 车上的箱子：存档里装什么，打开后数一数、拿一点。
use super::{Client, CORE};
use mw_net::SessionCmd;

/// 车上的箱子，相对核心。
pub const TRUNK: [i32; 3] = [-1, 0, 1];

/// 车上的粉碎机，相对核心。
pub const MILL: [i32; 3] = [1, 0, -1];

/// 存档里箱子的内容，按 `chests` v4 手工拼出：27 格，第一格是 8 个圆石。
pub fn trunk_bytes() -> Vec<u8> {
    let mut out = vec![4];
    out.extend(1u32.to_le_bytes());
    let at = CORE.offset(TRUNK);
    for v in [at.x, at.y, at.z] {
        out.extend(v.to_le_bytes());
    }
    out.extend(27u32.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(6u16.to_le_bytes());
    out.extend(b"cobble");
    out.extend(8u32.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend([0; 2 * 26]);
    out
}

impl Client {
    /// 打开着的箱子里一共几件东西；内容还没到时为 0。
    #[allow(dead_code)]
    pub fn inside(&mut self) -> u32 {
        let chest = self.opened.and_then(|at| self.game.chest_at(at));
        chest.map_or(0, |c| {
            let c = c.read().unwrap();
            c.slots().iter().flatten().map(|s| s.count).sum()
        })
    }

    /// 从打开着的箱子的第一格拿 `count` 件。
    #[allow(dead_code)]
    pub fn take(&mut self, count: u32) {
        let at = self.opened.unwrap();
        self.session.send(SessionCmd::Container {
            pos: [at.x, at.y, at.z],
            kind: 0,
            slot: 0,
            count,
            expect_rev: 0,
        });
        self.session.query_chest([at.x, at.y, at.z]);
    }
}
