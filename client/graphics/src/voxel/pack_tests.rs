use super::pack::*;

#[test]
fn builtin_declares_every_entry_point() {
    assert!(has_entry_points(BUILTIN, Tier::Baseline));
    assert!(has_entry_points(BUILTIN_LOW, Tier::Low));
    assert!(has_entry_points(BUILTIN_HIGH, Tier::High));
    assert!(
        !has_entry_points(BUILTIN, Tier::High),
        "no shadow pass entry"
    );
    assert!(!has_entry_points("fn vs() {}", Tier::Baseline));
}

#[test]
fn missing_or_broken_directory_falls_back() {
    let dir = std::env::temp_dir().join(format!("mw-pack-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = ShaderPack::load(Some(&dir), Tier::High);
    assert_eq!((p.tier, p.origin.as_str()), (Tier::High, "内置高档"));
    std::fs::write(dir.join("voxel.wgsl"), "// no entry points").unwrap();
    assert_eq!(
        ShaderPack::load(Some(&dir), Tier::Baseline).origin,
        "内置基础档"
    );
}

#[test]
fn high_tier_is_used_only_when_requested_and_present() {
    let dir = std::env::temp_dir().join(format!("mw-pack-hi-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("voxel.wgsl"), BUILTIN).unwrap();
    std::fs::write(
        dir.join("voxel_high.wgsl"),
        format!("// high\n{BUILTIN_HIGH}"),
    )
    .unwrap();
    assert_eq!(
        ShaderPack::load(Some(&dir), Tier::Baseline).tier,
        Tier::Baseline
    );
    let hi = ShaderPack::load(Some(&dir), Tier::High);
    assert_eq!(hi.tier, Tier::High);
    assert!(hi.source.starts_with("// high"));
    assert_eq!(hi.caps(), Caps::default(), "自带的高档着色器不走内置通道");
    assert_eq!(ShaderPack::builtin_high().caps(), Caps::HIGH);
}
