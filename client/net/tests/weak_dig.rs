//! 弱网下挖、放一格要等多久。手动跑：
//! `WEAK_RTT=200 cargo test --release -p mw-net --test weak_dig -- --ignored --nocapture`
//!
//! 只挑露在外面、够得着的方块，先隔开单挖，再快速连挖（排队的情形）。
//! `WEAK_VIEW` 调大可以边下载边挖；`WEAK_LOCAL=1` 改走进程内会话，线路参数不起作用。
mod weak_yard;

use mw_net::{PlayerPose, SessionCmd, SessionEvent};
use mw_network::netsim;
use mw_world::{BlockPos, BlockRegistry, ChunkPos, ChunkSource};
use std::{
    collections::{BTreeMap, BTreeSet},
    time::{Duration, Instant},
};
use weak_yard::{env, join, percentile, Yard};

const SINGLE: usize = 6;
const BURST: usize = 8;

#[test]
#[ignore = "手动弱网测量"]
fn weak_dig() {
    let line = netsim::Line {
        rtt_ms: env("WEAK_RTT", 200),
        loss: env("WEAK_LOSS", 0.01),
        server_up_mbps: env("WEAK_UP", 30.0),
        client_up_mbps: env("WEAK_UP", 30.0),
    };
    let radius: i32 = env("WEAK_VIEW", 2);
    let yard = Yard::open(line);
    let (reg, pin) = (yard.reg.clone(), yard.pin.clone());
    let local = env("WEAK_LOCAL", 0) == 1;
    let me = if local {
        yard.join_local("me")
    } else {
        join(yard.proxy.addr, &pin, "me", reg.clone())
    };
    let start = Instant::now();

    let mut feet = None;
    let mut chunks = BTreeMap::new();
    let mut asked = start;
    let mut synced = start;
    let mut acted = start;
    let mut targets = Vec::new();
    let mut sent = BTreeMap::new();
    let (mut count, mut single, mut burst) = (0, Vec::new(), Vec::new());
    let mut errors = Vec::new();
    while start.elapsed() < Duration::from_secs(90) && (count < SINGLE + BURST || !sent.is_empty())
    {
        for event in me.session.poll_events() {
            match event {
                SessionEvent::Spawn { feet: at } => feet = Some(at),
                SessionEvent::ChunkUpdated { pos, chunk, .. } => {
                    chunks.insert(pos, chunk);
                }
                SessionEvent::CommandAck { prediction, .. } => {
                    if let Some((n, at)) = sent.remove(&prediction.0) {
                        let (at, n): (Instant, usize) = (at, n);
                        let ms = at.elapsed().as_millis();
                        if n < SINGLE { &mut single } else { &mut burst }.push(ms);
                    }
                }
                SessionEvent::CommandErr {
                    prediction, error, ..
                } => {
                    sent.remove(&prediction.0);
                    errors.push(error);
                }
                _ => {}
            }
        }
        std::thread::sleep(Duration::from_millis(5));
        let Some(at) = feet else { continue };
        me.session.set_pose(Some(PlayerPose {
            feet: at,
            ..Default::default()
        }));
        let [fx, fy, fz] = at.map(|v: f32| v.floor() as i32);
        let center = BlockPos::new(fx, fy, fz).chunk();
        if asked.elapsed() >= Duration::from_millis(100) {
            asked = Instant::now();
            for dx in -radius..=radius {
                for dz in -radius..=radius {
                    for dy in -2..=2 {
                        let p = ChunkPos::new(center.x + dx, center.y + dy, center.z + dz);
                        if !chunks.contains_key(&p) {
                            let _ = me.source.try_generate(p);
                        }
                    }
                }
            }
        }
        if synced.elapsed() >= Duration::from_millis(200) {
            synced = Instant::now();
            me.session
                .set_loaded_chunks(chunks.keys().copied().collect());
        }
        // 进服稳定下来再开始；前几下隔开，后面连着挖。
        let gap = if count < SINGLE { 2000 } else { 150 };
        if start.elapsed() < Duration::from_secs(6) || acted.elapsed() < Duration::from_millis(gap)
        {
            continue;
        }
        if count == SINGLE && !sent.is_empty() {
            continue;
        }
        if targets.is_empty() && count == 0 {
            let solid = |p: BlockPos| {
                chunks.get(&p.chunk()).is_some_and(|c| {
                    let id = c.get(p.local());
                    reg.is_solid(id) && !reg.is_liquid(id)
                })
            };
            let mut seen = BTreeSet::new();
            for dx in -3..=3 {
                for dz in -3..=3 {
                    // 每列取最高的那块，上面是空的。
                    let top = (fy - 3..=fy + 1)
                        .rev()
                        .find(|&y| solid(BlockPos::new(fx + dx, y, fz + dz)));
                    if let Some(y) = top.filter(|_| (dx, dz) != (0, 0)) {
                        seen.insert((dx * dx + dz * dz, [fx + dx, y, fz + dz]));
                    }
                }
            }
            targets = seen.into_iter().rev().map(|(_, p)| p).collect();
        }
        if count < SINGLE + BURST {
            if let Some(pos) = targets.pop() {
                acted = Instant::now();
                if let Some(id) = me.session.send(SessionCmd::BreakBlock { pos }) {
                    sent.insert(id.0, (count, acted));
                    count += 1;
                }
            }
        }
    }
    println!("== 进程内 {local} {line:?} 视距 {radius}，发出 {count} 下");
    println!("单挖到确认：{}", percentile(single));
    println!("连挖（每 150 毫秒一下）到确认：{}", percentile(burst));
    println!("失败 {}，没回 {}：{errors:?}", errors.len(), sent.len());
}
