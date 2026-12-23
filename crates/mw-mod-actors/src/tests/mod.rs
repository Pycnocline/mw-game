//! 域测试：切分确定性、停放保持、编号、存档兼容、过期修订。

mod codec;
mod far;
mod flow;
mod host_ops;

use crate::*;
use mw_runtime::action::Stage;
pub(crate) use mw_runtime::Domain;
use mw_runtime::{coord, Coord};
use mw_runtime::{ActorSpec, ChunkPos, Reject, Residency};

pub(crate) fn spec(residency: Residency) -> ActorSpec {
    ActorSpec {
        half_width_mm: 350,
        height_mm: 900,
        speed_mm_s: 1_500,
        residency,
    }
}

pub(crate) fn state() -> ActorsState {
    ActorsState::new(
        7,
        &[
            ("base:cow", spec(Residency::Persistent)),
            ("base:moth", spec(Residency::Ephemeral)),
        ],
    )
    .unwrap()
}

pub(crate) fn chunk(x: i32, z: i32) -> ChunkPos {
    ChunkPos {
        x: coord(x),
        y: 0,
        z: coord(z),
    }
}

/// 核对、叠加、经编码往返、提交。
pub(crate) fn run(s: &mut ActorsState, op: Op) -> Result<(), Reject> {
    let intent = Intent::new(op);
    let checked = ActorsDomain::check(&*s, &intent)?;
    let mut stage = ActorsStage::default();
    ActorsDomain::apply(&*s, &mut stage, &checked.plan)?;
    assert!(checked.ledger.0.is_empty());
    let stage = ActorsStage::decode(&stage.encode()).unwrap();
    commit(s, stage);
    Ok(())
}

pub(crate) fn spawn(s: &mut ActorsState, kind: &str, pos: [Coord; 3]) {
    run(
        s,
        Op::Spawn {
            kind: kind.into(),
            pos_mm: pos,
        },
    )
    .unwrap();
}
