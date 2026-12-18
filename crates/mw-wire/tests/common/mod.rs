use mw_world::{BlockDef, BlockId, ChunkPos, IdRemap, NameTable, Registry};

pub const P: ChunkPos = ChunkPos::new(0, 0, 0);
pub fn wire(b: BlockId) -> u32 {
    b.0
}
pub fn ids() -> IdRemap {
    let mut reg = Registry::new();
    for i in 1..=300 {
        assert_eq!(
            reg.register(BlockDef::solid(&format!("base:test_{i}"), 1))
                .unwrap(),
            BlockId(i)
        );
    }
    NameTable::from_registry(&reg).remap_to(&reg)
}
