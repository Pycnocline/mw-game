//! 服务端畜牧测试的生物域构造与参考宿主。

use crate::rig::{pen_pos, POS, SEED, TICK_MS};
use anyhow::Result;
use mw_mod_actors::{
    commit, decode_group, encode_group, ActorsDomain, ActorsRead, ActorsStage, ActorsState,
    Intent as ActorIntent, Op as ActorOp,
};
use mw_mod_husbandry::host::{
    actor_specs, HusbandryHost, PastureHost, PenPos, Stray, ANIMAL_DAIRY_KIND,
};
use mw_runtime::actors_save::{ACTORS_DOMAIN, ACTOR_CLOCK_DOMAIN, ACTOR_NAMES_DOMAIN};
use mw_runtime::{ActorSpec, Domain, Residency, StateStore};
use mw_save::DirStore;

const WANDERER: (&str, ActorSpec) = (
    "base:wanderer",
    ActorSpec {
        half_width_mm: 350,
        height_mm: 1200,
        speed_mm_s: 1400,
        residency: Residency::Persistent,
    },
);

fn kinds() -> Vec<(&'static str, ActorSpec)> {
    std::iter::once(WANDERER).chain(actor_specs()).collect()
}

/// 与服务端同样登记种类的生物域，生成 `cows` 头乳牛，返回（三个旧域字节，乳牛编号）。
pub fn actors(cows: usize) -> (Vec<(&'static str, Vec<u8>)>, Vec<u64>) {
    actors_at(cows, [8_000, 1_000, 8_000])
}

/// 同 [`actors`]，指定出生位置。
pub fn actors_at(cows: usize, pos_mm: [i32; 3]) -> (Vec<(&'static str, Vec<u8>)>, Vec<u64>) {
    actors_of(ANIMAL_DAIRY_KIND, cows, pos_mm)
}

/// 生成指定物种与数量的生物域，返回（三个旧域字节，生物编号）。
pub fn actors_of(
    species: &str,
    count: usize,
    pos_mm: [i32; 3],
) -> (Vec<(&'static str, Vec<u8>)>, Vec<u64>) {
    let mut state = ActorsState::new(SEED as u64, &kinds()).unwrap();
    for _ in 0..count {
        let op = ActorOp::SpawnWith {
            kind: species.into(),
            pos_mm,
            residency: Residency::Persistent,
        };
        let checked = ActorsDomain::check(&state, &ActorIntent::new(op)).unwrap();
        let mut stage = ActorsStage::default();
        ActorsDomain::apply(&state, &mut stage, &checked.plan).unwrap();
        commit(&mut state, stage);
        state.take_events();
    }
    let ids = state.book().active().map(|r| r.id).collect();
    (encode_group(&state).to_vec(), ids)
}

/// 读存档里的全部活动与停放个体编号。
pub fn actor_list(store: &mut DirStore) -> Result<Vec<u64>> {
    let template = ActorsState::new(SEED as u64, &kinds()).unwrap();
    let raw: std::collections::BTreeMap<_, _> =
        [ACTORS_DOMAIN, ACTOR_NAMES_DOMAIN, ACTOR_CLOCK_DOMAIN]
            .into_iter()
            .filter_map(|d| store.read_state(d).ok().flatten().map(|b| (d, b)))
            .collect();
    let state = decode_group(&template, |d| raw.get(d).cloned()).map_err(anyhow::Error::msg)?;
    Ok(state
        .book()
        .active()
        .chain(state.book().parked())
        .map(|r| r.id)
        .collect())
}

/// 读存档里的个体总数，含因游走出了已装入区块而停放的。
pub fn active_count(store: &mut DirStore) -> Result<usize> {
    let template = ActorsState::new(SEED as u64, &kinds()).unwrap();
    let raw: std::collections::BTreeMap<_, _> =
        [ACTORS_DOMAIN, ACTOR_NAMES_DOMAIN, ACTOR_CLOCK_DOMAIN]
            .into_iter()
            .filter_map(|d| store.read_state(d).ok().flatten().map(|b| (d, b)))
            .collect();
    let state = decode_group(&template, |d| raw.get(d).cloned()).map_err(anyhow::Error::msg)?;
    Ok(state.book().active().chain(state.book().parked()).count())
}

/// 参考宿主用的生物读数：给定的未归属乳牛，生成的个体按顺序编号。
pub struct Fake {
    pub strays: Vec<u64>,
    pub born: Vec<String>,
}

impl PastureHost for Fake {
    fn loaded(&self, _: PenPos) -> bool {
        true
    }
    fn seed(&self) -> u64 {
        0
    }
    fn cell(&self, _: PenPos) -> Option<mw_mod_husbandry::host::Cell> {
        None
    }
    fn strays(&self) -> Vec<Stray> {
        self.strays
            .iter()
            .map(|&id| Stray {
                id,
                species: ANIMAL_DAIRY_KIND.into(),
                pos_mm: [8_000, 1_000, 8_000],
            })
            .collect()
    }
    fn spawn(&mut self, species: &str, _: [i32; 3]) -> Option<u64> {
        self.born.push(species.into());
        None
    }
    fn drop_item(&mut self, _: PenPos, _: &str, _: u32) {}
    fn auto_collect(&self) -> bool {
        false
    }
}

/// 参考宿主：与服务端同样的规则，在 `t=0` 喂一份饲料，之后每刻（1000 毫秒）推进到 `until`。
pub fn reference(strays: Vec<u64>, until: u64) -> HusbandryHost {
    let mut host = HusbandryHost::new();
    let mut fake = Fake {
        strays,
        born: Vec::new(),
    };
    host.feed(pen_pos(), 0, &mut fake);
    advance(&mut host, &mut fake, 0, until, true);
    host
}

/// 按服务端同样的每刻节奏推进，`first` 为真时第一刻带区块装入事件。
pub fn advance(host: &mut HusbandryHost, fake: &mut Fake, from: u64, until: u64, first: bool) {
    use mw_runtime::local::Interval;
    use mw_world::WorldEvent;
    let step = u64::from(TICK_MS);
    let mut t = from;
    while t < until {
        let events = if first && t == from {
            vec![WorldEvent::ChunkLoaded(POS)]
        } else {
            Vec::new()
        };
        host.step(
            t + step,
            &events,
            Interval {
                from: t,
                to: t + step,
            },
            fake,
        );
        t += step;
    }
}
