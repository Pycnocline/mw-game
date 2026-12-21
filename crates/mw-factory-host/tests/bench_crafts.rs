//! 箱子泵：站点排“取料出货”，宿主在箱子里原子地办掉。用一个只会排单的假系统验证。
//! 期望值手算：每单 copper_ore 2 件出 coal 1 件。

use mw_factory_host::FactoryState;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_mod_logistics::site::Containers;
use mw_runtime::sites::craft_link::{CraftRequest, CraftRequests};
use mw_runtime::{BuildError, Builder, Context, Module, ModuleSet, System, Wake};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const BENCH: BlockPos = BlockPos::new(2, 4, 8);
const CHEST: BlockPos = BlockPos::new(3, 4, 8);

const ID: &str = "base:test_bench";

/// 一张待办单：`order` 命令排上，`crafted` 答复撤掉。
#[derive(Clone, Default)]
struct Fake {
    pending: Option<u32>,
    done: u32,
}

#[derive(Clone)]
struct View {
    pending: Option<u32>,
    done: u32,
}

impl CraftRequests for View {
    fn craft_requests(&self) -> Vec<CraftRequest> {
        self.pending
            .map(|batch| CraftRequest {
                pos: mw_runtime::BlockPos::new(BENCH.x, BENCH.y, BENCH.z),
                chest: mw_runtime::BlockPos::new(CHEST.x, CHEST.y, CHEST.z),
                inputs: vec![("copper_ore".into(), 2)],
                output: ("coal".into(), 1),
                batch,
            })
            .into_iter()
            .collect()
    }
}

impl System for Fake {
    type Snapshot = View;
    fn name(&self) -> &'static str {
        ID
    }
    fn first_wake(&self) -> Wake {
        Wake::Idle
    }
    fn wake_after_command(&self, _: u64) -> Option<Wake> {
        Some(Wake::Idle)
    }
    fn tick(&mut self, _: &mut Context<'_>) -> Wake {
        Wake::Idle
    }
    fn command(&mut self, _: u64, bytes: &[u8]) -> Result<Vec<u8>, String> {
        let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
        match text.split_ascii_whitespace().next() {
            Some("order") => self.pending = Some(1),
            Some("crafted") if self.pending.is_some() => {
                self.pending = None;
                self.done += 1;
            }
            _ => return Err("不认识".into()),
        }
        Ok(Vec::new())
    }
    fn snapshot(&self) -> View {
        View {
            pending: self.pending,
            done: self.done,
        }
    }
    fn save(&self) -> Vec<u8> {
        Vec::new()
    }
    fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
        Ok(Self::default())
    }
}

struct FakeModule;
impl Module for FakeModule {
    fn id(&self) -> &'static str {
        ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(Fake::default())
    }
}

struct Rig {
    world: World,
    state: FactoryState,
    chests: Containers,
}

impl Rig {
    fn new() -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        let (items, recipes) = mw_content::default_items().unwrap();
        let (mut state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut set = ModuleSet::new();
        set.add(FakeModule);
        state.install_sites(&set, &[], &reg).unwrap();
        state.sites.as_mut().unwrap().watch_crafts::<View>(ID);
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.set_block(CHEST, reg.lookup("base:chest").unwrap());
        let chests = Containers::new(&reg, 64);
        Self {
            world,
            state,
            chests,
        }
    }

    fn order(&mut self) {
        let sites = self.state.sites.as_mut().unwrap();
        sites.command(ID, "order", BENCH, "").unwrap();
    }

    fn item(&self, key: &str) -> u32 {
        self.state.industry.items().id(key).unwrap().0
    }

    fn chest(&mut self) -> std::sync::Arc<std::sync::RwLock<mw_logistics::store::Chest>> {
        self.chests.chest_at(&self.world, CHEST).unwrap()
    }

    fn put(&mut self, key: &str, count: u32) {
        let item = self.item(key);
        let c = self.chest();
        assert_eq!(c.write().unwrap().give(Stack { item, count }), count);
    }

    fn count(&mut self, key: &str) -> u32 {
        let item = self.item(key);
        self.chest().read().unwrap().count_of(item)
    }

    fn craft(&mut self) -> usize {
        self.state.craft_sites(&self.world, &mut self.chests)
    }

    fn done(&self) -> u32 {
        let sites = self.state.sites.as_ref().unwrap();
        sites.snapshot::<View>().unwrap().done
    }
}

#[test]
fn crafts_once_when_materials_arrive_and_never_twice() {
    let mut r = Rig::new();
    r.put("copper_ore", 1);
    r.order();
    // 第一次只建箱子句柄。
    assert_eq!(r.craft(), 0);
    assert_eq!(r.craft(), 0, "料只有 1 件，不动箱子");
    assert_eq!(r.count("copper_ore"), 1);
    r.put("copper_ore", 4);
    assert_eq!(r.craft(), 1);
    assert_eq!((r.count("copper_ore"), r.count("coal")), (3, 1));
    assert_eq!(r.craft(), 0, "答复过的单子不会再办");
    assert_eq!((r.count("copper_ore"), r.count("coal")), (3, 1));
    assert_eq!(r.done(), 1);
}

#[test]
fn full_output_keeps_materials() {
    let mut r = Rig::new();
    // 27 格全塞满：一格铜矿 3 件，其余是铜锭；取走 2 件后那一格还剩 1 件，产物没处放。
    r.put("copper_ore", 3);
    r.put("copper_ingot", 26 * 64);
    r.order();
    r.craft();
    assert_eq!(r.craft(), 0);
    assert_eq!((r.count("copper_ore"), r.count("coal")), (3, 0));
    let ingot = r.item("copper_ingot");
    r.chest().write().unwrap().take(64, &|i| i == ingot);
    assert_eq!(r.craft(), 1);
    assert_eq!((r.count("copper_ore"), r.count("coal")), (1, 1));
}
