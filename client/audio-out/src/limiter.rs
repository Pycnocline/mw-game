//! 总线限幅器：超过上限立刻压低增益，之后慢慢放开，任何叠加都不会削波。

use rodio::Source;
use std::time::Duration;

/// 输出峰值上限。
const CEILING: f32 = 0.95;
/// 每个采样增益向 1 回升的比例，约几百毫秒放开。
const RELEASE: f32 = 0.000_06;

pub(crate) struct Limiter<S> {
    input: S,
    gain: f32,
}

impl<S> Limiter<S> {
    pub(crate) fn new(input: S) -> Self {
        Self { input, gain: 1.0 }
    }
}

impl<S: Iterator<Item = f32>> Iterator for Limiter<S> {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let x = self.input.next()?;
        self.gain += (1.0 - self.gain) * RELEASE;
        if x.abs() * self.gain > CEILING {
            self.gain = CEILING / x.abs();
        }
        Some(x * self.gain)
    }
}

impl<S: Source> Source for Limiter<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.input.current_span_len()
    }

    fn channels(&self) -> u16 {
        self.input.channels()
    }

    fn sample_rate(&self) -> u32 {
        self.input.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.input.total_duration()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pile_of_loud_sounds_never_clips_and_quiet_ones_pass_through() {
        let loud = std::iter::repeat_n(8.0f32, 1000).chain(std::iter::repeat_n(-20.0, 1000));
        assert!(Limiter::new(loud).all(|s| s.abs() <= CEILING + 1e-4));
        let quiet: Vec<f32> = Limiter::new([0.1f32, -0.2, 0.3].into_iter()).collect();
        assert_eq!(quiet, [0.1, -0.2, 0.3]);
    }
}
