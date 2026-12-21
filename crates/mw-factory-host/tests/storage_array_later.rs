//! 后期储能单元（半档与空白占位）接进储能阵列：容量与自放电按够档的单元累加，空白单元不计容量。
//!
//! 手算（两节一格单元，毫单位 = 单位 × 1000）：
//! - 一代半单元 6,000,000 单位（外壳四档起）、自放电 3；两个共 12,000,000,000 毫单位、自放电 6；
//! - 二代半单元 60,000,000 单位（外壳六档起）、自放电 10；两个共 120,000,000,000 毫单位、自放电 20；
//! - 外壳取结构里最低一档：四档壳下二代半不计；一个一代半加一个空白共 6,000,000,000 毫单位、自放电 3；
//! - 两个空白单元容量为 0，阵列不入网。

use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_save::DirStore;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const O: BlockPos = BlockPos::new(2, 4, 8);

fn at(d: [i32; 3]) -> BlockPos {
    O.offset(d)
}

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
}

impl Site {
    fn open(store: Option<&mut DirStore>) -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, store).unwrap();
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.drain_events();
        let chests = Containers::new(&reg, 64);
        Self {
            reg,
            world,
            state,
            chests,
        }
    }

    fn flush(&mut self) {
        let events = self.world.drain_events();
        let dropped = self.state.on_events(&self.world, &events, &mut self.chests);
        assert!(dropped.is_empty());
    }

    fn put(&mut self, d: [i32; 3], name: &str) {
        let id = self.reg.lookup(&format!("base:{name}")).unwrap();
        self.world.set_block(at(d), id);
    }

    /// 控制器在原点，两节单元沿 +x，能量口在 +z。`cell` 是单元，`shell` 是外壳。
    fn build(&mut self, cell: &str, shell: &str) {
        for k in 0..2 {
            self.put([k + 1, 0, 0], cell);
            for d in [[k + 1, 1, 0], [k + 1, -1, 0], [k + 1, 0, -1], [k + 1, 0, 1]] {
                self.put(d, shell);
            }
        }
        for d in [[0, 1, 0], [0, -1, 0], [0, 0, -1], [3, 0, 0]] {
            self.put(d, shell);
        }
        self.put([0, 0, 0], "storage_array_controller");
        self.put([0, 0, 1], "energy_port_t3_w1");
        self.flush();
    }

    fn store(&self) -> Option<(u64, u64, u64)> {
        let f = &self.state.industry.shop.factory;
        let i = f.power.site_store(at([0, 0, 1]))?;
        let g = f.plant.grid();
        Some((
            g.spec().stores[i].capacity,
            g.spec().stores[i].leak,
            g.stored(i),
        ))
    }
}

#[test]
fn half_tier_cells_count_from_shell_four() {
    let mut s = Site::open(None);
    s.build("array_cell_t4", "structure_shell_t4");
    assert_eq!(s.state.storage.count(), 1);
    assert_eq!(s.store().map(|(c, l, _)| (c, l)), Some((12_000_000_000, 6)));
}

#[test]
fn second_half_tier_cells_need_shell_six() {
    let mut s = Site::open(None);
    s.build("array_cell_t6", "structure_shell_t4");
    assert_eq!(s.state.storage.count(), 0);
    let mut s = Site::open(None);
    s.build("array_cell_t6", "structure_shell_t6");
    assert_eq!(
        s.store().map(|(c, l, _)| (c, l)),
        Some((120_000_000_000, 20))
    );
}

#[test]
fn a_blank_cell_holds_the_slot_with_no_capacity() {
    let mut s = Site::open(None);
    s.build("array_cell_blank", "structure_shell_t4");
    assert_eq!(s.state.storage.count(), 0);
    // 把第二节换成一代半单元：只有它计容量。
    let cell = s.reg.lookup("base:array_cell_t4").unwrap();
    s.world.set_block(at([2, 0, 0]), cell);
    s.flush();
    assert_eq!(s.store().map(|(c, l, _)| (c, l)), Some((6_000_000_000, 3)));
}
