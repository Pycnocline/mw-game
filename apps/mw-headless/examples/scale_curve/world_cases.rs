//! 物流链路、电网储能与存档：全部走世界命令，与无界面宿主同一路径。
use super::tick::{SEED, TICK_MS};
use mw_mod_gridstore::{GridStoreModule, GRIDSTORE_ID};
use mw_mod_logistics::{LogisticsModule, LOGISTICS_ID};
use mw_runtime::{ModuleSet, RawCmd, World, WorldConfig};
use mw_save::{SaveError, StateStore};
use std::collections::HashMap;

pub(super) fn world<M: mw_runtime::Module + 'static>(module: M) -> World {
    let mut modules = ModuleSet::new();
    modules.add(module);
    modules
        .build(WorldConfig {
            threads: 1,
            tick_ms: TICK_MS as _,
            seed: SEED,
        })
        .unwrap()
}

pub(super) fn submit(world: &mut World, op: &mut u64, target: &str, text: String) {
    *op += 1;
    let cmd = RawCmd {
        target: target.into(),
        player: 1,
        op: *op,
        expected_revision: world.revision(target).unwrap(),
        payload: text.into_bytes(),
    };
    world
        .submit(cmd)
        .unwrap_or_else(|e| panic!("命令失败 {e:?}"));
}

/// 内存状态存储，只统计写入字节。
#[derive(Default)]
pub struct MemStore(HashMap<String, Vec<u8>>);

impl MemStore {
    /// 已写入的总字节数。
    pub fn bytes(&self) -> u64 {
        self.0.values().map(|v| v.len() as u64).sum()
    }
}

impl StateStore for MemStore {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.0.get(domain).cloned())
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.0.insert(domain.into(), bytes.to_vec());
        Ok(())
    }
}

/// 一条箱间运输链：`n` 条链路，每个箱子起始存 4 件。
pub struct Chain(World, u64);

impl Chain {
    /// 用真实命令布置 `n` 条链路。
    pub fn build(n: usize) -> Self {
        let mut w = world(LogisticsModule);
        let mut op = 0;
        for x in 0..=n {
            submit(
                &mut w,
                &mut op,
                LOGISTICS_ID,
                format!("chest_add {x} 0 0 8 64"),
            );
            if x < n {
                submit(
                    &mut w,
                    &mut op,
                    LOGISTICS_ID,
                    format!("chest_put {x} 0 0 1 4"),
                );
            }
        }
        for x in 0..n {
            submit(
                &mut w,
                &mut op,
                LOGISTICS_ID,
                format!("link_item {x} 0 0 {} 0 0 1 1", x + 1),
            );
        }
        Self(w, op)
    }

    /// 推进一刻。
    pub fn step(&mut self) {
        self.0.advance(TICK_MS).unwrap();
    }

    /// 世界摘要。
    pub fn digest(&self) -> u64 {
        self.0.digest()
    }

    /// 推进一刻，再由玩家放入一件物品。
    pub fn command(&mut self) {
        self.step();
        submit(
            &mut self.0,
            &mut self.1,
            LOGISTICS_ID,
            "chest_put 0 0 0 1 1".into(),
        );
    }

    /// 把整个世界状态写入内存存储。
    pub fn save(&mut self) {
        let mut store = MemStore::default();
        self.0.save(&mut store).unwrap();
        assert!(std::hint::black_box(store.bytes()) > 0);
    }
}

/// `n` 个电网储能柜。
pub struct Cabinets(World);

impl Cabinets {
    /// 布置 `n` 个空储能柜并持续充电，采样窗口内充不满。
    pub fn build(n: usize) -> Self {
        let mut w = world(GridStoreModule);
        let mut op = 0;
        for id in 0..n as u32 {
            submit(
                &mut w,
                &mut op,
                GRIDSTORE_ID,
                format!("cabinet_add {id} {}", 1 + id % 3),
            );
            submit(
                &mut w,
                &mut op,
                GRIDSTORE_ID,
                format!("cabinet_mode {id} 10 0"),
            );
        }
        Self(w)
    }

    /// 推进一刻。
    pub fn step(&mut self) {
        self.0.advance(TICK_MS).unwrap();
    }

    /// 世界摘要。
    pub fn digest(&self) -> u64 {
        self.0.digest()
    }
}
