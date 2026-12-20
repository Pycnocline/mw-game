//! 离开视野与撤权交错时，迟到的旧快照不能让已撤权的生物重现。

use mw_net::{ActorNameTable, PlayerId};
use mw_network::sync::{PartOp, PartitionConfig, PartitionService, WireActorDelta};
use mw_world::ChunkPos;

const TICKET: [u8; 32] = [72; 32];
const PLAYER: PlayerId = PlayerId(12);
const ORIGIN: ChunkPos = ChunkPos::new(0, 0, 0);

fn service(max_chunks: usize) -> (PartitionService, ()) {
    let cfg = PartitionConfig {
        max_chunks,
        ..Default::default()
    };
    let kinds = (0..18).map(|i| format!("base:actor_{i}")).collect();
    let server = PartitionService::new(cfg, kinds, move |ticket| {
        (ticket == &TICKET).then_some((PLAYER, 1))
    })
    .unwrap();
    (server, ())
}

fn local_kinds() -> ActorNameTable {
    ActorNameTable::from_names(vec!["base:actor_3".into(), "base:actor_17".into()]).unwrap()
}

fn spawn(chunk: ChunkPos, id: u64) -> PartOp {
    PartOp::Spawn {
        chunk,
        delta: WireActorDelta::Spawned {
            id,
            kind_slot: 17,
            pos_mm: [chunk.x * 16000, 0, 0],
            vel_mm_s: [0; 3],
            yaw_mdeg: 0,
        },
    }
}

#[test]
fn delayed_snapshot_cannot_restore_revoked_actors_even_after_local_leave() {
    use mw_network::sync::{part_encode_request, PartClient, PartRequest};

    let (service, _) = service(1);
    let query = |req: &PartRequest| {
        let wire = part_encode_request(&TICKET, req.have_table, &req.items);
        service.handle(&TICKET, &wire[36..]).unwrap()
    };
    service.grant(PLAYER, ORIGIN);
    service.publish(&[spawn(ORIGIN, 1)]).unwrap();
    let mut client = PartClient::new(&local_kinds());
    let first = client.request(&[ORIGIN]);
    let delayed = query(&first);
    client.apply(&first, &delayed).unwrap();
    assert_eq!(client.mirror().len(), 1);

    assert!(service.revoke(PLAYER, ORIGIN));
    let next = client.request(&[ORIGIN]);
    let revoked = client.apply(&next, &query(&next)).unwrap();
    assert_eq!(revoked.no_access, [ORIGIN]);
    assert!(client.mirror().is_empty());
    client.leave(ORIGIN);
    client.apply(&first, &delayed).unwrap();
    assert!(client.mirror().is_empty());

    service.grant(PLAYER, ORIGIN);
    let fresh = client.request(&[ORIGIN]);
    client.apply(&fresh, &query(&fresh)).unwrap();
    assert_eq!(client.mirror().len(), 1);
}
