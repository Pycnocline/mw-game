//! 在客户端改变任何状态之前校验各类区块负载。
use super::{codec::frame_bytes, msg::*};
use anyhow::{bail, ensure, Result};
use mw_wire::MAX_FRAME;

/// 状态与负载必须自洽，否则整条回复拒绝：
/// `Complete` 配 `Current`/`Frames`/`Restart` 或末页快照，`Partial` 配 `Frames` 或任意快照页，
/// `Deferred` 无负载、`NoAccess` 仅带撤销代次；帧的修订号必须连续、每帧不超过单帧上限；
/// 非末页快照的下一页偏移必须正好接在本页之后。
pub(super) fn check(status: Status, payload: &Option<Payload>) -> Result<()> {
    match (status, payload) {
        (Status::Deferred, None) | (Status::NoAccess, Some(Payload::Revoked { .. })) => Ok(()),
        (Status::Deferred | Status::NoAccess, _) | (_, Some(Payload::Revoked { .. })) => {
            bail!("unexpected actor payload")
        }
        (_, None) => bail!("missing actor payload"),
        (Status::Complete, Some(Payload::Current { .. } | Payload::Restart)) => Ok(()),
        (Status::Partial, Some(Payload::Current { .. } | Payload::Restart)) => {
            bail!("partial status with a terminal payload")
        }
        (_, Some(Payload::Frames { frames, .. })) => {
            ensure!(!frames.is_empty(), "empty actor frames");
            for w in frames.windows(2) {
                ensure!(
                    Some(w[1].0) == w[0].0.checked_add(1),
                    "actor frames are not contiguous"
                );
            }
            for (_, events) in frames {
                ensure!(frame_bytes(events) <= MAX_FRAME, "oversized actor frame");
            }
            Ok(())
        }
        (
            status,
            Some(Payload::Snapshot {
                offset,
                next,
                entities,
                ..
            }),
        ) => {
            if *next == NO_NEXT {
                return Ok(());
            }
            ensure!(
                status == Status::Partial,
                "complete status with more snapshot pages"
            );
            ensure!(
                !entities.is_empty() && Some(*next) == offset.checked_add(entities.len() as u32),
                "bad snapshot page offsets"
            );
            Ok(())
        }
    }
}

/// 当前页可以引用下一页的名称，但不能引用整张权威表之外的槽号。
pub(super) fn kind_slots(chunks: &[ChunkReply], len: u32) -> Result<()> {
    use mw_wire::WireActorDelta as D;
    for chunk in chunks {
        let valid = match &chunk.payload {
            Some(Payload::Snapshot { entities, .. }) => {
                entities.iter().all(|(_, t)| t.kind_slot < len)
            }
            Some(Payload::Frames { frames, .. }) => frames.iter().all(|(_, events)| {
                events.iter().all(
                    |event| !matches!(event.delta, D::Spawned{kind_slot,..} if kind_slot >= len),
                )
            }),
            _ => true,
        };
        ensure!(valid, "unknown actor kind slot");
    }
    Ok(())
}
