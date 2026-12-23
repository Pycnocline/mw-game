//! 工厂域的服务端一侧：修订、日志部分、提交与存档域。
//!
//! 与容器域同一做法：窗口操作先在 `FactoryRead` 视图上核对出 [`FactoryStage`]，写交接日志
//! （[`Part`]），再 [`FactoryHost::commit`]。修订跟着存档同批写出，崩溃重放按它判断“已含 / 未含”。

use super::FactoryHost;
use crate::authority::handoff_hook::Part;
use crate::authority::state::{split_qualified, AuthorityState};
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, Result};
use mw_factory_host::FactoryView;
use mw_mod_factory::{FactoryStage, FACTORY_ID};
use mw_runtime::action::Stage;
use mw_save::StateStore;

/// 工厂域修订的存档域名。
pub(in crate::authority) const FACTORY_REV_STATE: &str = "authority-factory-rev";

/// 读存档里的域修订：没有则为 0，长度不对拒绝开服。
pub(super) fn load_rev(store: &mut dyn StateStore) -> Result<u64> {
    match store.read_state(FACTORY_REV_STATE)? {
        Some(bytes) => {
            Ok(u64::from_le_bytes(bytes.as_slice().try_into().map_err(
                |_| anyhow!("{FACTORY_REV_STATE} 存档域长度不是 8 字节"),
            )?))
        }
        None => Ok(0),
    }
}

/// 把域修订写进当前批次。
pub(super) fn save_rev(rev: u64, store: &mut dyn StateStore) -> Result<()> {
    store.write_state(FACTORY_REV_STATE, &rev.to_le_bytes())?;
    Ok(())
}

impl FactoryHost {
    /// 刚提交的使用方块留下的提示编码；没有提示为 0。联机回执借 `placements` 位带给客户端。
    pub(in crate::authority) fn take_use_notice(&mut self) -> u64 {
        self.state
            .industry
            .take_notice()
            .map_or(0, mw_mod_factory::use_notice_code)
    }

    /// 工厂域修订。
    pub(in crate::authority) fn rev(&self) -> u64 {
        self.rev
    }

    /// 向世界级系统（团队研究之类）发命令，与单机走同一个站点宿主。
    pub(in crate::authority) fn system_command(
        &mut self,
        target: &str,
        player: u64,
        text: &str,
    ) -> Result<Vec<u8>, String> {
        let sites = self.state.sites.as_mut().ok_or("站点宿主未装配")?;
        sites.system_command(target, player, text)
    }

    /// 某坐标机器的窗口内容，带当前工厂域修订；那里没有机器为 `None`。
    pub(in crate::authority) fn window(
        &self,
        pos: [i32; 3],
    ) -> Option<mw_factory_host::MachineWindow> {
        self.state
            .machine_window(mw_world::BlockPos::new(pos[0], pos[1], pos[2]), self.rev)
    }

    /// 某坐标窗口内容的编码：机器窗口、管件设置窗口或储罐窗口；那里三者都不是为 `None`。
    #[cfg(test)]
    pub(in crate::authority) fn window_data(&self, pos: [i32; 3]) -> Option<Vec<u8>> {
        self.window_for(pos, |_| true)
    }

    /// 这一格装着面件时，把面件设置附在窗口内容前面。
    pub(in crate::authority) fn with_covers(
        &self,
        pos: [i32; 3],
        data: Option<Vec<u8>>,
    ) -> Option<Vec<u8>> {
        let at = mw_world::BlockPos::new(pos[0], pos[1], pos[2]);
        self.state.with_covers(at, self.rev, data)
    }

    /// 某坐标机器此刻在转、停着还是故障。
    pub(in crate::authority) fn motion(&self, pos: mw_world::BlockPos) -> mw_factory_host::Motion {
        self.state.motion(pos)
    }

    pub(in crate::authority) fn window_for(
        &self,
        pos: [i32; 3],
        allowed: impl Fn([i32; 3]) -> bool,
    ) -> Option<Vec<u8>> {
        let at = mw_world::BlockPos::new(pos[0], pos[1], pos[2]);
        self.window(pos)
            .map(|w| w.encode())
            .or_else(|| self.state.pipe_window(at, self.rev).map(|w| w.encode()))
            .or_else(|| {
                self.state
                    .tank_window_for(&self.mirror, at, self.rev, &allowed)
                    .map(|w| w.encode())
            })
            .or_else(|| {
                let view = self.state.plant_view(at)?;
                let short = self.state.plant_short(&view);
                let prints = self.state.plant_prints(at);
                Some(mw_packs::plant_page(&view, short, &prints).encode())
            })
            .or_else(|| {
                let view = self.state.plant_piece(at)?;
                Some(mw_packs::piece_page(&view, |res| self.state.res_key(res)).encode())
            })
            .or_else(|| {
                let view = self.state.station_view(&self.mirror, at, &allowed)?;
                Some(mw_packs::station_page(&view).encode())
            })
            .or_else(|| Some(mw_packs::endgame_page(&self.state.endgame_view(at)?).encode()))
            .or_else(|| {
                let sites = self.state.sites.as_ref()?;
                let mut page = mw_packs::describe_site(sites.sim(), pos)?;
                page.add_stock(&self.state.site_tray(at));
                Some(page.encode())
            })
            .or_else(|| {
                let plan = self.state.structures.plan(at)?;
                Some(mw_factory_host::PlanSheet::new(&plan).encode())
            })
    }

