//! 单条命令通过核对后的提交：联合结算、`command_as`、修订、唤醒与快照重发。

use crate::command::{CommandError, RawCmd, Receipt};
use crate::world::World;

impl World {
    /// 目标系统与修订、守卫都已核对后执行命令，不写命令账本。
    /// 失败时目标与联合参与者状态、修订均不变。
    pub(super) fn commit_command(&mut self, cmd: &RawCmd) -> Result<Receipt, CommandError> {
        let committed = crate::joint::between_ticks(self, cmd)?;
        let tick_ms = u64::from(self.cfg.tick_ms);
        let target_node = self
            .batches
            .iter_mut()
            .flat_map(|b| b.nodes.iter_mut())
            .find(|n| n.name == cmd.target)
            .expect("已核对系统和修订");
        let output = match committed {
            Some(output) => output,
            None => target_node
                .system
                .command_as(cmd.player, self.now_ms, &cmd.payload)
                .map_err(CommandError::Rejected)?,
        };
        target_node.revision += 1;
        let now = self.now_ms;
        target_node.due = crate::joint::next_due(
            target_node.system.wake_after_command(now),
            target_node.due,
            now,
            tick_ms,
        );
        target_node.publish(&mut self.views);
        Ok(Receipt {
            revision: target_node.revision,
            output,
        })
    }

    /// 已置毒的世界拒绝提交。
    pub(super) fn refuse_if_poisoned(&self) -> Result<(), CommandError> {
        match &self.poisoned {
            Some(why) => Err(CommandError::Rejected(format!("世界已置毒：{why}"))),
            None => Ok(()),
        }
    }

    /// 分组提交在部分应用后失败时的原因；`None` 表示世界健康。
    pub fn poisoned(&self) -> Option<&str> {
        self.poisoned.as_deref()
    }
}
