//! 展示世界载入指定视距后，区块方块数据与光照的常驻内存，并给出内容摘要供前后对照。
//! cargo run --release --locked -p mw-showcase --example chunk_memory -- --world DIR/world
//! 存档先复制到临时目录再打开，原档不会被改动。

use glam::{IVec3, Vec3};
use mw_play::{PackConfig, VoxelGame, WorldProfile};
use mw_player::FrameInput;
use mw_scene::voxel::models::Models;
use mw_showcase::ctx;
use mw_stream::StreamConfig;
use mw_world::BlockPos;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// 厂区中部，与 `mega_probe` 同一机位。
const CAMERA: Vec3 = Vec3::new(867., 65., 376.);

struct Options {
    world: PathBuf,
    horizontal: i32,
    vertical: i32,
}

fn parse() -> Result<Options, String> {
    let mut o = Options {
        world: PathBuf::new(),
        horizontal: 17,
        vertical: 4,
    };
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let value = args.next().ok_or_else(|| format!("{flag} 缺少参数"))?;
        let number = || value.parse().map_err(|_| format!("{flag} 需要整数"));
        match flag.as_str() {
            "--world" => o.world = value.into(),
            "--radius-h" => o.horizontal = number()?,
            "--radius-v" => o.vertical = number()?,
            _ => return Err(format!("未知选项 {flag}")),
        }
    }
    if !o.world.join("world.txt").is_file() {
        return Err("--world 需要指定展示存档目录（含 world.txt）".into());
    }
    if !(1..=32).contains(&o.horizontal) || !(1..=12).contains(&o.vertical) {
        return Err("radius-h 1..32，radius-v 1..12".into());
    }
    Ok(o)
}

/// 复制存档根目录下的文件。退出时游戏会写盘，不能指向原档。
fn copy(src: &Path) -> std::io::Result<PathBuf> {
    let dst = std::env::temp_dir().join(format!("mw-chunk-memory-{}", std::process::id()));
    std::fs::create_dir(&dst)?;
    for entry in std::fs::read_dir(src)? {
        let e = entry?;
        if e.file_type()?.is_file() {
            std::fs::copy(e.path(), dst.join(e.file_name()))?;
        }
    }
    Ok(dst)
}

/// 机位四周（半径 6 个区块，全部加载高度）逐格方块与光照的摘要，与内存表示无关。
fn digest(game: &VoxelGame, vertical: i32) -> (u64, u64) {
    let fnv = |h: &mut u64, v: u64| *h = (*h ^ v).wrapping_mul(0x0100_0000_01b3);
    let (mut blocks, mut light) = (0xcbf2_9ce4_8422_2325u64, 0xcbf2_9ce4_8422_2325u64);
    let c = CAMERA.as_ivec3();
    let (rh, rv) = (6 * 16, vertical * 16);
    for y in c.y - rv..c.y + rv {
        for z in c.z - rh..c.z + rh {
            for x in c.x - rh..c.x + rh {
                let id = game
                    .block(BlockPos::new(x, y, z))
                    .map_or(u64::MAX, |b| u64::from(b.0));
                fnv(&mut blocks, id);
                let l = game.light_at(IVec3::new(x, y, z));
                fnv(
                    &mut light,
                    l.map_or(u64::MAX, |l| u64::from(l.sky) << 8 | u64::from(l.block)),
                );
            }
        }
    }
    (blocks, light)
}

fn load(dir: &Path, o: &Options) -> Result<(), String> {
    let stream = StreamConfig {
        radius_h: o.horizontal,
        radius_v: o.vertical,
        threads: 3,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_with_packs(
        &Models::default(),
        Some(dir.to_path_buf()),
        1,
        stream,
        WorldProfile::stable(),
        PackConfig::default(),
    )?;
    game.set_manual_autosave(true);
    ctx::revive(&mut game);
    ctx::hover(&mut game);
    game.teleport(CAMERA);
    let start = Instant::now();
    let mut quiet = 0;
    // 步长为 0，只推进加载，不推进模拟，前后两次运行的内容才可比。
    while quiet < 3 {
        game.frame(&FrameInput::default(), 0.);
        let settled = game.stream_is_idle() && !game.teleporting();
        quiet = if settled { quiet + 1 } else { 0 };
        if start.elapsed() > Duration::from_secs(600) {
            return Err("等待区块加载超时".into());
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    let m = game.chunk_memory();
    let per = |total: usize| total as f64 / m.chunks.max(1) as f64;
    println!(
        "radius_h={} radius_v={} chunks={} load_ms={}",
        o.horizontal,
        o.vertical,
        m.chunks,
        start.elapsed().as_millis()
    );
    println!(
        "blocks: counted={} per_chunk={:.0}",
        m.block_bytes,
        per(m.block_bytes)
    );
    println!(
        "light: counted={} per_chunk={:.0}",
        m.light_bytes,
        per(m.light_bytes)
    );
    let (blocks, light) = digest(&game, o.vertical);
    println!("digest: blocks={blocks:016x} light={light:016x}");
    Ok(())
}

fn main() -> Result<(), String> {
    let o = parse()?;
    let dir = copy(&o.world).map_err(|e| e.to_string())?;
    let result = load(&dir, &o);
    std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    result
}
