//! 方块工场。配方、加工状态和工厂时钟归工场所有，设备和管线在同一工厂内推进。
mod choices;
use mw_content::default_items;
use mw_content::Content;
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_machine::{Factory, Machine, Plant, Recipe};
use mw_power::{FlowAllocator, Grid, GridSpec};
use mw_world::{BlockPos, BlockRegistry};

/// 一个机器一次最多自动排的批数。
const AUTO_BATCHES: u64 = 1_000;

/// 桌面和无窗口方块模拟共用的加工现场，按世界的方块注册顺序解析配方。
pub struct Workshop {
    /// 电力与管线接入同一份工厂。
    pub factory: Factory,
    content: Content,
    chem: Content,
    choices: std::sync::Arc<mw_machine::OrderSelector>,
    items: ItemRegistry,
}

impl Workshop {
    /// 安装基础和化工配方，内容校验失败时不创建现场。
    pub fn new(blocks: &dyn BlockRegistry) -> Result<Self, String> {
        let (items, recipes): (ItemRegistry, RecipeRegistry) =
            default_items().map_err(|e| format!("物品表：{e:?}"))?;
        Self::with_catalog(blocks, items, &recipes)
    }

    /// 用调用方装配好的物品与配方表建立工场，避免强行拉入未启用的扩展表。
    pub fn with_catalog(
        blocks: &dyn BlockRegistry,
        items: ItemRegistry,
        recipes: &RecipeRegistry,
    ) -> Result<Self, String> {
        let mut content = Content::load(&items, recipes, blocks).map_err(|e| e.0)?;
        let mut factory = Factory::new(Plant::new(
            Grid::new(GridSpec::default()),
            Box::new(FlowAllocator),
        ));
        let mut chem = Content::load_chem(&items, recipes, blocks).map_err(|e| e.0)?;
        // 机器壳的行为映射：方块表里没有的壳跳过，不影响只装旧方块的宿主。
        let mut shell = Content::load_shell(&items, recipes, blocks).map_err(|e| e.0)?;
        content.install(&mut factory);
        chem.install(&mut factory);
        shell.install(&mut factory);
        let mut shell_chem = Content::load_shell_chem(&items, recipes, blocks).map_err(|e| e.0)?;
        shell_chem.install(&mut factory);
        // 电力分片：已登记的燃料发电机接入同一电网。
        Content::load_power_shard(&items, recipes, blocks)
            .map_err(|e| e.0)?
            .install(&mut factory);
        let choices = choices::Choices::new([&mut content, &mut chem, &mut shell, &mut shell_chem]);
        Ok(Self {
            factory,
            content,
            chem,
            choices: std::sync::Arc::new(move |_, machine| choices.order(machine)),
            items,
        })
    }

    /// 用流体稳定名称为外部供料闸门建立索引。
    pub fn source_fluids(&self) -> std::collections::BTreeMap<u32, String> {
        ["water", "crude_oil", "light_gas"]
            .into_iter()
            .filter_map(|k| self.chem.fluid_id(k).map(|id| (id, k.to_string())))
            .collect()
    }

    /// 当前世界的物品表。
    pub fn items(&self) -> &ItemRegistry {
        &self.items
    }

    /// 流体编号对应的键，例如 `water`。
    pub fn fluid_key(&self, id: u32) -> Option<&str> {
        self.content
            .fluid_key(id)
            .or_else(|| self.chem.fluid_key(id))
    }

    /// 将存档中的流体名称还原为当前工场的编号。
    pub fn fluid_id(&self, key: &str) -> Option<u32> {
        self.content
            .fluid_id(key)
            .or_else(|| self.chem.fluid_id(key))
    }

    /// 现场游戏时钟，单位毫秒。
    pub fn now_ms(&self) -> u64 {
        self.factory.plant.now_ms()
    }

