//! 站点经贴着它的流体入口取流体：要多少抽多少，满了就停，正经机器的料不动。
//!
//! 手算：站点存 8,000 毫升；入口里有 6,000 时全部进去；再补 5,000 时只收 2,000，入口剩 3,000。
//! 两座共用一个入口，每次来 3,000：先给靠前的，下次给缺得多的，各得 3,000。

use mw_factory_host::{FactoryState, SiteBinding};
use mw_mod_logistics::site::Containers;
use mw_runtime::sites::supply_link::Piped;
use mw_runtime::sites::{parse, Site, SiteViews, Sites};
use mw_runtime::{BuildError, Builder, Module, ModuleSet};
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};
use std::num::NonZeroU64;

/// 存温水的测试站点，值是现有毫升数。
#[derive(Clone)]
struct Vat(u32);

#[derive(Clone)]
struct VatView(u32);

const VAT_ML: u32 = 8_000;
const BLOCK: &str = "test:vat";

impl Piped for VatView {
    fn thirst(&self) -> Option<(&'static str, u32)> {
        (self.0 < VAT_ML).then(|| ("warm_water", VAT_ML - self.0))
    }
}

impl Site for Vat {
    const ID: &'static str = "base:test_vat";
    type View = VatView;
    fn place(_: &[&str]) -> Result<Self, String> {
        Ok(Self(0))
    }
    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match (op, args) {
            ("pour", ["warm_water", n]) => self.0 += parse::<u32>(n)?,
            _ => return Err("不认识的操作".into()),
        }
        Ok(Vec::new())
    }
    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        None
    }
    fn advance(&mut self, _: u64, _: u64, _: u64) -> bool {
        false
    }
    fn view(&self) -> VatView {
        VatView(self.0)
    }
    fn encode(&self) -> Vec<u8> {
        self.0.to_le_bytes().to_vec()
    }
    fn decode(b: &[u8]) -> Result<Self, String> {
        b.try_into()
            .map(|b| Self(u32::from_le_bytes(b)))
            .map_err(|_| "长度错误".into())
    }
}

struct VatModule;
impl Module for VatModule {
    fn id(&self) -> &'static str {
        Vat::ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(Sites::<Vat>::new(b.seed()))
    }
}

const VAT: BlockPos = BlockPos::new(4, 4, 8);
/// 和 `VAT` 共用一个入口的另一座。
const TWIN: BlockPos = BlockPos::new(6, 4, 8);
const PORT: BlockPos = BlockPos::new(5, 4, 8);
const STILL: BlockPos = BlockPos::new(3, 4, 8);

struct Shop {
    state: FactoryState,
}

impl Shop {
    fn open(vats: &[BlockPos]) -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS.into_iter().chain([BLOCK]) {
            reg.register(BlockDef::solid(name, 0)).unwrap();
        }
        let (items, recipes) = mw_content::default_items().unwrap();
        let (mut state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut modules = ModuleSet::new();
        modules.add(VatModule);
        let binding = SiteBinding {
            block: BLOCK,
            target: Vat::ID,
            place_args: "",
        };
        state.install_sites(&modules, &[binding], &reg).unwrap();
        let sites = state.sites.as_mut().unwrap();
        sites.watch_fluid::<VatView>(Vat::ID);
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.drain_events();
        let vats = vats.iter().map(|&pos| (pos, BLOCK));
        for (pos, name) in vats.chain([(PORT, "base:port_fluid_in_t4"), (STILL, "base:still_t1")]) {
            world.set_block(pos, reg.lookup(name).unwrap());
        }
        let events = world.drain_events();
        let mut chests = Containers::new(&reg, 64);
        state.on_events_with_chests(&world, &events, &events, &mut chests);
        Self { state }
    }

    fn pour(&mut self, pos: BlockPos, ml: u32) {
        let warm = self.state.industry.shop.fluid_id("warm_water").unwrap();
        let put = self.state.industry.with_machine(pos, |m| {
            m.tanks_in[0].write().unwrap().fill(warm, ml).unwrap()
        });
        assert_eq!(put, Some(ml));
    }

    fn held(&mut self, pos: BlockPos) -> u32 {
        self.state
            .industry
            .with_machine(pos, |m| {
                let tank = m.tanks_in[0].read().unwrap();
                tank.contents().map_or(0, |(_, n)| n)
            })
            .unwrap()
    }

    fn warm(&self, vat: BlockPos) -> u32 {
        let sites = self.state.sites.as_ref().unwrap();
        let views = sites.snapshot::<SiteViews<VatView>>().unwrap();
        let at = mw_runtime::BlockPos::new(vat.x, vat.y, vat.z);
        views.get(&at).unwrap().0
    }
}

#[test]
fn a_port_beside_the_site_fills_it_and_machines_keep_their_own() {
    let mut f = Shop::open(&[VAT]);
    f.pour(PORT, 6_000);
    f.pour(STILL, 1_000);
    f.state.advance(100).unwrap();
    assert_eq!((f.warm(VAT), f.held(PORT)), (6_000, 0));
    f.pour(PORT, 5_000);
    f.state.advance(100).unwrap();
    assert_eq!((f.warm(VAT), f.held(PORT)), (8_000, 3_000));
    f.state.advance(100).unwrap();
    assert_eq!((f.warm(VAT), f.held(PORT)), (8_000, 3_000));
    // 蒸馏釜没有电，料还在它自己的罐里。
    assert_eq!(f.held(STILL), 1_000);
}

#[test]
fn sites_sharing_a_port_take_turns_by_need() {
    let mut f = Shop::open(&[VAT, TWIN]);
    f.pour(PORT, 3_000);
    f.state.advance(100).unwrap();
    assert_eq!((f.warm(VAT), f.warm(TWIN)), (3_000, 0));
    f.pour(PORT, 3_000);
    f.state.advance(100).unwrap();
    assert_eq!((f.warm(VAT), f.warm(TWIN)), (3_000, 3_000));
}
