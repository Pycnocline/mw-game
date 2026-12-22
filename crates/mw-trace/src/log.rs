//! 单个写者、任意读者的环形缓冲。写者从不等待。

use crate::capture::{Kind, Record};
use std::sync::atomic::{fence, AtomicBool, AtomicU64, Ordering::*};

/// 每个线程留最近这么多条，约 512 KiB。必须是 2 的幂。
pub(crate) const CAPACITY: usize = 1 << 14;

struct Slot([AtomicU64; 4]);

pub(crate) struct Log {
    pub name: String,
    /// 线程已经结束，不会再写。
    pub ended: AtomicBool,
    slots: Box<[Slot]>,
    /// 已开始写的条数。比 `done` 先加，读者靠它发现哪些槽可能被改写。
    begun: AtomicU64,
    /// 已写完的条数。
    done: AtomicU64,
}

impl Log {
    pub fn new(name: String) -> Self {
        let slot = || Slot([const { AtomicU64::new(0) }; 4]);
        Self {
            name,
            ended: AtomicBool::new(false),
            slots: (0..CAPACITY).map(|_| slot()).collect(),
            begun: AtomicU64::new(0),
            done: AtomicU64::new(0),
        }
    }

    /// 只能由拥有它的那一个线程调用。
    #[inline]
    pub fn push(&self, r: Record) {
        let n = self.done.load(Relaxed);
        self.begun.store(n + 1, Relaxed);
        // 与 read 里的 Acquire 栅栏配对：读到新内容的人一定也看得到新的 begun。
        fence(Release);
        let Slot(words) = &self.slots[n as usize & (CAPACITY - 1)];
        words[0].store(r.start, Relaxed);
        words[1].store(r.end, Relaxed);
        words[2].store((u64::from(r.site) << 8) | r.kind as u64, Relaxed);
        words[3].store(r.arg, Relaxed);
        self.done.store(n + 1, Release);
    }

    /// 取出仍然完整的记录，按写入顺序。
    pub fn read(&self) -> Vec<Record> {
        let end = self.done.load(Acquire);
        let first = end.saturating_sub(CAPACITY as u64);
        let words: Vec<[u64; 4]> = (first..end)
            .map(|n| {
                let Slot(w) = &self.slots[n as usize & (CAPACITY - 1)];
                [0, 1, 2, 3].map(|i| w[i].load(Relaxed))
            })
            .collect();
        fence(Acquire);
        // 第 n 条的槽会被第 n + CAPACITY 条改写；那一条已经开始写就不可信。
        let safe = self.begun.load(Relaxed).saturating_sub(CAPACITY as u64);
        let skip = safe.saturating_sub(first) as usize;
        let decode = |w: &[u64; 4]| {
            Some(Record {
                start: w[0],
                end: w[1],
                site: (w[2] >> 8) as u32,
                kind: Kind::from_byte(w[2] as u8)?,
                arg: w[3],
            })
        };
        words.iter().skip(skip).filter_map(decode).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(n: u64) -> Record {
        Record {
            start: n,
            end: n * 3,
            site: (n % 1000) as u32,
            kind: Kind::Zone,
            arg: !n,
        }
    }

    #[test]
    fn keeps_the_newest_in_order() {
        let log = Log::new("t".into());
        let total = CAPACITY as u64 + 5;
        (0..total).for_each(|n| log.push(record(n)));
        let got = log.read();
        assert_eq!(got.len(), CAPACITY);
        assert_eq!((got[0], got[CAPACITY - 1]), (record(5), record(total - 1)));
    }

    #[test]
    fn a_reader_racing_the_writer_never_sees_a_torn_record() {
        let log = Log::new("t".into());
        let stop = AtomicBool::new(false);
        std::thread::scope(|s| {
            s.spawn(|| {
                let mut n = 0;
                while !stop.load(Relaxed) {
                    log.push(record(n));
                    n += 1;
                    // 偶尔让一让，读者才来得及读到没被整圈盖掉的内容。
                    if n % 512 == 0 {
                        std::thread::sleep(std::time::Duration::from_micros(20));
                    }
                }
            });
            let mut seen = 0;
            // 先等写者写满一圈，之后每次读都在和它抢。
            while log.done.load(Relaxed) < CAPACITY as u64 {
                std::thread::yield_now();
            }
            for _ in 0..300 {
                let got = log.read();
                for pair in got.windows(2) {
                    assert_eq!(pair[1].start, pair[0].start + 1);
                }
                assert!(got.iter().all(|r| *r == record(r.start)));
                seen += got.len();
            }
            stop.store(true, Relaxed);
            assert!(seen > CAPACITY, "几乎什么都没读到，这次没测到竞争");
        });
    }
}
