//! 游戏中换着色器包：区块保留，画面与一开始就用那个包相同，坏包不影响正在用的。
//! 没有能离屏渲染的设备时自动跳过。
use mw_graphics::voxel::pack::{ShaderPack, Tier};
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::vertex::ChunkVertex;
use mw_scene::voxel::{ChunkMesh, MeshPart};

/// 地面加一块悬空的板，高档会在地上投影。
fn ground() -> ChunkMesh {
    let mut opaque = MeshPart::default();
    for (y, from, to) in [(1., 0., 16.), (5., 6., 10.)] {
        let base = opaque.vertices.len() as u32;
        for (x, z) in [(from, from), (from, to), (to, to), (to, from)] {
            opaque.vertices.push(ChunkVertex {
                pos: [x, y, z],
                normal: 2,
                u: 0,
                v: 0,
                tile: 1,
                block_light: 0,
                sky_light: 255,
                ao: 0,
                flags: 0,
            });
        }
        opaque.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    }
    ChunkMesh {
        key: [0; 3],
        revision: 1,
        opaque,
        ..Default::default()
    }
}

fn open(pack: &ShaderPack) -> Option<Renderer> {
    let mut r = Renderer::offscreen([320, 200], false).ok()?;
    r.set_glow(true).expect("后处理");
    r.enable_voxels(&TileSet::placeholder(4), pack)
        .expect("区块");
    r.time_of_day = 0.42;
    let (v, device) = r.voxels().expect("区块");
    v.upload(device, &[ground()]);
    Some(r)
}

fn shot(r: &mut Renderer) -> Vec<u8> {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("mw-switch-{}-{id}.png", std::process::id()));
    let frame = Frame {
        eye: glam::Vec3::new(8., 12., -6.).into(),
        forward: glam::Vec3::new(0., -0.7, 0.8).normalize(),
        up: glam::Vec3::Y,
        seconds: 1.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 70.,
        far: 0.,
    };
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |_| {});
    r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
    let data = std::fs::read(&path).expect("截图");
    let _ = std::fs::remove_file(path);
    data
}

#[test]
fn switching_in_place_matches_starting_with_that_pack() {
    let (base, high) = (ShaderPack::builtin(), ShaderPack::builtin_high());
    let (Some(mut r), Some(mut fresh)) = (open(&base), open(&high)) else {
        return;
    };
    let (want_base, want_high) = (shot(&mut r), shot(&mut fresh));
    assert!(want_base != want_high, "两档画面应当不同");
    for _ in 0..2 {
        r.set_shader_pack(&high).expect("高档");
        assert_eq!(r.voxels().map(|(v, _)| v.tier()), Some(Tier::High));
        assert!(shot(&mut r) == want_high, "换上高档");
        r.set_shader_pack(&base).expect("基础档");
        assert!(shot(&mut r) == want_base, "换回基础档");
    }
}

#[test]
fn a_broken_pack_leaves_the_current_one_running() {
    let Some(mut r) = open(&ShaderPack::builtin()) else {
        return;
    };
    let want = shot(&mut r);
    let mut broken = ShaderPack::builtin_high();
    broken.source = broken.source.replacen("fn shadow_vs", "fn renamed", 1);
    assert!(r.set_shader_pack(&broken).is_err());
    broken.source = "这不是着色器".into();
    assert!(r.set_shader_pack(&broken).is_err());
    assert_eq!(r.voxels().map(|(v, _)| v.tier()), Some(Tier::Baseline));
    assert!(shot(&mut r) == want);
}

/// 最高档的采样数、亮度写法和通道都和别的档不同，来回换要互不影响；光晕开关照常起作用。
#[test]
fn the_top_tier_switches_in_and_out() {
    let (high, top) = (ShaderPack::builtin_high(), ShaderPack::builtin_top());
    let (Some(mut r), Some(mut fresh)) = (open(&high), open(&top)) else {
        return;
    };
    let (want_high, want_top) = (shot(&mut r), shot(&mut fresh));
    for _ in 0..2 {
        r.set_shader_pack(&top).expect("最高档");
        assert_eq!(r.voxels().map(|(v, _)| v.tier()), Some(Tier::Top));
        assert!(shot(&mut r) == want_top, "换上最高档");
        r.set_shader_pack(&high).expect("高档");
        assert!(shot(&mut r) == want_high, "换回高档");
    }
    r.set_shader_pack(&top).expect("最高档");
    r.set_glow(false).expect("关");
    assert!(shot(&mut r) != want_top, "关掉光晕");
    r.set_glow(true).expect("开");
    assert!(shot(&mut r) == want_top, "重开光晕");
}

/// 高档写线性亮度，标准档不会；开局就退回标准档时，输出格式也要跟着退。
#[test]
fn starting_with_a_broken_high_pack_looks_like_the_baseline() {
    let Some(mut fresh) = open(&ShaderPack::builtin()) else {
        return;
    };
    let mut broken = ShaderPack::builtin_high();
    broken.source = "这不是着色器".into();
    let mut r = open(&broken).expect("退回标准档");
    assert_eq!(r.voxels().map(|(v, _)| v.tier()), Some(Tier::Baseline));
    assert!(shot(&mut r) == shot(&mut fresh));
}

/// 来回开关光晕，画面分别与一开始就那样设置时相同；标准档下开关没有影响。
#[test]
fn glow_switches_in_place() {
    let Some(mut r) = open(&ShaderPack::builtin_high()) else {
        return;
    };
    let on = shot(&mut r);
    r.set_glow(false).expect("关");
    let off = shot(&mut r);
    assert!(on != off);
    r.set_glow(true).expect("开");
    assert!(shot(&mut r) == on);
    r.set_shader_pack(&ShaderPack::builtin()).expect("标准档");
    let base = shot(&mut r);
    r.set_glow(false).expect("关");
    assert!(shot(&mut r) == base);
    r.set_shader_pack(&ShaderPack::builtin_high())
        .expect("高档");
    assert!(shot(&mut r) == off);
}

/// 后端编译报 `Internal` 错误时，换包必须返回 `Err` 且保持原档位照常出图，不得 panic。
#[test]
fn backend_internal_compile_error_leaves_previous_pack_running() {
    let Some(mut r) = open(&ShaderPack::builtin_high()) else {
        return;
    };
    if r.gpu_report().backend != "metal" {
        return;
    }
    let want = shot(&mut r);
    let mut broken = ShaderPack::builtin_top();
    // 还原 c116e8380 修复前在 Metal 后端触发 float3x3 * packed_float3 内部编译错误的写法。
    let patched = broken.source.replacen(
        "let texel_own = vec3<f32>(texel.own);\n    let n = turn * ice_waves(texel_own, own_normal, far, c);\n    let texel_dir = refract(normalize(i.near + turn * (texel_own - i.own)), i.normal, INTO_ICE) * turn;",
        "let n = turn * ice_waves(texel.own, own_normal, far, c);\n    let texel_dir = refract(normalize(i.near + turn * (texel.own - i.own)), i.normal, INTO_ICE) * turn;",
        1,
    );
    assert_ne!(patched, broken.source, "应当命中 clear_body.wgsl 对应片段");
    broken.source = patched;
    assert!(
        r.set_shader_pack(&broken).is_err(),
        "Metal 后端管线内部错误必须返回 Err 以便上层降档"
    );
    assert_eq!(r.voxels().map(|(v, _)| v.tier()), Some(Tier::High));
    assert!(shot(&mut r) == want);
}
