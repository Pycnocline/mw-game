//! 弱网实测：账号开服的真实服务端与真实客户端会话，中间夹 `mw_network::netsim`。
//! 默认忽略，手动跑：
//! `WEAK_RTT=200 WEAK_LOSS=0.01 WEAK_UP=30 cargo test --release -p mw-net --test weak_line -- --ignored --nocapture`
//!
//! 主线程按桌面端流式加载的方式索取区块：每轮把视距内还没到的区块由近到远全部要一遍。
#[allow(dead_code)] // 与其他弱网测试共用，各用其中一部分
mod weak_yard;

use mw_net::{PlayerPose, SessionCmd, SessionEvent, SessionState};
use mw_network::netsim;
use mw_world::{BlockPos, BlockRegistry, ChunkPos, ChunkSource};
use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};
use weak_yard::{env, join, percentile, Yard};

#[test]
#[ignore = "手动弱网测量"]
fn weak_line() {
    let line = netsim::Line {
        rtt_ms: env("WEAK_RTT", 200),
        loss: env("WEAK_LOSS", 0.01),
        server_up_mbps: env("WEAK_UP", 30.0),
        client_up_mbps: env("WEAK_UP", 30.0),
    };
    let radius: i32 = env("WEAK_VIEW", 12);
    let secs: u64 = env("WEAK_SECS", 60);
    let yard = Yard::open(line);
    let (reg, proxy, pin) = (yard.reg.clone(), &yard.proxy, yard.pin.clone());
    println!("== {line:?} 视距 {radius}，观察 {secs} 秒");

    let other = join(proxy.addr, &pin, "other", reg.clone());
    let start = Instant::now();
    let me = join(proxy.addr, &pin, "me", reg.clone());
    let joined = start.elapsed();
    let start = Instant::now();

    let mut shown = 0;
    let mut feet: Option<[f32; 3]> = None;
    let mut wanted: Vec<ChunkPos> = Vec::new();
    let mut loaded = BTreeSet::new();
    let (mut t_first, mut t_stand, mut t_near, mut t_full) = (None, None, None, None);
    let mut marks = Vec::new();
    let mut next_mark = 10;
    let (mut asked, mut synced, mut acted, mut stepped) = (start, start, start, start);
    let mut pending = Vec::new();
    let (mut acks, mut failed) = (Vec::new(), 0);
    let mut targets: Vec<[i32; 3]> = Vec::new();
    let mut other_x = 0.0f32;
    let mut sent_step: Option<(Instant, f32)> = None;
    let (mut seen_steps, mut gaps, mut last_presence) = (Vec::new(), Vec::new(), None);

    while start.elapsed() < Duration::from_secs(secs) {
        for event in me.session.poll_events() {
            match event {
                SessionEvent::StateChanged(SessionState::Connected { rtt_ms, .. }) => {
                    shown = rtt_ms
                }
                SessionEvent::Spawn { feet: at } => {
                    feet = Some(at);
                    let c = BlockPos::new(
                        at[0].floor() as i32,
                        at[1].floor() as i32,
                        at[2].floor() as i32,
                    )
                    .chunk();
                    let mut offsets = Vec::new();
                    for dx in -radius..=radius {
                        for dz in -radius..=radius {
                            for dy in -6..=6 {
                                if dx * dx + dz * dz <= radius * radius {
                                    offsets.push([dx, dy, dz]);
                                }
                            }
                        }
                    }
                    offsets.sort_by_key(|[x, y, z]| x * x + y * y + z * z);
                    wanted = offsets
                        .into_iter()
                        .map(|[x, y, z]| ChunkPos::new(c.x + x, c.y + y, c.z + z))
                        .collect();
                }
                SessionEvent::ChunkUpdated { pos, chunk, .. } => {
                    if let Some(at) = feet {
                        // 记下脚下一层附近确实有方块的格子，挖它们。
                        let [fx, fy, fz] = at.map(|v| v.floor() as i32);
                        for (dx, dz, dy) in (-3..=3).flat_map(|x| {
                            (-3..=3).flat_map(move |z| (-3..0).map(move |y| (x, z, y)))
                        }) {
                            let p = BlockPos::new(fx + dx, fy + dy, fz + dz);
                            if p.chunk() == pos
                                && (dx, dz) != (0, 0)
                                && reg.is_solid(chunk.get(p.local()))
                                && !targets.contains(&[p.x, p.y, p.z])
                            {
                                targets.push([p.x, p.y, p.z]);
                            }
                        }
                    }
                    loaded.insert(pos);
                    t_first.get_or_insert(start.elapsed());
                }
                SessionEvent::CommandAck { prediction, .. } => {
                    if let Some(i) = pending.iter().position(|(id, _)| *id == prediction) {
                        let (_, at): (_, Instant) = pending.swap_remove(i);
                        acks.push(at.elapsed().as_millis());
                    }
                }
                SessionEvent::CommandErr {
                    prediction, error, ..
                } => {
                    eprintln!("挖掘失败：{error}");
                    pending.retain(|(id, _)| *id != prediction);
                    failed += 1;
                }
                SessionEvent::Presence {
                    players, received, ..
                } => {
                    if let Some(before) = last_presence.replace(received) {
                        gaps.push(received.duration_since(before).as_millis());
                    }
                    if let Some((at, x)) = sent_step {
                        if players.iter().any(|p| (p.pose.feet[0] - x).abs() < 0.01) {
                            seen_steps.push(at.elapsed().as_millis());
                            sent_step = None;
                        }
                    }
                }
                _ => {}
            }
        }
        let others = other.session.poll_events();
        let other_feet = others.iter().find_map(|e| match e {
            SessionEvent::Spawn { feet } => Some(*feet),
            _ => None,
        });
        if let Some(at) = other_feet {
            other_x = at[0];
        }

        if let Some(at) = feet {
            me.session.set_pose(Some(PlayerPose {
                feet: at,
                ..Default::default()
            }));
            let c = wanted[0];
            let has = |r: i32| {
                wanted
                    .iter()
                    .filter(|p| {
                        (p.x - c.x).abs() <= r
                            && (p.z - c.z).abs() <= r
                            && (p.y - c.y).abs() <= r.min(1)
                    })
                    .all(|p| loaded.contains(p))
            };
            let under = [c, ChunkPos::new(c.x, c.y - 1, c.z)];
            if t_stand.is_none() && under.iter().all(|p| loaded.contains(p)) {
                t_stand = Some(start.elapsed());
            }
            if t_near.is_none() && has(2) {
                t_near = Some(start.elapsed());
            }
            if t_full.is_none() && loaded.len() >= wanted.len() {
                t_full = Some(start.elapsed());
            }
            if asked.elapsed() >= Duration::from_millis(100) {
                asked = Instant::now();
                for &p in wanted.iter().filter(|p| !loaded.contains(*p)) {
                    let _ = me.source.try_generate(p);
                }
            }
            if synced.elapsed() >= Duration::from_millis(200) {
                synced = Instant::now();
                me.session
                    .set_loaded_chunks(loaded.iter().copied().collect());
            }
            if acted.elapsed() >= Duration::from_secs(2) && start.elapsed() > Duration::from_secs(5)
            {
                acted = Instant::now();
                if let Some(pos) = targets.pop() {
                    if let Some(id) = me.session.send(SessionCmd::BreakBlock { pos }) {
                        pending.push((id, Instant::now()));
                    }
                }
            }
            if stepped.elapsed() >= Duration::from_millis(500) && sent_step.is_none() {
                stepped = Instant::now();
                other_x += if other_x > 0.5 { -0.2 } else { 0.2 };
                sent_step = Some((Instant::now(), other_x));
            }
            other.session.set_pose(Some(PlayerPose {
                feet: [other_x, at[1], at[2]],
                ..Default::default()
            }));
        }
        if start.elapsed().as_secs() >= next_mark {
            marks.push((next_mark, loaded.len()));
            next_mark += 10;
        }
        if t_full.is_some() && start.elapsed() > Duration::from_secs(20) {
            break;
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    let secs_of = |t: Option<Duration>| {
        t.map_or("未到".to_owned(), |t| {
            format!("{:.1} 秒", t.as_secs_f64())
        })
    };
    let elapsed = start.elapsed().as_secs_f64();
    println!(
        "登录用时 {:.2} 秒；界面显示延迟 {shown} ms",
        joined.as_secs_f64()
    );
    println!(
        "第一个区块 {}，脚下 {}，周围 5x5 {}，铺满 {}",
        secs_of(t_first),
        secs_of(t_stand),
        secs_of(t_near),
        secs_of(t_full)
    );
    println!(
        "区块 {}/{}（各时刻 {marks:?}），{elapsed:.0} 秒内线路下行 {:.1} MB",
        loaded.len(),
        wanted.len(),
        proxy.server_bytes() as f64 / 1e6
    );
    if let Some(traffic) = me.session.traffic() {
        println!("收发统计：{:?}", traffic.take());
    }
    println!(
        "挖方块到回执：{}，失败 {failed}，还没回 {}",
        percentile(acks),
        pending.len()
    );
    println!("别人迈步到看见：{}", percentile(seen_steps));
    println!("他人位置刷新间隔：{}", percentile(gaps));
}
