//! Renders a small generated landscape through the chunk renderer into a PNG.
//! Usage: cargo run -p mw-graphics --example voxel_shot -- out.png [time_of_day] [base|low|high|top] [shader_dir] [--compat]
//! 或 `-- --compare 输出目录 [base|low|high|linear|top]` 比较各种画质设置，见 `compare.rs`。
use glam::Vec3;
use mw_graphics::voxel::{
    pack::{ShaderPack, Tier},
    VoxelRenderer,
};
use mw_graphics::Renderer;
use mw_scene::scene::Frame;

mod compare;
mod measure;
mod world;

fn main() -> Result<(), String> {
    if std::env::args().nth(1).as_deref() == Some("--compare") {
        return compare::run(std::env::args().skip(2));
    }
    let compat = std::env::args().any(|a| a == "--compat");
    let mut args = std::env::args().skip(1).filter(|a| a != "--compat");
    let out = args.next().unwrap_or("voxel.png".into());
    let time: f32 = args.next().and_then(|t| t.parse().ok()).unwrap_or(0.42);
    let tier = match args.next().as_deref() {
        Some("low") => Tier::Low,
        Some("high") => Tier::High,
        Some("top") => Tier::Top,
        _ => Tier::Baseline,
    };
    let dir = args.next().map(std::path::PathBuf::from);
    let mut r = Renderer::offscreen([960, 540], compat)?;
    let pack = ShaderPack::load(dir.as_deref(), tier);
    println!("着色器：{}", r.enable_voxels(&world::tiles(), &pack)?);
    r.time_of_day = time;
    {
        let (v, device): (&mut VoxelRenderer, _) = r.voxels().unwrap();
        v.upload(device, &world::chunks());
        println!("区块 {}", v.chunk_count());
    }
    let eye = Vec3::new(4., 14., -6.);
    let frame = Frame {
        eye: eye.into(),
        forward: (Vec3::new(24., 7., 20.) - eye).normalize(),
        up: Vec3::Y,
        seconds: 1.0,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 0.,
        far: 0.,
    };
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |_| {});
    r.draw(&frame, &ctx, output, Some(std::path::Path::new(&out)))?;
    let report = r.gpu_report();
    let mdi = report
        .details
        .iter()
        .find(|(k, _)| k == "multi_draw_indirect")
        .unwrap();
    let stats = r.voxel_stats().unwrap();
    println!(
        "backend={} mdi={} chunks={} pages={} draws={} shadows={}",
        report.backend,
        mdi.1,
        stats.drawn_chunks,
        stats.arena_pages,
        stats.draw_calls,
        stats.shadow_redraws
    );
    println!("已写入 {out}");
    Ok(())
}
