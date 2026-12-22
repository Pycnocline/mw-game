//! 库网在服务端的运行：跟着工厂镜像记摆放、按游戏时间推进订单、随存档域读写。
//!
//! 状态与规则在 `mw-vault-host`，与单机同一份。玩家对库网的命令和查询还没有接入。

use super::FactoryHost;
use mw_items::ItemRegistry;
use mw_runtime::PackPlan;
use mw_save::{DirStore, StateStore};
use mw_vault_host::VaultNet;
use mw_world::{Registry, WorldEvent};

pub(super) struct ServerVault {
    net: VaultNet,
    items: ItemRegistry,
}

impl FactoryHost {
    /// 装配计划带库网包时建库网。存档域读不出就不装配，免得下次存档把原数据写成空的。
    pub(super) fn open_vault(
        &mut self,
        plan: &PackPlan,
        registry: &Registry,
        store: &mut DirStore,
    ) {
        if !plan.contains("vault") {
            return;
        }
        // 与工厂同一张装配表另建一份，编号一致。
        let items = match crate::authority::pack_wire::build(plan) {
            Ok((items, _)) => items,
            Err(e) => {
                eprintln!("mw-network: 库网未装配：{e}");
                return;
            }
        };
        let mut net = VaultNet::new(registry);
        let failed = net.load_state(store, &items);
        if failed.is_empty() {
            self.vault = Some(ServerVault { net, items });
        } else {
            eprintln!(
                "mw-network: 库网未装配，存档域读不出：{}",
                failed.join("、")
            );
        }
    }

    pub(super) fn vault_events(&mut self, events: &[WorldEvent]) {
        if let Some(v) = self.vault.as_mut() {
            v.net.apply(&self.mirror, events, events);
        }
    }

    pub(super) fn tick_vault(&mut self, dt_ms: u64) {
        if let Some(v) = self.vault.as_mut() {
            v.net
                .tick_orders(Some(&mut self.state), &self.mirror, &v.items, dt_ms);
        }
    }

    pub(super) fn save_vault(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        match self.vault.as_mut() {
            Some(v) => v.net.save_state(store, &v.items),
            None => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::pack_wire;
    use mw_vault_host::{disk_stack, RackUse};
    use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, World};

    fn plan() -> PackPlan {
        let ids = ["machine", "logistics", "structure", "power", "vault"];
        let ordered = mw_packs::builtin()
            .manifests()
            .into_iter()
            .filter(|m| ids.contains(&m.id))
            .collect();
        PackPlan { ordered }
    }

    #[test]
    fn racks_survive_a_server_reopen() {
        let plan = plan();
        let packs = mw_packs::builtin();
        let mut reg = Registry::new();
        for stage in [
            mw_packs::BlockStage::Foundation,
            mw_packs::BlockStage::Structures,
            mw_packs::BlockStage::Tail,
        ] {
            packs.register_blocks_at(&plan, stage, &mut reg).unwrap();
        }
        let (items, _) = pack_wire::build(&plan).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();

        // 单机写下的盘架：一个盘架里插一张盘。
        let pos = BlockPos::new(1, 1, 1);
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(mw_world::AIR));
        world.set_block(pos, reg.lookup("base:vault_rack").unwrap());
        let mut before = VaultNet::new(&reg);
        let events = world.drain_events();
        before.apply(&world, &events, &events);
        let disk = mw_vault_host::disk_for("vault_disk_1").unwrap();
        let stack = disk_stack(&items, &disk).unwrap();
        assert_eq!(before.use_rack(pos, Some(stack), &items), RackUse::Inserted);
        assert!(before.save_state(&mut store, &items).is_empty());

        let mut host = FactoryHost::for_plan(&plan, &reg, (1, 0), &mut store)
            .unwrap()
            .expect("factory");
        assert!(host.vault.is_some());
        host.save(&mut store).unwrap();
        let mut after = VaultNet::new(&reg);
        assert!(after.load_state(&mut store, &items).is_empty());
        after.apply(&world, &events, &events);
        assert_eq!(after.use_rack(pos, None, &items), RackUse::Ejected(stack));
    }
}
