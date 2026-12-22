//! 问服务端的那一半：看得见才问，问到的结果怎么记、认不出怎么重试。

use super::{Job, MAX_TRIES, QUERIES_IN_FLIGHT, SETTLE_MS};
use crate::remote::quick::Ask;
use crate::VoxelGame;
use mw_world::{BlockPos, BlockRegistry};

impl VoxelGame {
    /// 服务端要求看得见才能改设置，先在本机按同一规则看一眼。
    pub(super) fn in_sight(&self, feet: [f32; 3], at: [i32; 3]) -> bool {
        mw_actions::factory::check_frequency_chest(feet, at, &|[x, y, z]| {
            let block = self.block(BlockPos::new(x, y, z));
            match block.is_some_and(|b| self.registry.is_solid(b)) {
                true => vec![mw_world::state::Aabb::FULL],
                false => Vec::new(),
            }
        })
        .is_ok()
    }

    /// 发一次机器查询；这一格已经在查或在途太多时返回 `false`。
    pub(super) fn ask_machine(&mut self, pos: BlockPos, ask: Ask) -> bool {
        let Some(edits) = self.remote_edits.as_mut() else {
            return false;
        };
        let sync = &mut edits.sync;
        if sync.quick.len() >= QUERIES_IN_FLIGHT || sync.quick.contains_key(&pos) {
            return false;
        }
        sync.quick.insert(pos, ask);
        sync.queries.push([pos.x, pos.y, pos.z]);
        true
    }

    /// 宿主取走要发的机器查询。
    pub fn take_remote_queries(&mut self) -> Vec<[i32; 3]> {
        self.remote_edits
            .as_mut()
            .map(|e| std::mem::take(&mut e.sync.queries))
            .unwrap_or_default()
    }

    /// 刚放下的机器服务端还不认得，过一会儿再问。
    pub(crate) fn retry_setup(&mut self, pos: BlockPos, lines: Vec<String>, tries: u8) {
        if tries + 1 >= MAX_TRIES {
            return;
        }
        if let Some(jobs) = self.jobs() {
            jobs.push(Job::Setup {
                pos,
                lines,
                wait_ms: SETTLE_MS,
                tries: tries + 1,
            });
        }
    }

    /// 读到的设置记进手里的蓝图。
    pub(crate) fn record_setting(&mut self, index: u32, lines: &[String]) {
        if let Some(bp) = self.build.blueprint.as_mut().filter(|_| !lines.is_empty()) {
            bp.configs.insert(index, lines.join("\n"));
        }
    }
}
