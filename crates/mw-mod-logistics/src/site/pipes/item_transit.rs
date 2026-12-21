//! 现场管网的在途存档与只读运输量。
use super::*;

impl Pipes {
    /// 保存正在运行和等待区块载入的整条管线。货物用稳定名称。
    pub fn save_transit(&self, name: impl Fn(u32) -> Option<String>) -> Result<Vec<u8>, String> {
        // 休眠的线要先补齐段内进度，存档才与逐线结算一致。
        let mut links = self.links.write().unwrap_or_else(|e| e.into_inner());
        links.materialize();
        transit::save(
            &self.parked,
            self.runs
                .iter()
                .zip(&links.items)
                .map(|(run, link)| (Route::of(&run.chain), link.line.capture())),
            name,
        )
    }

    /// 须在区块加载之前调用。首帧接线按位置匹配，防止按机器临时编号串货。
    pub fn load_transit(
        &mut self,
        bytes: &[u8],
        id: impl Fn(&str) -> Option<u32>,
    ) -> Result<(), String> {
        if !self.runs.is_empty() {
            return Err("活动管线不能重复载入".into());
        }
        self.parked = transit::load(bytes, id)?;
        Ok(())
    }

    /// 在途货物总数，测试和界面用。
    pub fn in_transit(&self) -> u32 {
        self.parked.values().map(Payload::count).sum::<u32>()
            + self
                .trees
                .set
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .items
                .iter()
                .map(|l| l.in_transit())
                .sum::<u32>()
            + self
                .links
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .items
                .iter()
                .map(|l| l.line.in_transit())
                .sum::<u32>()
            + self.node_in_transit()
            + self.route_in_transit()
    }

    /// 在跑的线数。
    pub fn run_count(&self) -> usize {
        self.runs.len()
    }
}