    /// 按机器创建时绑定的方块类型和当前库存排产。推进期间无需访问地形。
    pub fn advance(&mut self, ms: u64) -> Result<(), &'static str> {
        let target = self.now_ms().checked_add(ms).ok_or("游戏时钟溢出")?;
        self.factory.tick_with_orders(target, self.choices.as_ref())
    }

    /// 在宿主预算内跑完整事件循环。共享端口的交接仍在阶段屏障处按顺序发生。
    pub fn advance_scheduled(
        &mut self,
        ms: u64,
        pool: Option<&mw_runtime::SimPool>,
        phase: impl FnMut(&'static str) + Send,
    ) -> Result<(), &'static str> {
        let target = self.now_ms().checked_add(ms).ok_or("游戏时钟溢出")?;
        // 连续推进的短区间和上次只有少量申请的现场不必先付一次线程池往返。
        // 实际结算仍会核验条件，突发补货也能通过 par 分派大批次。
        let plant = &self.factory.plant;
        let small = pool.is_some()
            && (plant.local_window()
                || plant.can_defer_step(ms)
                || plant.flows().loads.len() < 1536);
        let run = |par| {
            self.factory
                .tick_indexed(target, &Pages(par), &self.choices, phase)
        };
        match pool {
            Some(pool) if small => run(pool.par()),
            Some(pool) => pool.install(|| run(pool.par())),
            None => run(mw_runtime::Par::serial()),
        }
    }

    /// 在同一个线程预算中读取全量快照或更新增量镜像。
    pub fn production_pages(
        pool: Option<&mw_runtime::SimPool>,
    ) -> impl mw_power::PageExecutor + '_ {
        Pages(pool.map_or_else(mw_runtime::Par::serial, mw_runtime::SimPool::par))
    }

    /// 在货运交接时刻切开推进，交接后立即唤醒可能缺料或堵塞的普通事件路径。
    pub fn advance_regions(
        &mut self,
        ms: u64,
        pool: Option<&mw_runtime::SimPool>,
        freight: &mut mw_machine::RegionalFreight,
    ) -> Result<(), &'static str> {
        let target = self.now_ms().checked_add(ms).ok_or("游戏时钟溢出")?;
        while let Some(next) = freight.next_ms().filter(|&t| t <= target) {
            self.advance_scheduled(
                next.checked_sub(self.now_ms()).ok_or("遗漏货运交接")?,
                pool,
                |_| {},
            )?;
            freight.exchange(&mut self.factory.plant)?;
            if self.factory.plant.district_stats().is_none() {
                self.advance_scheduled(0, pool, |_| {})?;
            }
            if next == target {
                return Ok(());
            }
        }
        self.advance_scheduled(target - self.now_ms(), pool, |_| {})
    }

    /// 向复用的缓冲区读取所有机器的生产计数。读取期间外部端口应停止写入。
    pub fn read_production_into(
        &self,
        input: ItemId,
        output: ItemId,
        pool: Option<&mw_runtime::SimPool>,
        rows: &mut Vec<mw_machine::ProductionRow>,
    ) {
        let par = pool.map_or_else(mw_runtime::Par::serial, mw_runtime::SimPool::par);
        self.factory
            .plant
            .read_production_into(input, output, &Pages(par), rows);
    }

    /// 该位置有机器就以只读方式借给 `f`，没有则返回 `None`。
    pub fn read_machine<R>(&self, pos: BlockPos, f: impl FnOnce(&Machine) -> R) -> Option<R> {
        let id = self.factory.machines.machine_at(pos)?;
        let machine = self.factory.plant.machine(id);
        Some(f(&machine))
    }

    /// 该位置有机器就借给 `f`，没有则返回 `None`。
    pub fn with_machine<R>(
        &mut self,
        pos: BlockPos,
        f: impl FnOnce(&mut Machine) -> R,
    ) -> Option<R> {
        let id = self.factory.machines.machine_at(pos)?;
        let mut machine = self.factory.plant.machine_mut(id);
        Some(f(&mut machine))
    }

    /// 位置上是否存在可用机器。
    pub fn is_machine(&self, pos: BlockPos) -> bool {
        self.factory.machines.machine_at(pos).is_some()
    }
}

use mw_items::ItemId as Item;
use mw_machine::{ItemId, ItemNames, MachinesSave, PowerSave};
use mw_runtime::{load_all, save_all, StateStore, StoreError};

struct Names<'a>(&'a ItemRegistry);

impl ItemNames for Names<'_> {
    fn name(&self, id: ItemId) -> Option<String> {
        ((id as usize) < self.0.len()).then(|| self.0.get(Item(id)).key.clone())
    }

    fn id(&self, name: &str) -> Option<ItemId> {
        self.0.id(name).map(|i| i.0)
    }
}

impl Workshop {
    /// 按名称和方块坐标保存加工状态与发电机、电池的旧存档域。
    pub fn save_blocks(&mut self, store: &mut dyn StateStore) -> Vec<(String, StoreError)> {
        let names = Names(&self.items);
        let machines = MachinesSave {
            factory: &mut self.factory,
            names: &names,
        };
        // 两个域各借一次工厂：先存机器，再存电力。
        let mut failed = save_all(store, &[&machines]);
        let power = PowerSave {
            factory: &mut self.factory,
        };
        failed.extend(save_all(store, &[&power]));
        failed
    }
    /// 区块加载之前读取旧域，等待相应的方块到位。
    pub fn load_blocks(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let names = Names(&self.items);
        let mut machines = MachinesSave {
            factory: &mut self.factory,
            names: &names,
        };
        let mut problems = load_all(store, &mut [&mut machines]);
        let mut power = PowerSave {
            factory: &mut self.factory,
        };
        problems.extend(load_all(store, &mut [&mut power]));
        problems
    }
}

struct Pages<'a>(mw_runtime::Par<'a>);

impl mw_power::PageExecutor for Pages<'_> {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        size: usize,
        f: F,
    ) {
        self.0.fixed_pages(data, size, f);
    }

    fn generate<T: Send, F: Fn(usize) -> T + Send + Sync>(
        &self,
        len: usize,
        size: usize,
        f: F,
    ) -> Vec<T> {
        self.0.generate(len, size, f)
    }

    fn join<A: Send, B: Send>(
        &self,
        left: impl FnOnce() -> A + Send,
        right: impl FnOnce() -> B + Send,
    ) -> (A, B) {
        self.0.pair(left, right)
    }
}
