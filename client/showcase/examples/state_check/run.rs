//! 载入一份存档副本，按给定步长推进，在约定的时刻取各系统的状态。

use mw_play::{PackConfig, VoxelGame, WorldProfile};
use mw_player::FrameInput;
use mw_runtime::ThreadBudget;
use mw_scene::voxel::{models::Models, parts_spec::Templates};
use mw_showcase::ctx;
use mw_stream::StreamConfig;
use mw_trace_model::states::Track;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use std::{fs, thread};

/// 连续这么多帧状态都不变，才算稳定。
const SETTLE_FRAMES: usize = 100;

/// 每秒帧数和工业线程数。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pace {
    pub fps: u64,
    pub threads: usize,
}

/// 从开跑算起，取状态的时刻：`from` 到 `to`，每隔 `every` 毫秒，两端都取。
#[derive(Clone, Copy)]
pub struct Window {
    pub from: u64,
    pub to: u64,
    pub every: u64,
}

#[derive(Debug)]
pub struct Options {
    pub world: PathBuf,
    pub seconds: u64,
    pub radius: i32,
    pub a: Pace,
    pub b: Pace,
    /// 结果另存到这里，给调试器窗口看。
    pub out: Option<PathBuf>,
}

impl Options {
    pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut o = Self {
            world: PathBuf::new(),
            seconds: 60,
            radius: 6,
            a: Pace {
                fps: 20,
                threads: 1,
            },
            b: Pace {
                fps: 60,
                threads: 4,
            },
            out: None,
        };
        while let Some(flag) = args.next() {
            let value = args.next().ok_or_else(|| format!("{flag} 缺少参数"))?;
            let bad = || format!("{flag} 的值不对：{value}");
            match flag.as_str() {
                "--world" => o.world = value.into(),
                "--seconds" => o.seconds = value.parse().map_err(|_| bad())?,
                "--radius" => o.radius = value.parse().map_err(|_| bad())?,
                "--out" => o.out = Some(value.into()),
                "--a" => o.a = pace(&value).ok_or_else(bad)?,
                "--b" => o.b = pace(&value).ok_or_else(bad)?,
                _ => return Err(format!("未知选项 {flag}")),
            }
        }
        if !o.world.join("world.txt").is_file() {
            return Err("--world 需要指定存档目录（里面有 world.txt）".into());
        }
        if !(1..=86_400).contains(&o.seconds) || !(1..=32).contains(&o.radius) {
            return Err("--seconds 为 1 到 86400，--radius 为 1 到 32".into());
        }
        Ok(o)
    }
}

fn pace(text: &str) -> Option<Pace> {
    let (fps, threads) = text.split_once('x')?;
    let p = Pace {
        fps: fps.parse().ok()?,
        threads: threads.parse().ok()?,
    };
    ((1..=1000).contains(&p.fps) && (1..=256).contains(&p.threads)).then_some(p)
}

/// 用完即删的存档副本。
struct Copy(PathBuf);

impl Copy {
    fn new(src: &Path) -> Result<Self, String> {
        let name = format!("mw-state-check-{}", std::process::id());
        let copy = Self(std::env::temp_dir().join(name));
        fs::create_dir(&copy.0).map_err(|e| format!("建不了临时目录：{e}"))?;
        copy_tree(src, &copy.0).map_err(|e| format!("复制存档失败：{e}"))?;
        Ok(copy)
    }
}

impl Drop for Copy {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("临时存档 {} 没有删掉：{e}", self.0.display());
        }
    }
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            fs::create_dir(&target)?;
            copy_tree(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

fn models() -> Result<Models, String> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/packs/default/");
    let read = |f: &str| fs::read_to_string(format!("{dir}{f}")).map_err(|e| e.to_string());
    let parts = Templates::parse(&read("models/templates.json")?).map_err(|e| format!("{e:?}"))?;
    Models::from_pack(&parts, &read("blocks.json")?, &mw_play::conduit_group)
        .map_err(|e| format!("{e:?}"))
}

