//! 驾驶按键（`MWD1`）：司机按固定节奏报上还没确认的按键，不等上一份的回复；回答里有载具走完哪一步时在哪。
//!
//! 与看周围载具的查询分开：那边要等一个来回才问下一次，还可能带着整车方块。
use super::forms::{count, end, flag, level, option, put_pose, read_level, read_pose};
use crate::authority::service::AuthorityService;
use crate::authority::state::{AuthorityState, SimRequest};
use anyhow::{anyhow, ensure, Context, Result};
use mw_fleet::{Controls, HelmAsk, HelmTell, MOST_TURNS};
use mw_save::{Reader, Writer};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::oneshot;

pub(crate) const HELM_REQUEST: &[u8; 4] = b"MWD1";

/// 请求最长多少字节，不含标记和票据。
pub(crate) const MAX_HELM: usize = 4 + 8 + 4 + MOST_TURNS * 12;
/// 回复最长多少字节。
pub(crate) const MAX_TELL: usize = 256;

/// 排进模拟线程的一份按键。
pub(in crate::authority) struct Steer {
    ticket: [u8; 32],
    ask: HelmAsk,
    reply: oneshot::Sender<Result<Option<HelmTell>>>,
}

impl Steer {
    /// 按玩家当前所在维度找载具。
    pub(in crate::authority) fn respond(self, st: &mut AuthorityState) {
        let dim = crate::authority::dim_route::issuer_dim(st, &self.ticket);
        let res = st
            .in_dim(&dim, |st| steer(st, &self.ticket, &self.ask))
            .and_then(|r| r);
        let _ = self.reply.send(res);
    }
}

fn steer(st: &mut AuthorityState, ticket: &[u8; 32], ask: &HelmAsk) -> Result<Option<HelmTell>> {
    let (player, _) = st
        .grants
        .authorize_any(ticket)
        .context("vehicle access denied")?;
    let now_ms = st.world.now_ms();
    let yard = st.decks.yard.as_mut();
    Ok(yard.and_then(|y| y.steer(player, ask, now_ms)))
}

impl AuthorityService {
    pub(crate) async fn respond_helm(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        let mut raw = Vec::new();
        reader
            .take(MAX_HELM as u64 + 1)
            .read_to_end(&mut raw)
            .await?;
        ensure!(raw.len() <= MAX_HELM, "helm request too large");
        self.check_player_access(&ticket)?;
        let ask = decode_helm(&raw)?;
        let (reply, rx) = oneshot::channel();
        self.queue
            .request(SimRequest::Steer(Steer { ticket, ask, reply }))?;
        let tell = rx.await.context("authority stopped")??;
        Ok(encode_tell(tell.as_ref()))
    }
}

/// 请求里票据之后的部分。
pub(crate) fn encode_helm(ask: &HelmAsk) -> Vec<u8> {
    let mut w = Writer::new();
    let turns = &ask.turns[ask.turns.len().saturating_sub(MOST_TURNS)..];
    w.u32(ask.key).u64(ask.upto).u32(turns.len() as u32);
    for (step, c) in turns {
        w.u64(*step).u8(level(c.throttle)).u8(level(c.steer));
        w.u8(level(c.lift)).u8(u8::from(c.brake));
    }
    w.finish()
}

fn decode_helm(bytes: &[u8]) -> Result<HelmAsk> {
    read_helm(bytes).map_err(|e| anyhow!("helm request: {e}"))
}

fn read_helm(bytes: &[u8]) -> Result<HelmAsk, String> {
    let mut r = Reader::new(bytes);
    let mut ask = HelmAsk {
        key: r.u32()?,
        upto: r.u64()?,
        turns: Vec::new(),
    };
    for _ in 0..count(&mut r, MOST_TURNS)? {
        let step = r.u64()?;
        if ask.turns.last().is_some_and(|(s, _)| *s >= step) || step > ask.upto {
            return Err("步号次序不对".into());
        }
        let controls = Controls {
            throttle: read_level(&mut r)?,
            steer: read_level(&mut r)?,
            lift: read_level(&mut r)?,
            brake: flag(&mut r)?,
            manned: true,
        };
        ask.turns.push((step, controls));
    }
    end(&r)?;
    Ok(ask)
}

fn encode_tell(tell: Option<&HelmTell>) -> Vec<u8> {
    let mut w = Writer::new();
    option(&mut w, tell, |w, t| {
        w.u32(t.key).u64(t.upto).u64(t.heard);
        w.u64(t.early as u64).u64(t.step);
        put_pose(w, &t.pose);
        option(w, t.share, |w, s| {
            w.u32(s.to_bits());
        });
    });
    w.finish()
}

pub(crate) fn decode_tell(bytes: &[u8]) -> Result<Option<HelmTell>> {
    read_tell(bytes).map_err(|e| anyhow!("helm reply: {e}"))
}

fn read_tell(bytes: &[u8]) -> Result<Option<HelmTell>, String> {
    let mut r = Reader::new(bytes);
    let tell = if flag(&mut r)? {
        Some(HelmTell {
            key: r.u32()?,
            upto: r.u64()?,
            heard: r.u64()?,
            early: r.u64()? as i64,
            step: r.u64()?,
            pose: read_pose(&mut r)?,
            share: if flag(&mut r)? {
                let share = f32::from_bits(r.u32()?);
                if !(0.0..=1.0).contains(&share) {
                    return Err("电量不对".into());
                }
                Some(share)
            } else {
                None
            },
        })
    } else {
        None
    };
    end(&r)?;
    Ok(tell)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_motion::Pose;

    fn turn(throttle: f32) -> Controls {
        mw_fleet::coarse(Controls {
            throttle,
            manned: true,
            ..Controls::default()
        })
    }

    #[test]
    fn both_ways_survive_the_wire_and_junk_is_refused() {
        let ask = HelmAsk {
            key: 7,
            upto: 90,
            turns: vec![(60, turn(0.3)), (80, turn(-1.0))],
        };
        let bytes = encode_helm(&ask);
        assert_eq!(decode_helm(&bytes).unwrap(), ask);
        assert!((0..bytes.len()).all(|n| decode_helm(&bytes[..n]).is_err()));
        for turns in [
            vec![(80, turn(0.0)), (60, turn(1.0))],
            vec![(91, turn(1.0))],
        ] {
            let bad = HelmAsk {
                turns,
                ..ask.clone()
            };
            assert!(decode_helm(&encode_helm(&bad)).is_err());
        }
        let most = HelmAsk {
            upto: 1000,
            turns: (0..200).map(|i| (i, turn(0.5))).collect(),
            ..ask
        };
        let bytes = encode_helm(&most);
        assert!(bytes.len() <= MAX_HELM);
        assert_eq!(decode_helm(&bytes).unwrap().turns, most.turns[136..]);

        let tell = HelmTell {
            key: 7,
            upto: 90,
            heard: 90,
            early: -3,
            step: 93,
            pose: Pose::REST,
            share: Some(0.5),
        };
        for t in [None, Some(tell)] {
            let bytes = encode_tell(t.as_ref());
            assert!(bytes.len() <= MAX_TELL);
            assert_eq!(decode_tell(&bytes).unwrap(), t);
            assert!((0..bytes.len()).all(|n| decode_tell(&bytes[..n]).is_err()));
        }
    }
}
