//! 桌面每帧组装。把地形、管线与流体田接到同一个方块工场，旧界面沿用原调用方式。
use mw_items::ItemRegistry;
use mw_machine::{Dropped, Machine};
use mw_mod_fluidfield::WellSite;
use mw_mod_logistics::site::Buffers;
use mw_mod_logistics::site::FluidPipes;
use mw_mod_logistics::site::Pipes;
use mw_mod_machine::Workshop;
use mw_mod_power::site;
use mw_world::{BlockPos, BlockRegistry, World, WorldEvent};

/// 工业运行态：方块工场、井口、物品与流体管线。
pub struct Industry {
    /// 方块工场（机器、电网、批次）。
    pub shop: Workshop,
    carry: f64,
    /// 流体田井口；未启用时为空。
    pub wells: Option<WellSite>,
    /// 物品管线。
    pub pipes: Pipes,
    /// 流体管线。
    pub fluid_pipes: FluidPipes,
    /// 缓冲箱按拍排货。
    pub buffers: Buffers,
    /// 贴在机器或箱子面上的推送件。
    pub covers: mw_mod_logistics::site::Covers,
    /// 直插过滤、调节、分配、配方过滤方块。
    pub inline: mw_mod_logistics::site::Inline,
    /// 传送带与机械臂。
    pub conveyor: mw_mod_logistics::site::Conveyor,
    /// 给机器喂料、接成品的漏斗。
    pub(crate) feeders: mw_mod_logistics::site::Feeders,
    /// 工厂控制器。
    pub(crate) controllers: crate::controllers::Controllers,
    /// 使用方块的处理者，见 [`crate::UseHandler`]。
    uses: Vec<crate::UseHandler>,
    /// 配对远程站时已选中的第一端；不存档，命令按日志顺序重放时结果一致。
    pub(crate) pending_remote: Option<mw_world::BlockPos>,
    /// 最近一次使用方块的提示语键；单机客户端取走后显示，联机服务端不用。
    pub(crate) notice: Option<&'static str>,
}

impl Industry {
    /// 以方块表新建一个空工场。
    pub fn new(blocks: &dyn BlockRegistry) -> Result<Self, String> {
        let mut industry = Self::from_workshop(Workshop::new(blocks)?);
        industry.bind_blocks(blocks);
        Ok(industry)
    }

    /// 从方块表认出各种搬运件与控制器。
    pub(crate) fn bind_blocks(&mut self, blocks: &dyn BlockRegistry) {
        self.inline.bind_blocks(blocks);
        self.conveyor.bind_blocks(blocks);
        self.feeders.bind_blocks(blocks);
        self.controllers.bind_blocks(blocks);
    }

    /// 从调用方构造好的 [`Workshop`] 建立工业运行态。
    pub fn from_workshop(mut shop: Workshop) -> Self {
        let count = shop.items().len();
        let pipes = Pipes::new(&mut shop.factory, count);
        let fluid_pipes = FluidPipes::new(&mut shop.factory);
        let buffers = Buffers::new(&mut shop.factory);
        let covers = mw_mod_logistics::site::Covers::new(&mut shop.factory, count);
        let inline = mw_mod_logistics::site::Inline::new(&mut shop.factory, count);
        let conveyor = mw_mod_logistics::site::Conveyor::new(&mut shop.factory, count);
        let feeders = mw_mod_logistics::site::Feeders::new(&mut shop.factory, count);
        Self {
            shop,
            carry: 0.,
            wells: None,
            pipes,
            fluid_pipes,
            buffers,
            covers,
            inline,
            conveyor,
            feeders,
            controllers: Default::default(),
            uses: vec![
                crate::crank::HANDLER,
                crate::pump_drive::HANDLER,
                crate::pipe_cycle::HANDLER,
            ],
            pending_remote: None,
            notice: None,
        }
    }

    /// 处理者的 `act` 用它留下提示语键（取 [`mw_mod_factory`] 的 `USE_NOTICES` 表里的键）。
    pub fn set_notice(&mut self, key: &'static str) {
        self.notice = Some(key);
    }

