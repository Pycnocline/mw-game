//! 站点命令：place、dismantle 与其余编辑操作，统一携带认证后的调用者。

use super::{parse, Entry, Site, Sites};
use crate::BlockPos;

impl<S: Site> Sites<S> {
    pub(super) fn run_command(
        &mut self,
        player: Option<u64>,
        now: u64,
        bytes: &[u8],
    ) -> Result<Vec<u8>, String> {
        let args: Vec<_> = std::str::from_utf8(bytes)
            .map_err(|_| "站点操作须为有效文本")?
            .split_ascii_whitespace()
            .collect();
        let [op, x, y, z, params @ ..] = args.as_slice() else {
            return Err("需要操作和三个坐标".into());
        };
        let pos = BlockPos::new(parse(x)?, parse(y)?, parse(z)?);
        let (state, receipt) = if *op == "place" {
            if self.storage.contains_key(&pos) {
                return Err("此位置已有设备".into());
            }
            (S::place_by(player, params)?, Vec::new())
        } else {
            let mut row = self.storage.get(&pos).ok_or("此位置没有设备")?.clone();
            if now < row.at {
                return Err("操作时间早于上次结算".into());
            }
            if now > row.at && row.due.is_some() {
                row.state.advance(row.at, now, self.seed);
            }
            if *op == "dismantle" {
                let receipt = row.state.dismantle(player)?;
                self.uninstall(pos);
                return Ok(receipt);
            }
            let output = row.state.edit_by(player, op, params)?;
            (row.state, output)
        };
        self.install(
            pos,
            Entry {
                state,
                at: now,
                due: None,
            },
        );
        Ok(receipt)
    }
}
