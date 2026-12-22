/// 云飘的快慢在云的着色器和运动通道各写了一份。
#[test]
fn clouds_drift_as_in_the_cloud_shader() {
    let speeds = |source: &str, time: &str| -> Vec<String> {
        let line = source.lines().find(|l| l.starts_with("fn cloud_drift("));
        let (_, body) = line.expect("有 cloud_drift").split_once("return").unwrap();
        body.split(&format!("{time} * "))
            .skip(1)
            .map(|p| p.chars().take(3).collect())
            .collect()
    };
    let motion = speeds(include_str!("../motion.wgsl"), "t");
    assert_eq!(motion, ["1.6", "0.5"]);
    assert_eq!(
        motion,
        speeds(include_str!("../voxel/shaders/clouds.wgsl"), "g.eye_time.w")
    );
}

/// 摆动的算式在主着色器和运动通道各有一份，差一点运动信息就错。
#[test]
fn plants_and_water_move_as_in_the_main_shader() {
    let body = |source: &str| -> Vec<String> {
        source
            .lines()
            .map(|l| l.trim().to_owned())
            .filter(|l| l.contains("n(t *") || l.contains("s(t *"))
            .collect()
    };
    let motion = body(include_str!("../motion.wgsl"));
    assert_eq!(motion.len(), 3);
    assert_eq!(motion, body(include_str!("../voxel/shaders/surface.wgsl")));
}
