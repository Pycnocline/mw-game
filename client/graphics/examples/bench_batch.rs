//! 无头 CPU 合批基准：对比 1k / 4k / 8k / 16k 可见区块下的准备耗时、Draw Call 数与页数。
use mw_graphics::voxel::batch::{
    build_batch_plan, sort_opaque, sort_translucent, BatchPlan, DrawEntry,
};
use mw_graphics::voxel::INITIAL_DRAWN_CAP;
use std::time::Instant;

fn make_scene(count: usize) -> (Vec<DrawEntry>, Vec<DrawEntry>) {
    // 估算常见地形区块密度：约 256 个区块占 1 页不透明缓冲；稀疏半透明全入独立单页。
    let opaque_pages = (count / 256).max(1) as u32;
    let mut opaque = Vec::with_capacity(count);
    let mut translucent = Vec::with_capacity(count / 4);
    for i in 0..count {
        let key = [
            (i % 128) as i32 - 64,
            ((i / 16384) % 4) as i32,
            (i / 128) as i32,
        ];
        let dist_sq = ((key[0] * key[0] + key[1] * key[1] + key[2] * key[2]) * 256) as f32;
        opaque.push(DrawEntry {
            key,
            page: (i as u32) % opaque_pages,
            dist_sq,
            first_index: (i as u32) * 3000,
            index_count: 3000,
            base_vertex: (i as u32) * 2000,
            slot: i as u32,
        });
        if i.is_multiple_of(4) {
            translucent.push(DrawEntry {
                key,
                page: 0,
                dist_sq,
                first_index: ((i / 4) as u32) * 600,
                index_count: 600,
                base_vertex: ((i / 4) as u32) * 400,
                slot: i as u32,
            });
        }
    }
    (opaque, translucent)
}

fn bench_tier(count: usize) {
    let rounds = 20;
    let (base_o, base_t) = make_scene(count);
    let pages = (count / 256).max(1) + usize::from(!base_t.is_empty());

    // 旧路径模拟：距相机排序 + 初始容量截断 + 逐条绘制。
    let t0 = Instant::now();
    let mut old_drawn = 0;
    let mut old_draws = 0;
    for _ in 0..rounds {
        let mut o = base_o.clone();
        o.sort_by(|a, b| {
            a.dist_sq
                .total_cmp(&b.dist_sq)
                .then_with(|| a.key.cmp(&b.key))
        });
        o.truncate(INITIAL_DRAWN_CAP);
        old_drawn = o.len();
        old_draws = o.len()
            + base_t
                .iter()
                .filter(|e| (e.slot as usize) < INITIAL_DRAWN_CAP)
                .count();
    }
    let old_ms = t0.elapsed().as_secs_f64() * 1000.0 / rounds as f64;

    // 新路径：取消截断 + 不透明按 (页, 近到远) + 独立半透明池严格远到近 + 生成间接计划。
    let t1 = Instant::now();
    let mut op_plan = BatchPlan::default();
    let mut tr_plan = BatchPlan::default();
    for _ in 0..rounds {
        let mut o = base_o.clone();
        let mut t = base_t.clone();
        sort_opaque(&mut o);
        build_batch_plan(&o, &mut op_plan);
        sort_translucent(&mut t);
        build_batch_plan(&t, &mut tr_plan);
    }
    let new_ms = t1.elapsed().as_secs_f64() * 1000.0 / rounds as f64;
    let mdi_draws = op_plan.draw_calls(true) + tr_plan.draw_calls(true);
    let direct_draws = op_plan.draw_calls(false) + tr_plan.draw_calls(false);
    let truncated = count.saturating_sub(old_drawn);
    println!(
        "| {count:>5} | {pages:>4} | {old_ms:>6.2} ms | {truncated:>5} | {old_draws:>6} | {new_ms:>6.2} ms | 0 | {mdi_draws:>4} | {direct_draws:>6} |"
    );
}

fn main() {
    println!("| 可见区块 | 页数 | 旧准备耗时 | 旧截断 | 旧 DrawCall | 新准备耗时 | 新截断 | MDI DrawCall | 逐条回退 DrawCall |");
    println!("|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    for count in [1000, 4000, 8000, 16000] {
        bench_tier(count);
    }
}
