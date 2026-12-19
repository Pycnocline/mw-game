//! 桌面每帧组装。把地形、管线与流体田接到同一个方块工场，旧界面沿用原调用方式。
use crate::fluid_pipes::FluidPipes;
use crate::pipes::Pipes;
use mw_items::ItemRegistry;
use mw_machine::{Dropped, Machine};
use mw_mod_fluidfield::WellSite;
use mw_mod_machine::Workshop;
use mw_mod_power::site;
use mw_world::{BlockPos, BlockRegistry, World, WorldEvent};

pub struct Industry {
    pub(crate) shop: Workshop,
    carry: f64,
    pub(crate) wells: Option<WellSite>,
    pub(crate) pipes: Pipes,
    pub(crate) fluid_pipes: FluidPipes,
}

impl Industry {
    pub fn new(blocks: &dyn BlockRegistry) -> Result<Self, String> {
        Ok(Self::from_workshop(Workshop::new(blocks)?))
    }

    /// 从调用方构造好的 [`Workshop`] 建立工业运行态。
    pub(crate) fn from_workshop(mut shop: Workshop) -> Self {
        let count = shop.items().len();
        let pipes = Pipes::new(&mut shop.factory, count);
        let fluid_pipes = FluidPipes::new(&mut shop.factory);
        Self {
            shop,
            carry: 0.,
            wells: None,
            pipes,
            fluid_pipes,
        }
    }

    pub fn with_wells(mut self, seed: i64) -> Self {
        let names = self.shop.source_fluids();
        self.wells = Some(WellSite::install(&mut self.shop.factory, seed, names));
        self
    }

    pub fn items(&self) -> &ItemRegistry {
        self.shop.items()
    }
    pub fn fluid_key(&self, id: u32) -> Option<&str> {
        self.shop.fluid_key(id)
    }
    pub fn now_ms(&self) -> u64 {
        self.shop.now_ms()
    }

    pub fn apply(&mut self, world: &World, events: &[WorldEvent]) -> Vec<Dropped> {
        site::apply(&mut self.shop.factory, world, events)
    }

    pub fn tick(&mut self, world: &World, dt: f32) {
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
        if let Err(err) = self.shop.advance(world, ms) {
            eprintln!("工业时钟推进失败：{err}");
        }
    }

    /// 只读访问指定位置的机器，没有则返回 `None`。
    pub fn read_machine<R>(&self, pos: BlockPos, f: impl FnOnce(&Machine) -> R) -> Option<R> {
        self.shop.read_machine(pos, f)
    }
    pub fn with_machine<R>(
        &mut self,
        pos: BlockPos,
        f: impl FnOnce(&mut Machine) -> R,
    ) -> Option<R> {
        self.shop.with_machine(pos, f)
    }
    pub fn add_fuel(&mut self, pos: BlockPos, key: &str, n: u32) -> u32 {
        let Some(id) = self.shop.items().id(key) else {
            return 0;
        };
        site::insert_fuel(&mut self.shop.factory, pos, id.0, n)
    }
    pub fn is_machine(&self, pos: BlockPos) -> bool {
        self.shop.is_machine(pos)
    }
}
