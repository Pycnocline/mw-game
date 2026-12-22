//! 工厂的固定节拍：工厂按绝对游戏时间每 [`BEAT_MS`] 毫秒推进一次，与服务端步长相同。
//!
//! 没到拍点的帧只把时间记在账上，画面多快都不会让工厂多算几遍；一帧跨过几拍就逐拍推进。
//! 工厂的时钟因此最多落后世界一拍，存档前用 [`Beat::settle`] 补齐，不丢时间。

use mw_runtime::local::Interval;

/// 一拍的游戏时长，毫秒。
pub(crate) const BEAT_MS: u64 = 50;
/// 一次落后超过这么久（停放维度追赶、测试快进）就整段推进，不再逐拍。
const LONG_MS: u64 = 4 * BEAT_MS;

/// 工厂已欠的游戏时间。每个维度各有一份。
#[derive(Debug, Default)]
pub(crate) struct Beat {
    owed_ms: u64,
}

/// 这一帧里工厂依次要停的世界时刻，至少一个。
#[derive(Debug)]
pub(crate) struct Stops {
    at: u64,
    end: u64,
    first: bool,
}

impl Beat {
    /// 这段时间里工厂该停的各个时刻；没到拍点为 `None`。
    /// 时长为零的帧只处理交互，停在原处一次。
    pub fn stops(&self, t: Interval) -> Option<Stops> {
        let at = t.from.saturating_sub(self.owed_ms);
        let end = if t.to == t.from {
            at
        } else if t.to / BEAT_MS > t.from / BEAT_MS {
            t.to - t.to % BEAT_MS
        } else {
            return None;
        };
        Some(Stops {
            at,
            end,
            first: true,
        })
    }

    /// 同 [`Self::stops`]，并把这段时间记到账上。调用方须推进到返回的每个时刻。
    pub fn take(&mut self, t: Interval) -> Option<Stops> {
        let stops = self.stops(t);
        let done = stops.as_ref().map_or(0, |s| s.end - s.at);
        self.owed_ms = self.owed_ms + (t.to - t.from) - done;
        stops
    }

    /// 工厂落后世界多少毫秒，画面按它把在途货往前画。
    pub fn owed_ms(&self) -> u64 {
        self.owed_ms
    }

    /// 取走全部欠账，调用方须立刻推进这么久。
    pub fn settle(&mut self) -> u64 {
        std::mem::take(&mut self.owed_ms)
    }
}

impl Iterator for Stops {
    /// 推进多少毫秒、推进后的世界时刻。
    type Item = (u64, u64);

    fn next(&mut self) -> Option<(u64, u64)> {
        if self.at == self.end && !self.first {
            return None;
        }
        self.first = false;
        let from = self.at;
        self.at = if self.end - from > LONG_MS {
            self.end
        } else {
            self.end.min((from / BEAT_MS + 1) * BEAT_MS)
        };
        Some((self.at - from, self.at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 从 `now` 起按 `cuts` 切帧，返回每次停下的时刻。
    fn run(beat: &mut Beat, mut now: u64, cuts: &[u64]) -> Vec<u64> {
        let mut factory = now - beat.owed_ms();
        let mut out = Vec::new();
        for &dt in cuts {
            let t = Interval {
                from: now,
                to: now + dt,
            };
            now = t.to;
            for (ms, at) in beat.take(t).into_iter().flatten() {
                factory += ms;
                assert_eq!(factory, at);
                out.push(at);
            }
            assert_eq!(factory + beat.owed_ms(), now, "时间只归一处");
        }
        out
    }

    #[test]
    fn the_factory_stops_on_the_same_marks_at_any_frame_rate() {
        assert_eq!(
            run(&mut Beat::default(), 0, &[16, 17, 16, 17, 40]),
            [50, 100]
        );
        assert_eq!(run(&mut Beat::default(), 0, &[106]), [50, 100]);
        assert_eq!(run(&mut Beat::default(), 0, &[50, 50]), [50, 100]);
        assert_eq!(run(&mut Beat::default(), 0, &[1; 106]), [50, 100]);
    }

    #[test]
    fn an_empty_frame_stops_once_without_moving() {
        assert_eq!(run(&mut Beat::default(), 0, &[70, 0, 30]), [50, 50, 100]);
    }

    #[test]
    fn settling_between_beats_returns_to_the_same_marks() {
        let mut beat = Beat::default();
        assert_eq!(run(&mut beat, 0, &[70]), [50]);
        assert_eq!(beat.settle(), 20);
        assert_eq!(run(&mut beat, 70, &[20, 20, 60]), [100, 150]);
        assert_eq!(beat.owed_ms(), 20);
    }

    #[test]
    fn a_long_gap_is_one_step() {
        assert_eq!(run(&mut Beat::default(), 30, &[60_000]), [60_000]);
    }
}