/// 时间停住，等周围区块都进来，再等各系统把欠下的步数补完：时间不走、状态也不再变，才算准备好。
/// 等多少帧取决于机器快慢，少了这一步，两遍的起点就可能不同。
fn settle(game: &mut VoxelGame) -> Result<(), String> {
    ctx::revive(game);
    ctx::hover(game);
    let start = Instant::now();
    let mut before = BTreeMap::new();
    let mut moving = Vec::new();
    loop {
        let mut quiet = 0;
        while quiet < SETTLE_FRAMES {
            game.frame(&FrameInput::default(), 0.);
            if game.stream_is_idle() && !game.teleporting() {
                quiet += 1;
            } else {
                quiet = 0;
                thread::sleep(Duration::from_millis(1));
            }
            if start.elapsed() > Duration::from_secs(300) {
                let who = if moving.is_empty() {
                    "区块".to_owned()
                } else {
                    moving.join("、")
                };
                return Err(format!("等了 300 秒，存档还没有稳定下来，还在变的是 {who}"));
            }
        }
        let now = game.state_domains()?;
        if now == before {
            return Ok(());
        }
        let changed = now
            .iter()
            .filter(|(name, bytes)| before.get(*name) != Some(*bytes));
        moving = changed.map(|(name, _)| name.clone()).collect();
        before = now;
    }
}

/// 走到 `target` 毫秒所需的时长。向上取一个最小单位，下一步补回，累计不差一毫秒。
fn step(done: &mut Duration, target: u64) -> f32 {
    let delta = Duration::from_millis(target) - *done;
    let mut dt = delta.as_secs_f32();
    if Duration::from_secs_f32(dt) < delta {
        dt = f32::from_bits(dt.to_bits() + 1);
    }
    *done += Duration::from_secs_f32(dt);
    dt
}

/// 下一帧停在哪一毫秒：按帧率走，但不越过下一个取状态的时刻。
fn next(now: u64, pace: Pace, stop: u64) -> u64 {
    let frame = now * pace.fps / 1000 + 1;
    (frame * 1000).div_ceil(pace.fps).min(stop)
}

/// 用 `pace` 跑一遍，返回窗口里每个时刻的状态。
pub fn track(o: &Options, pace: Pace, window: Window) -> Result<Track, String> {
    let copy = Copy::new(&o.world)?;
    let stream = StreamConfig {
        radius_h: o.radius,
        radius_v: 4,
        threads: 2,
        ..Default::default()
    };
    let budget = ThreadBudget {
        sim: pace.threads,
        chunks: stream.threads,
        reserved: 1,
    };
    let mut game = VoxelGame::open_with_packs_and_budget(
        &models()?,
        Some(copy.0.clone()),
        1,
        stream,
        WorldProfile::stable(),
        PackConfig::default(),
        budget,
    )?;
    game.set_manual_autosave(true);
    settle(&mut game)?;
    let start = game.global_time_ms();
    let (mut now, mut done, mut out) = (0, Duration::ZERO, Track::new());
    let mut stop = window.from;
    loop {
        while now < stop {
            now = next(now, pace, stop);
            game.frame(&FrameInput::default(), step(&mut done, now));
        }
        if game.global_time_ms() != start + now {
            return Err(format!("第 {now} 毫秒时，游戏时间和推进的时长对不上"));
        }
        out.push((now, game.state_domains()?));
        if stop >= window.to {
            return Ok(out);
        }
        stop = (stop + window.every).min(window.to);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pace_lands_on_the_same_checkpoints() {
        for fps in [7, 20, 59, 60, 144, 1000] {
            let pace = Pace { fps, threads: 1 };
            let (mut now, mut done, mut replay) = (0, Duration::ZERO, Duration::ZERO);
            for stop in (50..=3000).step_by(50) {
                while now < stop {
                    let to = next(now, pace, stop);
                    assert!(to > now);
                    now = to;
                    replay += Duration::try_from_secs_f32(step(&mut done, now)).unwrap();
                }
                assert_eq!(replay.as_millis(), u128::from(stop));
            }
        }
    }

    #[test]
    fn paces_are_checked() {
        assert_eq!(
            pace("60x4"),
            Some(Pace {
                fps: 60,
                threads: 4
            })
        );
        assert!(["60", "0x1", "60x0", "ax1", "2000x1"]
            .iter()
            .all(|p| pace(p).is_none()));
    }
}
