//! 窗口操作：工厂域的只读视图与差量应用。
//!
//! [`FactoryView`] 回答 `mw-mod-factory` 的核对（机器还能收多少、输出口有多少、油箱还能加多少），
//! [`FactoryState::apply_stage`] 把已核对的差量原样落到机器与发电机上，单机与服务端共用。

use crate::FactoryState;
use mw_mod_factory::{parse_lane, parse_switch, parse_valve, FactoryRead, FactoryStage, Kind};
use mw_mod_powerplant::Kind as PlantKind;
use mw_world::BlockPos;

fn at(pos: [i32; 3]) -> BlockPos {
    BlockPos::new(pos[0], pos[1], pos[2])
}

/// 物品名在工厂物品表里的编号；带 `base:` 前缀的名字按去前缀处理，与单机命令一致。
fn item_id(state: &FactoryState, item: &str) -> Option<u32> {
    let key = item.strip_prefix("base:").unwrap_or(item);
    state.industry.items().id(key).map(|id| id.0)
}

/// 工厂的只读视图：宿主传入当前工厂域修订。
pub struct FactoryView<'a> {
    state: &'a FactoryState,
    rev: u64,
}

impl<'a> FactoryView<'a> {
    /// 以工厂状态和域修订构造视图。
    pub fn new(state: &'a FactoryState, rev: u64) -> Self {
        Self { state, rev }
    }
}

impl FactoryRead for FactoryView<'_> {
    fn frequency_chest(&self, id: u32) -> bool {
        self.state.frequencies.is_chest(mw_world::BlockId(id))
    }

    fn frequency(&self, v: mw_mod_factory::frequency::Visit<'_>) -> Option<u8> {
        self.state.frequencies.check(v, self.state.industry.items())
    }

    fn rev(&self) -> u64 {
        self.rev
    }

    fn offers(&self, pos: [i32; 3], recipe: Option<u32>) -> bool {
        let shop = &self.state.industry.shop;
        let pos = at(pos);
        shop.is_machine(pos)
            && recipe.is_none_or(|id| shop.recipes_at(pos).iter().any(|r| r.id == id))
    }

    fn usable(&self, pos: [i32; 3]) -> bool {
        let s = &self.state;
        s.camera_at(at(pos)).is_some() || s.monitor_at(at(pos)) || s.industry.usable(at(pos))
    }

    fn route_desk(&self, pos: [i32; 3]) -> bool {
        self.state.industry.pipes().accepts_orders(at(pos))
    }

    fn disk_program(&self, pos: [i32; 3], source: Option<&[u8]>) -> Option<Vec<u8>> {
        self.state.industry.disk_program(at(pos), source)
    }

    fn machine_block(&self, pos: [i32; 3]) -> Option<u32> {
        let block = self
            .state
            .industry
            .read_machine(at(pos), |m| m.recipe_block());
        Some(block.flatten()?.0)
    }

    fn specimen(&self, pos: [i32; 3], female: Option<bool>) -> Option<(String, Vec<u8>)> {
        self.state.sites.as_ref()?.specimen(at(pos), female)
    }

    fn configurable(&self, pos: [i32; 3], spec: &str) -> bool {
        if let Some(op) = spec.strip_prefix(mw_mod_factory::SPECIMEN_LOG) {
            let sites = self.state.sites.as_ref();
            return sites.is_some_and(|s| s.specimen_ready(at(pos), op));
        }
        if let Some(fine) = crate::label_spec::pipe_spec(spec) {
            return fine && self.state.is_conduit(at(pos));
        }
        if let Some(key) = spec.strip_prefix(crate::SITE_SPEC) {
            let sites = self.state.sites.as_ref();
            return sites.is_some_and(|s| s.pressable(at(pos), key));
        }
        if parse_switch(spec).is_some() {
            return self.state.plant.site.switch(at(pos)).is_some();
        }
        if let Some(route) = parse_lane(spec) {
            return route <= mw_mod_seaport::MAX_ROUTE && self.state.dock_view(at(pos)).is_some();
        }
        if parse_valve(spec).is_some() {
            let kind = self.state.powerplants.kind_at(at(pos));
            return matches!(
                kind,
                Some(PlantKind::Turbine | PlantKind::Pool | PlantKind::GrandTurbine)
            );
        }
        if mw_mod_factory::parse_charge(spec).is_some() {
            return self.state.storage.charges_from_any(at(pos)).is_some();
        }
        if mw_mod_camera::parse_spec(spec).is_some() {
            return self.state.camera_configurable(at(pos), spec);
        }
        self.state.industry.configurable(at(pos), spec)
    }

    fn cover_at(&self, pos: [i32; 3], face: u8) -> Option<String> {
        self.state.industry.cover_item_at(at(pos), face)
    }

    fn room(&self, kind: Kind, pos: [i32; 3], item: &str) -> Option<u32> {
        if matches!(
            kind,
            Kind::Choose | Kind::Use | Kind::Configure | Kind::Upgrade
        ) {
            return None; // 选配方不看库存，由 `offers` 判断
        }
        let id = item_id(self.state, item)?;
        let ind = &self.state.industry;
        if kind == Kind::Insert {
            let key = item.strip_prefix("base:").unwrap_or(item);
            let sites = self.state.sites.as_ref();
            if let Some(n) = sites.and_then(|s| s.room_for(at(pos), key)) {
                return Some(n);
            }
        }
        if kind == Kind::Take {
            let sites = self.state.sites.as_ref();
            if let Some(n) = sites.and_then(|s| s.tray_count(at(pos), id)) {
                return Some(n);
            }
        }
        match kind {
            Kind::Insert => ind.read_machine(at(pos), |m| m.input.space(id)),
            Kind::Take => ind.read_machine(at(pos), |m| m.output.count(id)),
            Kind::Withdraw => ind.read_machine(at(pos), |m| m.input.count(id)),
            Kind::Choose | Kind::Use | Kind::Configure | Kind::Upgrade => None,
            Kind::Fuel => {
                let gen = ind.generator_status(at(pos))?;
                let each = gen.fuel_items.iter().find(|(i, _)| *i == id)?.1;
                if gen.free || each == 0 {
                    return None;
                }
                let room = gen.fuel_cap.saturating_sub(gen.fuel) / each;
                Some(u32::try_from(room).unwrap_or(u32::MAX))
            }
        }
    }
}