    /// 取走最近一次使用方块留下的提示语键（语言文件里的键）。
    pub fn take_notice(&mut self) -> Option<&'static str> {
        self.notice.take()
    }

    pub(crate) fn handlers(&self) -> &[crate::UseHandler] {
        &self.uses
    }

    pub(crate) fn handlers_mut(&mut self) -> &mut Vec<crate::UseHandler> {
        &mut self.uses
    }

    /// 装上流体田井口。
    pub fn with_wells(mut self, seed: i64) -> Self {
        let names = self.shop.source_fluids();
        self.wells = Some(WellSite::install(&mut self.shop.factory, seed, names));
        self
    }

    /// 物品表。
    pub fn items(&self) -> &ItemRegistry {
        self.shop.items()
    }
    /// 按编号取流体登记键。
    pub fn fluid_key(&self, id: u32) -> Option<&str> {
        self.shop.fluid_key(id)
    }
    /// 工厂当前游戏时间（毫秒）。
    pub fn now_ms(&self) -> u64 {
        self.shop.now_ms()
    }

    /// 把世界事件交给工厂，返回退回的物品与流体。
    pub fn apply(&mut self, world: &World, events: &[WorldEvent]) -> Vec<Dropped> {
        // 部件只是换了外观（待机、运转）不是机器变化，别让机器当成拆了又放。
        let factory = &mut self.shop.factory;
        let events: Vec<WorldEvent> = events
            .iter()
            .filter(|e| {
                !matches!(**e, WorldEvent::BlockChanged { old, new, .. } if factory.is_look_swap(old, new))
            })
            .copied()
            .collect();
        site::apply(factory, world, &events)
    }

    /// 下一次 `pos` 处换机器方块时保留库存和设置，供原地换档。
    pub fn keep_on_swap(&mut self, pos: BlockPos) {
        self.shop.factory.machines.keep_on_swap(pos);
    }

    /// 按秒推进工业时钟。
    pub fn tick(&mut self, dt: f32) {
        if !dt.is_finite() || dt < 0.0 {
            return;
        }
        let next_carry = self.carry + f64::from(dt) * 1000.0;
        if !next_carry.is_finite() || next_carry < 0.0 {
            return;
        }
        let whole = next_carry.floor();
        if whole >= u64::MAX as f64 {
            eprintln!("工业时钟推进失败：时间增量溢出");
            return;
        }
        let ms = whole as u64;
        if self.now_ms().checked_add(ms).is_none() {
            eprintln!("工业时钟推进失败：游戏时钟溢出");
            return;
        }
        self.carry = next_carry - whole;
        if let Some(w) = &self.wells {
            w.settle_to(self.now_ms().saturating_add(ms));
        }
        if let Err(err) = self.advance_shop(ms) {
            eprintln!("工业时钟推进失败：{err}");
        }
    }

    /// 游戏里推进机器：缺电时按档位让路、同档轮流开工。
    pub fn advance_shop(&mut self, ms: u64) -> Result<(), &'static str> {
        self.advance_shop_scheduled(ms, None, |_| {})
    }

    /// 同 [`Self::advance_shop`]，可用宿主给的线程池，`phase` 记录子阶段耗时。
    pub fn advance_shop_scheduled(
        &mut self,
        ms: u64,
        pool: Option<&mw_runtime::SimPool>,
        phase: impl FnMut(&'static str) + Send,
    ) -> Result<(), &'static str> {
        self.shop.factory.plant.set_fair_turns(true);
        self.power_conveyor();
        self.shop.advance_scheduled(ms, pool, phase)
    }

    /// 电网第 `index` 条链路的种类，机器窗口用它区分线缆、端站与远程链路的过载。
    pub fn link_kind(&self, index: usize) -> Option<mw_power::LinkKind> {
        self.shop
            .factory
            .plant
            .grid()
            .spec()
            .links
            .get(index)
            .map(|l| l.kind)
    }

    /// 只读访问指定位置的机器，没有则返回 `None`。
    pub fn read_machine<R>(&self, pos: BlockPos, f: impl FnOnce(&Machine) -> R) -> Option<R> {
        self.shop.read_machine(pos, f)
    }
    /// 只读访问指定位置的机器。
    pub fn with_machine<R>(
        &mut self,
        pos: BlockPos,
        f: impl FnOnce(&mut Machine) -> R,
    ) -> Option<R> {
        self.shop.with_machine(pos, f)
    }
    /// 可变访问指定位置的机器。
    pub fn add_fuel(&mut self, pos: BlockPos, key: &str, n: u32) -> u32 {
        let Some(id) = self.shop.items().id(key) else {
            return 0;
        };
        site::insert_fuel(&mut self.shop.factory, pos, id.0, n)
    }
    /// 向指定位置的发电机加燃料，返回实际加入的数量。
    pub fn is_machine(&self, pos: BlockPos) -> bool {
        self.shop.is_machine(pos)
    }

    /// Whether an in-line grid meter stands at `pos`.
    pub fn is_meter(&self, pos: BlockPos) -> bool {
        self.shop.factory.cables.is_meter_at(pos)
    }
}
