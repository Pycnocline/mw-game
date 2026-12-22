//! 拆除整条传输线先退回源端，放不下的物资只在回执交还一次。
use crate::transfer::cut;
use crate::LogisticsSystem;
use mw_runtime::Writer;
use mw_world::BlockPos;

impl LogisticsSystem {
    pub(crate) fn unlink(
        &mut self,
        src: BlockPos,
        dst: BlockPos,
        items: bool,
    ) -> Result<Vec<u8>, String> {
        let mut w = Writer::new();
        if items {
            let i = self
                .item_links
                .iter()
                .position(|l| (l.src_pos, l.dst_pos) == (src, dst))
                .ok_or("物品线不存在")?;
            let mut old = self.item_links.remove(i);
            self.schedule.remove(i, &old);
            cut(&mut self.changes.lines, i);
            self.changes.cut_lines.push(i);
            let mut source = old.link.src.write().unwrap_or_else(|e| e.into_inner());
            for stack in old.link.line.drain() {
                let left = stack.count - source.give(stack);
                if left < stack.count {
                    self.changes.chests.insert(src);
                    self.schedule.put(src);
                }
                if left > 0 {
                    w.u32(stack.item).u32(left);
                }
            }
        } else {
            let i = self
                .fluid_links
                .iter()
                .position(|l| (l.src_pos, l.dst_pos) == (src, dst))
                .ok_or("流体线不存在")?;
            let mut old = self.take_fluid_link(i);
            if let Some((kind, amount)) = old.link.line.drain() {
                self.flow.in_transit -= u64::from(amount);
                let mut source = old.link.src.write().unwrap_or_else(|e| e.into_inner());
                let left = amount - source.fill(kind, amount).unwrap_or(0);
                if left > 0 {
                    w.u32(kind).u32(left);
                }
            }
            self.fluid_running = self.has_fluid_work();
            self.changes.tanks.insert(src);
            self.changes.fluid_moved = true;
        }
        Ok(w.finish())
    }
}
