//! 设置管件：入口过滤与分拣名单经同一个设置文本落地、核对、存档往返。
//! 名单上限 6 项、出口序号小于 6，这两个数来自设计文档“引擎接口”一节。

use mw_factory_host::FactoryState;
use mw_mod_factory::{filter_item, list_item, parse_list};
use mw_save::{SaveError, StateStore};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};
use std::collections::BTreeMap;

const SORTER: BlockPos = BlockPos::new(3, 4, 3);
const FAR: BlockPos = BlockPos::new(9, 4, 9);

#[derive(Default)]
struct Mem(BTreeMap<String, Vec<u8>>);

impl StateStore for Mem {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.0.get(domain).cloned())
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.0.insert(domain.to_owned(), bytes.to_vec());
        Ok(())
    }
}

fn open(reg: &Registry) -> FactoryState {
    let (items, recipes) = mw_content::default_items().unwrap();
    FactoryState::open(reg, items, &recipes, 1, None).unwrap().0
}

fn site() -> (Registry, World, FactoryState) {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
    }
    let mut state = open(&reg);
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let id = reg.lookup("base:pipe_sorter").unwrap();
    world.set_block(SORTER, id);
    let mut chests = mw_mod_logistics::site::Containers::new(&reg, 64);
    let events = world.drain_events();
    assert!(state.on_events(&world, &events, &mut chests).is_empty());
    (reg, world, state)
}

#[test]
fn sorter_blocks_are_registered_and_only_the_sorter_opens_a_window() {
    let (reg, _, _) = site();
    let fork = reg.lookup("base:pipe_fork").unwrap();
    let sorter = reg.lookup("base:pipe_sorter").unwrap();
    assert!(!reg.is_usable(fork));
    assert!(reg.is_usable(sorter));
}

#[test]
fn lists_and_filters_share_one_setting_text_and_reject_what_cannot_apply() {
    let (_, _, mut state) = site();
    let ind = &mut state.industry;
    let spec = list_item(1, &["base:coal", "iron_ingot"]);
    assert_eq!(parse_list(&spec).unwrap().0, 1);
    assert!(ind.configurable(SORTER, &spec));
    ind.configure(SORTER, &spec).unwrap();
    ind.configure(SORTER, &filter_item(&["coal"])).unwrap();
    assert_eq!(
        ind.config_of(SORTER),
        vec![
            "filter:coal".to_owned(),
            "list:1:coal,iron_ingot".to_owned()
        ]
    );
    // 空名单清除出口名单。
    ind.configure(SORTER, &list_item(1, &[])).unwrap();
    assert_eq!(ind.config_of(SORTER), vec!["filter:coal".to_owned()]);
    // 拒绝：不是管子、出口序号超界、物品未知、超过 6 项、不认识的前缀。
    assert!(!ind.configurable(FAR, &spec));
    assert!(ind.configure(FAR, &spec).is_err());
    assert!(!ind.configurable(SORTER, &list_item(6, &["coal"])));
    assert!(ind
        .configure(SORTER, &list_item(0, &["no_such_item"]))
        .is_err());
    let keys: Vec<String> = (0..7)
        .map(|i| ind.items().get(mw_items::ItemId(i)).key.clone())
        .collect();
    let seven: Vec<&str> = keys.iter().map(String::as_str).collect();
    assert!(!ind.configurable(SORTER, &list_item(0, &seven)));
    assert!(ind.configurable(SORTER, &list_item(0, &seven[..6])));
    assert!(!ind.configurable(SORTER, "sorter:??"));
}

#[test]
fn lists_survive_a_save_round_trip() {
    let (reg, world, mut state) = site();
    state
        .industry
        .configure(SORTER, &list_item(2, &["coal"]))
        .unwrap();
    let mut mem = Mem::default();
    assert!(state.save_domains(&mut mem).is_empty());
    assert!(mem.0.contains_key("pipes_lists"));
    let mut back = open(&reg);
    back.align(0, &mut mem).unwrap();
    let mut chests = mw_mod_logistics::site::Containers::new(&reg, 64);
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    w.set_block(SORTER, world.block(SORTER).unwrap());
    let events = w.drain_events();
    back.on_events(&w, &events, &mut chests);
    assert_eq!(
        back.industry.config_of(SORTER),
        vec!["filter:".to_owned(), "list:2:coal".to_owned()]
    );
}
