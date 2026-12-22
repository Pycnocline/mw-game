//! 体素按页合批规划：批计划、间接绘制命令与录制，以及绘制顺序的参照实现。
//!
//! 每帧实际走的是 `select`（只排一次、按页分桶、可跨帧沿用）。这里的 `sort_opaque`、
//! `sort_translucent`、`build_batch_plan` 用最直接的写法定义顺序，供测试与基准核对。

/// 与 `wgpu::util::DrawIndexedIndirectArgs` 对齐的 20 字节间接索引绘制命令。
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct DrawIndexedIndirectArgs {
    /// 索引数量。
    pub index_count: u32,
    /// 实例数量（体素区块固定为 1）。
    pub instance_count: u32,
    /// 起始索引偏移。
    pub first_index: u32,
    /// 顶点基址偏移。
    pub base_vertex: i32,
    /// 起始实例号（对应 `origins` 缓冲槽位）。
    pub first_instance: u32,
}

/// 待排序与合批的单个区块网格绘制条目。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawEntry {
    /// 区块坐标键，用于确定性次级排序。
    pub key: [i32; 3],
    /// 所在 `Arena` 页编号。
    pub page: u32,
    /// 到相机的距离平方。
    pub dist_sq: f32,
    /// 起始索引偏移。
    pub first_index: u32,
    /// 索引数量。
    pub index_count: u32,
    /// 顶点基址偏移。
    pub base_vertex: u32,
    /// 在 `origins` 存储缓冲中的槽位编号。
    pub slot: u32,
}

/// 同一 `Arena` 页内的一段连续间接绘制命令区间。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageRun {
    /// 需要绑定的 `Arena` 页编号。
    pub page: u32,
    /// 在 `BatchPlan::cmds` 中的起始下标。
    pub first_cmd: u32,
    /// 连续命令条数。
    pub cmd_count: u32,
}

/// 单个通道（不透明或半透明）的合批绘制计划。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BatchPlan {
    /// 按提交顺序排列的间接绘制命令。
    pub cmds: Vec<DrawIndexedIndirectArgs>,
    /// 连续同页命令合并后的页区间。
    pub runs: Vec<PageRun>,
}

impl BatchPlan {
    /// 清空计划内容并复用已分配容量。
    pub fn clear(&mut self) {
        self.cmds.clear();
        self.runs.clear();
    }

    /// 在末尾追加一条命令；与上一条同页就并入同一区间。
    pub fn push(&mut self, page: u32, cmd: DrawIndexedIndirectArgs) {
        self.cmds.push(cmd);
        match self.runs.last_mut() {
            Some(last) if last.page == page => last.cmd_count += 1,
            _ => self.runs.push(PageRun {
                page,
                first_cmd: (self.cmds.len() - 1) as u32,
                cmd_count: 1,
            }),
        }
    }

    /// 计算该计划在给定 MDI 开关下的 Draw Call 提交次数。
    pub fn draw_calls(&self, mdi: bool) -> usize {
        if mdi {
            self.runs.len()
        } else {
            self.cmds.len()
        }
    }
}

/// 不透明条目按 `(page, dist_sq 近到远, key)` 排序：减少切页并保留页内 Early-Z。
pub fn sort_opaque(entries: &mut [DrawEntry]) {
    entries.sort_unstable_by(|a, b| {
        a.page
            .cmp(&b.page)
            .then_with(|| a.dist_sq.total_cmp(&b.dist_sq))
            .then_with(|| a.key.cmp(&b.key))
    });
}

/// 半透明条目严格按 `(dist_sq 远到近, key)` 排序，禁止按页重排以保证混合正确。
pub fn sort_translucent(entries: &mut [DrawEntry]) {
    entries.sort_unstable_by(|a, b| {
        b.dist_sq
            .total_cmp(&a.dist_sq)
            .then_with(|| a.key.cmp(&b.key))
    });
}

/// 将已排序的绘制条目生成 `BatchPlan`（仅合并相邻同页条目，绝不打乱顺序）。
pub fn build_batch_plan(sorted: &[DrawEntry], out: &mut BatchPlan) {
    out.clear();
    out.cmds.reserve(sorted.len());
    for e in sorted {
        let cmd = DrawIndexedIndirectArgs {
            index_count: e.index_count,
            instance_count: 1,
            first_index: e.first_index,
            base_vertex: e.base_vertex as i32,
            first_instance: e.slot,
        };
        out.push(e.page, cmd);
    }
}

/// 将 `BatchPlan` 记录到渲染通道：MDI 可用时按页间接多绘，否则逐条 `draw_indexed`。
pub(super) fn record_plan(
    pass: &mut wgpu::RenderPass<'_>,
    arena: &super::arena::Arena,
    plan: &BatchPlan,
    indirect: Option<&wgpu::Buffer>,
) {
    const CMD_BYTES: u64 = std::mem::size_of::<DrawIndexedIndirectArgs>() as u64;
    let mut bound = None;
    for run in &plan.runs {
        if bound != Some(run.page) {
            arena.bind(pass, run.page);
            bound = Some(run.page);
        }
        if let Some(indirect) = indirect {
            pass.multi_draw_indexed_indirect(
                indirect,
                u64::from(run.first_cmd) * CMD_BYTES,
                run.cmd_count,
            );
        } else {
            let start = run.first_cmd as usize;
            let end = start + run.cmd_count as usize;
            for cmd in &plan.cmds[start..end] {
                pass.draw_indexed(
                    cmd.first_index..cmd.first_index + cmd.index_count,
                    cmd.base_vertex,
                    cmd.first_instance..cmd.first_instance + 1,
                );
            }
        }
    }
}
