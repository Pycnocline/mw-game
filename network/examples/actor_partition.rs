//! 加密回环的一次固定版本快照和随后 200 次单实体移动。
//! cargo run --release --locked --example actor_partition -- tcp
//! 每次选一个传输。客户端使用独立的子进程，Linux 报告服务端峰值驻留内存。
use anyhow::{bail, Result};
use mw_network::{
    identity::Identity,
    sync::{sync_partition_with, PartClient, PartOp, PartitionService},
    trust::Trust,
    Mode, Server, Session,
};
use mw_runtime::NameTable;
use mw_session::PlayerId;
use mw_wire::WireActorDelta as Delta;
use mw_world::ChunkPos;
use std::{
    io::{self, BufRead, BufReader, Write},
    process::{Command, Stdio},
    sync::Arc,
    time::Instant,
};

#[tokio::main(flavor = "multi_thread", worker_threads = 1)]
async fn main() -> Result<()> {
    let mode = match std::env::args().nth(1).as_deref() {
        Some("tcp") => Mode::Tcp,
        Some("quic") => Mode::Quic,
        _ => bail!("expected tcp or quic"),
    };
    let names = NameTable::from_names(vec!["base:wanderer".into()]).unwrap();
    let chunk = ChunkPos::new(0, 0, 0);
    if let (Some(addr), Some(pin)) = (std::env::args().nth(2), std::env::args().nth(3)) {
        let session = Session::new(addr.parse()?, Trust::Pinned(pin));
        return measure(mode, session, &names, chunk).await;
    }
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(home.path())?;
    let server = Server::bind("127.0.0.1:0".parse()?, mode, &id).await?;
    let addr = server.local_addr();
    let s = Arc::new(PartitionService::new(
        Default::default(),
        names.names().to_vec(),
        |t| (*t == [3; 32]).then_some((PlayerId(3), 1)),
    )?);
    s.grant(PlayerId(3), chunk);
    let res = s
        .publish(
            &(1..=112_400)
                .map(|id| PartOp::Spawn {
                    chunk,
                    delta: Delta::Spawned {
                        id,
                        kind_slot: 0,
                        pos_mm: [0; 3],
                        vel_mm_s: [0; 3],
                        yaw_mdeg: 0,
                    },
                })
                .collect::<Vec<_>>(),
        )
        .unwrap();
    tokio::spawn(server.with_partition(s.clone()).run());
    // 主线程处理子进程控制管道，运行时的工作线程负责网络。每次请求前先确认移动已发布。
    let mut child = Command::new(std::env::current_exe()?)
        .arg(std::env::args().nth(1).unwrap())
        .arg(addr.to_string())
        .arg(id.fingerprint())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut ready = child.stdin.take().unwrap();
    let mut staged = 0;
    for line in BufReader::new(child.stdout.take().unwrap()).lines() {
        let x: i32 = line?.parse()?;
        staged = staged.max(s.staged().0);
        if x != 0 {
            s.publish(&[PartOp::Move {
                chunk,
                res,
                delta: Delta::Moved {
                    id: 1,
                    pos_mm: [x, 0, 0],
                    vel_mm_s: [0; 3],
                    yaw_mdeg: 0,
                },
            }]);
        }
        writeln!(ready, "ready")?;
    }
    anyhow::ensure!(child.wait()?.success(), "client failed");
    println!("{mode:?} staged_peak={staged} stats={:?}", s.stats());
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        if let Some(hwm) = status.lines().find(|line| line.starts_with("VmHWM:")) {
            println!("server {hwm}");
        }
    }
    Ok(())
}

async fn measure(mode: Mode, session: Session, names: &NameTable, chunk: ChunkPos) -> Result<()> {
    let mut client = PartClient::new(names);
    let mut snapshots = Vec::new();
    let mut deltas = Vec::new();
    let mut input = io::stdin().lock().lines();
    for x in 0..=300 {
        println!("{x}");
        anyhow::ensure!(
            input.next().transpose()?.as_deref() == Some("ready"),
            "server stopped"
        );
        let installed = client.mirror().synced(chunk).is_some();
        let start = Instant::now();
        let (_, status) =
            sync_partition_with(&session, mode, [3; 32], &mut client, &[chunk]).await?;
        let us = start.elapsed().as_micros();
        if installed {
            assert_eq!(status.current, [chunk]);
            assert_eq!(client.mirror().get(1).unwrap().pose.pos_mm[0], x);
            deltas.push(us);
            if deltas.len() == 200 {
                break;
            }
        } else {
            snapshots.push(us);
        }
    }
    assert_eq!(deltas.len(), 200);
    deltas.sort_unstable();
    eprintln!(
        "{mode:?} pages_us={snapshots:?} deltas_us p50={} p95={} p99={}",
        deltas[99], deltas[189], deltas[197]
    );
    Ok(())
}