    /// `at` 处控制器按图还缺的格子与该放的方块；不是没搭完的控制器返回 `None`。
    pub(in crate::authority) fn structure_gaps(
        &self,
        at: [i32; 3],
    ) -> Option<Vec<(mw_world::BlockPos, mw_world::BlockId)>> {
        let at = mw_world::BlockPos::new(at[0], at[1], at[2]);
        let cells = self.state.structures.plan(at)?;
        let gaps = cells.iter().filter(|c| !c.ok);
        Some(
            gaps.filter_map(|c| Some((c.pos, *c.expected.first()?)))
                .collect(),
        )
    }

    pub(in crate::authority) fn is_frequency_chest(
        &self,
        world: &mw_runtime::World,
        pos: [i32; 3],
    ) -> bool {
        use mw_mod_factory::FactoryRead;
        let p = mw_world::BlockPos::new(pos[0], pos[1], pos[2]);
        world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .and_then(|(_, s)| s.chunks.get(&p.chunk()))
            .is_some_and(|c| self.view().frequency_chest(c.get(p.local()).0))
    }

    pub(in crate::authority) fn reconcile_frequency_chunk(
        &mut self,
        world: &mw_runtime::World,
        pos: mw_world::ChunkPos,
    ) {
        self.state.reconcile_frequency_chunk(pos, || {
            world
                .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)?
                .1
                .chunks
                .get(&pos)
        });
    }

    pub(in crate::authority) fn close_frequency_window(&mut self, player: u64) {
        self.state.close_frequency_window(player);
    }

    pub(in crate::authority) fn frequency_data(
        &self,
        pos: [i32; 3],
        player: u64,
        now: u64,
        hand: Option<mw_factory_host::frequency::Hand>,
    ) -> Option<Vec<u8>> {
        self.state
            .frequency_window(player, now, pos, hand)
            .map(|w| w.encode())
    }

    /// 管里所有在途货的画面位置。
    pub(in crate::authority) fn cart_marks(
        &self,
        center: [i32; 3],
        radius: i32,
    ) -> Vec<mw_factory_host::CartMark> {
        self.state.cart_marks(center, radius)
    }

    pub(in crate::authority) fn pipe_cargo(&self) -> Vec<mw_factory_host::CargoMark> {
        self.state.industry.pipe_cargo_marks()
    }

    /// 中心附近改过进出面的机器。
    pub(in crate::authority) fn face_marks(
        &self,
        center: [i32; 3],
        radius: i32,
    ) -> Vec<mw_factory_host::FaceMark> {
        self.state.industry.face_marks(center, radius)
    }

    /// 一格管件现有的设置文本行，和窗口回显同一套。
    pub(in crate::authority) fn config_lines(&self, pos: mw_world::BlockPos) -> Vec<String> {
        self.state.industry.config_of(pos)
    }

    /// 核对用的只读视图。
    pub(in crate::authority) fn view(&self) -> FactoryView<'_> {
        FactoryView::new(&self.state, self.rev)
    }

    /// 差量对应的日志部分；差量为空时没有。
    pub(in crate::authority) fn part(&self, stage: &FactoryStage) -> Option<Part> {
        if Stage::is_empty(stage) {
            return None;
        }
        Some(Part {
            name: FACTORY_ID.to_owned(),
            pre: self.rev,
            post: self.rev + 1,
            stage: Stage::encode(stage),
        })
    }

    /// 提交已核对的差量。空差量不改修订；落不下（件数对不上）说明状态与核对不一致，报错且不加修订。
    pub(in crate::authority) fn commit(&mut self, stage: &FactoryStage) -> Result<()> {
        if Stage::is_empty(stage) {
            return Ok(());
        }
        if let Err(e) = self.state.apply_stage(stage) {
            bail!("工厂差量落不下：{e}");
        }
        self.rev += 1;
        Ok(())
    }
}

/// 重放用：某个工厂域名（可带 `@维度`）的当前修订。没有工厂线的宿主恒为 0，
/// 带工厂记录的日志因此拒绝开服，不会悄悄丢掉物品。
pub(in crate::authority) fn current_rev(st: &mut AuthorityState, name: &str) -> Result<u64> {
    let (_, dim) = split_qualified(name)?;
    st.in_dim(&dim, |st| st.factory.as_ref().map_or(0, FactoryHost::rev))
}

/// 重放用：重做一条工厂域记录并核对提交后的修订。
pub(in crate::authority) fn redo(
    st: &mut AuthorityState,
    name: &str,
    stage: &[u8],
    post_rev: u64,
) -> Result<()> {
    let (_, dim) = split_qualified(name)?;
    let stage = FactoryStage::decode(stage).map_err(|e| anyhow!("factory stage: {e}"))?;
    let rev = st.in_dim(&dim, |st| {
        // 重放发生在第一次推进之前：先按当前世界登记机器，差量才落得下。
        st.sync_factory()?;
        let host = st
            .factory
            .as_mut()
            .ok_or_else(|| anyhow!("no factory line to redo {name}"))?;
        host.commit(&stage)?;
        // 扣电由玩家差量恢复。窗口许可只属于当时那次在线会话，后续已获准的存取可独立重放。
        for entry in stage.ops() {
            if let Some(visit) = mw_mod_factory::frequency::Visit::logged(&entry.op) {
                host.close_frequency_window(visit.player);
            }
        }
        Ok::<_, anyhow::Error>(host.rev())
    })??;
    if rev != post_rev {
        bail!("domain {name} redone to revision {rev}");
    }
    Ok(())
}

/// 站点宿主的按钮查找：按页面当前内容核对按钮键。
pub(super) fn site_button(
    sim: &mw_runtime::World,
    pos: [i32; 3],
    key: &str,
) -> Option<mw_factory_host::SiteCommand> {
    let a = mw_packs::site_action(sim, pos, key)?;
    Some(mw_factory_host::SiteCommand {
        target: a.target.into_owned(),
        op: a.op.into_owned(),
        args: a.args.into_owned(),
    })
}
