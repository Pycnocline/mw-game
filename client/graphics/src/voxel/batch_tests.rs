//! `voxel::batch` 单元测试：排序、相邻同页合并与 `first_instance == origins` 下标契约。
use super::batch::DrawIndexedIndirectArgs;
use super::batch::{
    build_batch_plan, sort_opaque, sort_translucent, BatchPlan, DrawEntry, PageRun,
};

fn entry(key: [i32; 3], page: u32, dist_sq: f32, slot: u32) -> DrawEntry {
    DrawEntry {
        key,
        page,
        dist_sq,
        first_index: slot * 36,
        index_count: 36,
        base_vertex: slot * 24,
        slot,
    }
}

#[test]
fn indirect_args_size_matches_spec() {
    assert_eq!(std::mem::size_of::<DrawIndexedIndirectArgs>(), 20);
}

#[test]
fn opaque_sorts_by_page_then_near_to_far() {
    let mut entries = vec![
        entry([2, 0, 0], 1, 50.0, 0),
        entry([0, 0, 0], 0, 90.0, 1),
        entry([1, 0, 0], 0, 10.0, 2),
        entry([3, 0, 0], 1, 20.0, 3),
    ];
    sort_opaque(&mut entries);
    let order: Vec<(u32, u32)> = entries.iter().map(|e| (e.page, e.slot)).collect();
    assert_eq!(order, vec![(0, 2), (0, 1), (1, 3), (1, 0)]);

    let mut plan = BatchPlan::default();
    build_batch_plan(&entries, &mut plan);
    assert_eq!(plan.runs.len(), 2);
    assert_eq!(plan.cmds.len(), 4);
    assert_eq!(plan.draw_calls(true), 2);
    assert_eq!(plan.draw_calls(false), 4);
    assert_eq!(plan.cmds[0].first_instance, 2);
    assert_eq!(plan.cmds[3].first_instance, 0);
}

#[test]
fn translucent_keeps_strict_back_to_front_order() {
    let mut entries = vec![
        entry([0, 0, 0], 0, 10.0, 0),
        entry([1, 0, 0], 1, 50.0, 1),
        entry([2, 0, 0], 0, 100.0, 2),
        entry([3, 0, 0], 0, 30.0, 3),
    ];
    sort_translucent(&mut entries);
    let order: Vec<(u32, u32)> = entries.iter().map(|e| (e.page, e.slot)).collect();
    assert_eq!(order, vec![(0, 2), (1, 1), (0, 3), (0, 0)]);

    let mut plan = BatchPlan::default();
    build_batch_plan(&entries, &mut plan);
    // 跨页不合并重排，保持严格的远到近 Alpha 混合顺序。
    assert_eq!(plan.runs.len(), 3);
    assert_eq!(
        plan.runs[0],
        PageRun {
            page: 0,
            first_cmd: 0,
            cmd_count: 1
        }
    );
    assert_eq!(
        plan.runs[1],
        PageRun {
            page: 1,
            first_cmd: 1,
            cmd_count: 1
        }
    );
    assert_eq!(
        plan.runs[2],
        PageRun {
            page: 0,
            first_cmd: 2,
            cmd_count: 2
        }
    );
}

#[test]
fn translucent_single_page_pool_batches_into_one_run() {
    let mut entries: Vec<DrawEntry> = (0..2000)
        .map(|i| entry([i, 0, 0], 0, (i as f32) * 3.0, i as u32))
        .collect();
    sort_translucent(&mut entries);
    let mut plan = BatchPlan::default();
    build_batch_plan(&entries, &mut plan);
    assert_eq!(plan.runs.len(), 1);
    assert_eq!(plan.draw_calls(true), 1);
    assert_eq!(plan.draw_calls(false), 2000);
    assert_eq!(plan.cmds[0].first_instance, 1999);
    assert_eq!(plan.cmds[1999].first_instance, 0);
}

#[test]
fn first_instance_matches_origin_index_for_opaque_translucent_and_shadow() {
    // 模拟 prepare 与阴影筛选的 slot == origins 下标契约。
    let chunks = [
        ([2, 0, -1], 1u32, 80.0f32),
        ([0, 0, 0], 0u32, 10.0f32),
        ([-1, 0, 3], 2u32, 40.0f32),
    ];
    let origins: Vec<[f32; 4]> = chunks
        .iter()
        .map(|(k, _, _)| {
            [
                (k[0] * 16) as f32,
                (k[1] * 16) as f32,
                (k[2] * 16) as f32,
                0.0,
            ]
        })
        .collect();
    let make = |slot: usize| {
        let (key, page, dist_sq) = chunks[slot];
        entry(key, page, dist_sq, slot as u32)
    };
    let mut opaque: Vec<DrawEntry> = (0..chunks.len()).map(make).collect();
    let mut translucent: Vec<DrawEntry> = (0..chunks.len()).map(make).collect();
    let mut shadow: Vec<DrawEntry> = (0..chunks.len()).map(make).collect();

    let check = |plan: &BatchPlan, label: &str| {
        for cmd in &plan.cmds {
            let idx = cmd.first_instance as usize;
            let expected_key = chunks[idx].0;
            let expected_origin = [
                (expected_key[0] * 16) as f32,
                (expected_key[1] * 16) as f32,
                (expected_key[2] * 16) as f32,
                0.0,
            ];
            assert_eq!(origins[idx], expected_origin, "{label} origin mismatch");
            assert_eq!(cmd.first_index, idx as u32 * 36, "{label} index mismatch");
        }
    };

    sort_opaque(&mut opaque);
    let mut op_plan = BatchPlan::default();
    build_batch_plan(&opaque, &mut op_plan);
    check(&op_plan, "opaque");

    sort_translucent(&mut translucent);
    let mut tr_plan = BatchPlan::default();
    build_batch_plan(&translucent, &mut tr_plan);
    check(&tr_plan, "translucent");

    sort_opaque(&mut shadow);
    let mut sh_plan = BatchPlan::default();
    build_batch_plan(&shadow, &mut sh_plan);
    check(&sh_plan, "shadow");
}
