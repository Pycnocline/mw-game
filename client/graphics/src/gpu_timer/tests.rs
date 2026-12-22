use super::parts::{read, PassCounts};

#[test]
fn time_between_marks_goes_to_the_later_name_and_repeats_merge() {
    // 时间戳：0、10、30、35、60，每格 100 微秒。
    let stamps = [0, 10, 30, 35, 60].map(|t| t * 100_000);
    let r = read(&["a", "b", "a", "end"], &[], &stamps, &[], 1., true);
    let got: Vec<_> = r
        .passes
        .iter()
        .map(|p| (p.name, (p.ms * 10.).round()))
        .collect();
    assert_eq!(got, [("a", 15.), ("b", 20.), ("end", 25.)]);
    let sum: f32 = r.passes.iter().map(|p| p.ms).sum();
    assert!((r.total_ms - sum).abs() < 1e-3, "各步加起来等于整帧");
}

#[test]
fn counters_add_up_per_step_and_uncounted_steps_say_so() {
    let stamps = [0, 1, 2, 3];
    // 第 0 步有两段统计，第 2 步一段。
    let counts = [1, 2, 3, 10, 20, 30, 7, 8, 9];
    let r = read(
        &["shadow", "sky", "hud"],
        &[0, 0, 2],
        &stamps,
        &counts,
        1.,
        true,
    );
    let c = |vertices, triangles, pixels| {
        Some(PassCounts {
            vertices,
            triangles,
            pixels,
        })
    };
    let got: Vec<_> = r.passes.iter().map(|p| p.counts).collect();
    assert_eq!(got, [c(11, 22, 33), None, c(7, 8, 9)]);
}

#[test]
fn clock_going_backwards_is_zero_and_no_parts_means_total_only() {
    let r = read(&["a", "b"], &[], &[50, 20, 90], &[], 1.0e6, true);
    assert_eq!(r.passes[0].ms, 0.);
    let r = read(&["end"], &[], &[0, 4], &[], 1.0e6, false);
    assert_eq!((r.total_ms, r.passes.len()), (4., 0));
}
