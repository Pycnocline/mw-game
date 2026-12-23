//! 单机加载票接线测试：出生区票默认/关闭、临时票仅随游戏时间到期（暂停不耗）、存读档往返。

#[allow(dead_code)]
mod common;
use common::cfg;
use mw_play::{TicketSource, VoxelGame, DEFAULT_SPAWN_LOAD_RADIUS, LOCAL_TICKET_OWNER};
use mw_player::FrameInput;
use mw_world::ChunkPos;
use std::time::{Duration, Instant};

fn wait_loaded(g: &mut VoxelGame, chunk: ChunkPos) -> bool {
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        g.frame(&FrameInput::default(), 1. / 60.);
        if g.is_chunk_loaded(chunk) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    false
}

#[test]
fn spawn_ticket_defaults_and_temp_ticket_round_trips_save() {
    let dir = std::env::temp_dir().join(format!(
        "mw-play-tickets-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&dir);

    let far = ChunkPos::new(24, 2, 24);
    let temp_id = {
        let mut g = VoxelGame::open(Some(dir.clone()), 11, cfg()).unwrap();
        let (used, limit) = g.load_ticket_usage();
        assert_eq!(limit, 256);
        assert_eq!(
            used,
            ((usize::from(DEFAULT_SPAWN_LOAD_RADIUS) * 2 + 1).pow(3)),
            "默认出生区票应覆盖 3x3x3"
        );
        // 设 0 关闭出生区强制加载。
        assert_eq!(g.set_spawn_load_radius(0).unwrap(), None);
        assert_eq!(g.load_ticket_usage().0, 0);

        let now = g.sim_now_ms();
        let t = g
            .add_load_ticket(
                TicketSource::Internal,
                LOCAL_TICKET_OWNER,
                far,
                0,
                0,
                Some(now + 1000),
            )
            .unwrap();
        assert!(wait_loaded(&mut g, far), "远端临时票区块应被加载");
        assert!(!g.is_chunk_meshed(far), "远端临时票区块不应生成网格");

        // 暂停帧（dt=0）不应推进到期。
        let before = g.sim_now_ms();
        for _ in 0..10 {
            g.frame(&FrameInput::default(), 0.0);
        }
        assert_eq!(g.sim_now_ms(), before);
        assert!(!g.query_load_tickets(far).is_empty());

        g.save().unwrap();
        t.id
    };

    // 重载世界后临时票仍在，且之前关闭的出生区票保持关闭（不会重置为 1）。
    {
        let mut g = VoxelGame::open(Some(dir.clone()), 11, cfg()).unwrap();
        assert!(
            g.list_load_tickets()
                .iter()
                .all(|t| t.source != TicketSource::Spawn),
            "关闭的出生区票在重载后不应被重新启用"
        );
        // 指令接口不能移除内部临时票。
        assert!(g.remove_command_ticket(temp_id).is_err());
        let hits = g.query_load_tickets(far);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, temp_id);
        // 推进超过 1000ms 游戏时间。
        for _ in 0..80 {
            g.frame(&FrameInput::default(), 1. / 60.);
        }
        assert!(g.query_load_tickets(far).is_empty(), "到期临时票应自动回收");
    }

    let _ = std::fs::remove_dir_all(&dir);
}