impl FactoryState {
    /// 把已核对的差量落到机器与发电机上，返回每条操作的实际件数（与差量同序）。
    /// 差量来自对同一状态的核对，件数应当全部到位；对不上时返回错误，已落的部分保留，
    /// 由宿主按错误处理（重放时视为日志与存档不一致）。
    pub fn apply_stage(&mut self, stage: &FactoryStage) -> Result<Vec<u32>, String> {
        let mut done = Vec::with_capacity(stage.ops().len());
        for a in stage.ops() {
            let op = &a.op;
            if op.kind == Kind::Upgrade {
                // 只记下“这格马上换方块”，方块由宿主写进世界。
                self.industry.keep_on_swap(at(op.pos));
                done.push(1);
                continue;
            }
            if op.kind == Kind::Use {
                let pos = at(op.pos);
                let watched = self.rotate_camera(pos)? || self.cycle_monitor(pos)?;
                if !watched && !self.industry.use_block(pos) {
                    return Err(format!("{:?} 处的方块不响应使用", op.pos));
                }
                done.push(1);
                continue;
            }
            if op.kind == Kind::Configure {
                if op.item.starts_with(mw_mod_factory::frequency::RECORD) {
                    let visit =
                        mw_mod_factory::frequency::Visit::logged(op).ok_or("同频日志无效")?;
                    self.frequencies.apply(visit, self.industry.items())?;
                    done.push(1);
                    continue;
                }
                if let Some(Some(toward)) = crate::parse_arrow(&op.item) {
                    self.point_arrow(at(op.pos), toward);
                    done.push(1);
                    continue;
                }
                if self.queue_label(at(op.pos), &op.item) {
                    done.push(1);
                    continue;
                }
                if let Some(key) = op.item.strip_prefix(crate::SITE_SPEC) {
                    let sites = self.sites.as_mut().ok_or("工厂线没有装配站点")?;
                    sites.press(at(op.pos), key)?;
                    done.push(1);
                    continue;
                }
                if let Some(spec) = op.item.strip_prefix(mw_mod_factory::SPECIMEN_LOG) {
                    let sites = self.sites.as_mut().ok_or("工厂线没有装配站点")?;
                    sites.apply_specimen(at(op.pos), spec)?;
                    done.push(1);
                    continue;
                }
                if let Some(on) = parse_switch(&op.item) {
                    if !self.set_plant_switch(at(op.pos), on) {
                        return Err(format!("{:?} 处不是厂房里的控制柜", op.pos));
                    }
                    done.push(1);
                    continue;
                }
                if let Some(route) = parse_lane(&op.item) {
                    if !self.set_dock_route(at(op.pos), route) {
                        return Err(format!("{:?} 处不是港口调度台，或航线号太大", op.pos));
                    }
                    done.push(1);
                    continue;
                }
                if let Some(ml_s) = parse_valve(&op.item) {
                    if !self.powerplants.set_valve(at(op.pos), ml_s) {
                        return Err(format!("{:?} 处不是汽轮机或大堆芯", op.pos));
                    }
                    done.push(1);
                    continue;
                }
                if let Some(any) = mw_mod_factory::parse_charge(&op.item) {
                    let factory = &mut self.industry.shop.factory;
                    if !self.storage.set_charge_from_any(factory, at(op.pos), any) {
                        return Err(format!("{:?} 处不是成形的储能阵列", op.pos));
                    }
                    done.push(1);
                    continue;
                }
                if mw_mod_camera::parse_spec(&op.item).is_some() {
                    self.camera_configure(at(op.pos), &op.item)?;
                    done.push(1);
                    continue;
                }
                self.industry.configure(at(op.pos), &op.item)?;
                done.push(1);
                continue;
            }
            if op.kind == Kind::Choose {
                let choice = mw_mod_factory::parse_recipe(&op.item).ok_or("配方编码不对")?;
                self.industry.set_machine_recipe(at(op.pos), choice)?;
                done.push(1);
                continue;
            }
            let id = item_id(self, &op.item).ok_or_else(|| format!("未知物品 {}", op.item))?;
            if op.kind == Kind::Take {
                let sites = self.sites.as_mut();
                if let Some(n) = sites.and_then(|s| s.tray_take(at(op.pos), id, op.n)) {
                    if n != op.n {
                        return Err(format!("{:?} 实际 {n} 件，差量记 {}", op.pos, op.n));
                    }
                    done.push(n);
                    continue;
                }
            }
            if op.kind == Kind::Insert {
                let key = op.item.strip_prefix("base:").unwrap_or(&op.item);
                if let Some(sites) = &mut self.sites {
                    if sites.store(at(op.pos), key, op.n)? {
                        done.push(op.n);
                        continue;
                    }
                }
            }
            let n = match op.kind {
                Kind::Insert => self
                    .industry
                    .with_machine(at(op.pos), |m| m.input.insert(id, op.n)),
                Kind::Take => self
                    .industry
                    .with_machine(at(op.pos), |m| m.output.extract(id, op.n)),
                Kind::Withdraw => self
                    .industry
                    .with_machine(at(op.pos), |m| m.input.extract(id, op.n)),
                Kind::Fuel => {
                    let key = op.item.strip_prefix("base:").unwrap_or(&op.item);
                    Some(self.industry.add_fuel(at(op.pos), key, op.n))
                }
                Kind::Choose | Kind::Use | Kind::Configure | Kind::Upgrade => {
                    unreachable!("选配方、使用与设置已在上面处理")
                }
            }
            .ok_or_else(|| format!("{:?} 处没有机器", op.pos))?;
            if n != op.n {
                return Err(format!("{:?} 实际 {n} 件，差量记 {}", op.pos, op.n));
            }
            done.push(n);
        }
        Ok(done)
    }
}
