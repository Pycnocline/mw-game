//! 门铃：没有状态，服务端只把铃声转告给附近的其他在线玩家。按铃人本机自己已经响过。

use super::state::AuthorityState;
use anyhow::Result;
use mw_session::PlayerId;
use std::collections::BTreeMap;

/// 听得见的距离，格（待平衡）。
const RANGE: f32 = 16.0;
/// 同一人两次传出铃声的最短间隔，毫秒（待平衡）。
const REST_MS: u64 = 1000;

/// 每人上次传出铃声的游戏时刻。
#[derive(Default)]
pub(super) struct Bells(BTreeMap<PlayerId, u64>);

impl Bells {
    /// 这一下要不要传出去。
    fn strike(&mut self, ringer: PlayerId, now: u64) -> bool {
        let rested = self
            .0
            .get(&ringer)
            .is_none_or(|&t| now.saturating_sub(t) >= REST_MS);
        if rested {
            self.0.insert(ringer, now);
        }
        rested
    }
}

/// `players` 里除按铃人外离 `bell` 那一格中心不超过听距的人。
fn hearers(bell: [i32; 3], ringer: PlayerId, players: &[(PlayerId, [f32; 3])]) -> Vec<PlayerId> {
    let center = bell.map(|v| v as f32 + 0.5);
    players
        .iter()
        .filter(|(id, feet)| {
            let far: f32 = (0..3).map(|i| (feet[i] - center[i]).powi(2)).sum();
            *id != ringer && far <= RANGE * RANGE
        })
        .map(|(id, _)| *id)
        .collect()
}

/// `ringer` 按响了 `pos` 处的门铃。
pub(super) fn ring(st: &mut AuthorityState, ringer: PlayerId, pos: [i32; 3]) -> Result<()> {
    let now = st.world.now_ms();
    if !st.bells.strike(ringer, now) {
        return Ok(());
    }
    let here = st.dims.current(ringer).dim;
    let mut players = st.online_positions();
    players.retain(|(id, _)| st.dims.current(*id).dim == here);
    for id in hearers(pos, ringer, &players) {
        st.chat.tell(id, "附近的门铃响了：叮！".into())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_nearby_others_hear_and_the_ringer_must_rest() {
        let p = PlayerId;
        // 铃在 (0,0,0)，中心 (0.5,0.5,0.5)：相距 16 听得见，16.5 听不见。
        let players = [
            (p(1), [0.5, 0.5, 0.5]),
            (p(2), [16.5, 0.5, 0.5]),
            (p(3), [17.0, 0.5, 0.5]),
        ];
        assert_eq!(hearers([0, 0, 0], p(1), &players), vec![p(2)]);
        let mut bells = Bells::default();
        assert!(bells.strike(p(1), 5000));
        assert!(!bells.strike(p(1), 5999));
        assert!(bells.strike(p(2), 5999));
        assert!(bells.strike(p(1), 6000));
    }
}
