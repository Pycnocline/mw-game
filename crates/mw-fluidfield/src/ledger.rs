//! 各块田当前的储量。只记被抽过的田，没抽过的田储量就是初始储量。

use crate::field::{cycle, Cycle, Field, FieldId, RECOVER_MS};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct State {
    pub reserve: u32,
    /// 自上次被抽以来已停抽的时间，毫秒，不足一个恢复间隔的部分。
    pub idle_ms: u64,
    /// 恢复时不足 1 毫升的余量，单位 1/100 毫升。
    pub frac: u32,
    pub r0: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ledger {
    pub(crate) fields: BTreeMap<FieldId, State>,
}

impl Ledger {
    pub fn new() -> Self {
        Self::default()
    }

    /// 田的当前储量。没抽过的田是满的。
    pub fn reserve(&self, f: &Field) -> u32 {
        self.fields.get(&f.id).map_or(f.reserve, |s| s.reserve)
    }

    /// 按 `key` 把已记录的田分成若干子账本，只在内存里复制记录，不经编解码。
    /// 各子账本互不相交，合起来正好是本账本；`key` 相同的田落在同一份里。
    pub fn split_by<K: Ord>(&self, key: impl Fn(FieldId) -> K) -> BTreeMap<K, Ledger> {
        let mut parts: BTreeMap<K, Ledger> = BTreeMap::new();
        for (&id, &state) in &self.fields {
            parts.entry(key(id)).or_default().fields.insert(id, state);
        }
        parts
    }

    /// 把若干互不相交的子账本并回一份。结果按田编号 `(x, z)` 升序，
    /// 与子账本的个数、顺序和来源的分区方式无关。同一编号出现在多份里时，后者覆盖前者。
    pub fn merged<'a>(parts: impl IntoIterator<Item = &'a Ledger>) -> Ledger {
        let mut out = Ledger::new();
        for part in parts {
            out.fields
                .extend(part.fields.iter().map(|(&id, &s)| (id, s)));
        }
        out
    }

    /// 已被记录或抽采过的流体田数量。
    pub fn tracked_count(&self) -> usize {
        self.fields.len()
    }

    /// 抽一个周期：返回这个周期的产量，并扣掉储量。同一周期里有多台设备时，
    /// 调用方按设备编号升序依次调用，后者看到前者扣减后的储量。
    pub fn draw(&mut self, f: &Field) -> u32 {
        let now = self.reserve(f);
        let c = cycle(f, now);
        self.fields.insert(
            f.id,
            State {
                reserve: c.reserve,
                idle_ms: 0,
                frac: self.fields.get(&f.id).map_or(0, |s| s.frac),
                r0: f.reserve,
            },
        );
        c.out
    }

    /// 下一次抽取会结算成什么，不改动储量。界面用来显示当前产率和是否已进入维持产量。
    pub fn peek(&self, f: &Field) -> Cycle {
        cycle(f, self.reserve(f))
    }

    /// 还要抽多少个周期，产量会降到维持产量。已经是维持产量返回 0。
    pub fn cycles_until_sustained(&self, f: &Field) -> u32 {
        let (mut r, mut n) = (self.reserve(f), 0);
        loop {
            let c = cycle(f, r);
            if c.sustained {
                return n;
            }
            r = c.reserve;
            n += 1;
        }
    }

    /// 时间前进 `dt_ms`。被抽过且这段时间没人抽的田，每停满 600 秒恢复初始储量的 1%
    /// （不足 1 毫升的余量留着累计），不超过初始储量。调用方保证这段时间里没调用过
    /// [`Ledger::draw`]；抽取会把停抽计时清零。
    pub fn advance(&mut self, dt_ms: u64) {
        for s in self.fields.values_mut() {
            if s.reserve >= s.r0 {
                s.idle_ms = 0;
                continue;
            }
            s.idle_ms += dt_ms;
            let steps = s.idle_ms / RECOVER_MS;
            s.idle_ms %= RECOVER_MS;
            for _ in 0..steps {
                s.frac += s.r0 % 100;
                let add = s.r0 / 100 + s.frac / 100;
                s.frac %= 100;
                s.reserve = (s.reserve + add).min(s.r0);
            }
        }
    }
}
