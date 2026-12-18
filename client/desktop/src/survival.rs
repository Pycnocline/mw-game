//! 生存与创造。生存里放置消耗手上的物品，拆除把方块变成物品掉进背包，
//! 背包满了就拆不下来；创造里放置不消耗，拆除没有掉落。
//! 方块与物品的对应写在 `TABLE`，换一套方块只改这一处。

use mw_items::{ItemRegistry, ItemStack, PlayerInv};
use mw_scene::world::{Block, World};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Survival,
    Creative,
}

impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Survival => "生存",
            Self::Creative => "创造",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Survival => "survival",
            Self::Creative => "creative",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        [Self::Survival, Self::Creative]
            .into_iter()
            .find(|m| m.key() == key)
    }

    pub fn other(self) -> Self {
        match self {
            Self::Survival => Self::Creative,
            Self::Creative => Self::Survival,
        }
    }
}

const TABLE: [(Block, &str); 9] = [
    (Block::Generator, "generator"),
    (Block::Press, "press"),
    (Block::Assembler, "assembler"),
    (Block::Warehouse, "warehouse"),
    (Block::Cable, "cable"),
    (Block::Pipe, "pipe"),
    (Block::Plate, "plate"),
    (Block::Grass, "grass"),
    (Block::Rock, "stone"),
];

pub fn block_item(block: Block) -> &'static str {
    TABLE
        .iter()
        .find(|(b, _)| *b == block)
        .map_or("stone", |(_, k)| k)
}

pub fn item_block(key: &str) -> Option<Block> {
    TABLE.iter().find(|(_, k)| *k == key).map(|(b, _)| *b)
}

/// 创造模式的初始背包：快捷栏摆满所有能放的方块。
pub fn creative_kit(reg: &ItemRegistry) -> PlayerInv {
    let mut p = PlayerInv::new();
    p.sync(reg);
    for (i, (_, key)) in TABLE.iter().enumerate() {
        if let Some(id) = reg.id(key) {
            p.inv.set(i, Some(ItemStack::new(id, 64)));
        }
    }
    p
}

pub fn place(
    mode: Mode,
    world: &mut World,
    player: &mut PlayerInv,
    reg: &ItemRegistry,
) -> Result<(), String> {
    let held = player.held().ok_or("手上没有东西")?;
    let block = item_block(&reg.get(held.item).key).ok_or("这个物品不能放置")?;
    world.edit(false, block)?;
    if mode == Mode::Survival {
        player.inv.take_from(player.selected, 1);
    }
    Ok(())
}

pub fn mine(
    mode: Mode,
    world: &mut World,
    player: &mut PlayerInv,
    reg: &ItemRegistry,
) -> Result<(), String> {
    let cell = world.target().ok_or("请靠近方块操作")?;
    let block = *world.blocks.get(&cell).ok_or("请靠近方块操作")?;
    let id = reg.id(block_item(block)).ok_or("没有对应的物品")?;
    let drop = ItemStack::new(id, 1);
    if mode == Mode::Survival && !player.can_take(reg, drop) {
        return Err("背包已满".into());
    }
    world.edit(true, block)?;
    if mode == Mode::Survival {
        player.give(reg, drop);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use mw_items::builtin;

    fn aimed_down() -> World {
        let mut w = World::new(false);
        w.eye = Vec3::new(1.48, 1.62, 6.5);
        w.pitch = -std::f32::consts::FRAC_PI_2;
        w
    }

    fn setup() -> (ItemRegistry, PlayerInv) {
        let (reg, _) = builtin().unwrap();
        let mut p = PlayerInv::new();
        p.sync(&reg);
        (reg, p)
    }

    #[test]
    fn mapping_covers_every_block_and_round_trips() {
        let (reg, _) = setup();
        for (block, key) in TABLE {
            assert!(reg.id(key).is_some(), "{key} 不在物品表里");
            assert_eq!(item_block(block_item(block)), Some(block));
        }
    }

    #[test]
    fn survival_mining_drops_into_the_pack_and_placing_consumes() {
        let (reg, mut p) = setup();
        let mut w = aimed_down();
        let grass = reg.id("grass").unwrap();
        mine(Mode::Survival, &mut w, &mut p, &reg).unwrap();
        assert_eq!(p.inv.count(grass), 1);
        assert_eq!(p.held(), Some(ItemStack::new(grass, 1)));
        place(Mode::Survival, &mut w, &mut p, &reg).unwrap();
        assert_eq!(p.inv.count(grass), 0, "放下后手里的草块用完了");
        assert!(place(Mode::Survival, &mut w, &mut p, &reg).is_err());
    }

    #[test]
    fn a_full_inventory_blocks_mining_and_non_blocks_cannot_be_placed() {
        let (reg, mut p) = setup();
        let mut w = aimed_down();
        let pick = reg.id("iron_pick").unwrap();
        for i in 0..p.inv.len() {
            p.inv.set(i, Some(ItemStack::new(pick, 1)));
        }
        let before = w.blocks.len();
        assert_eq!(
            mine(Mode::Survival, &mut w, &mut p, &reg),
            Err("背包已满".into())
        );
        assert_eq!(w.blocks.len(), before, "拆不下来，方块还在");
        assert_eq!(
            place(Mode::Survival, &mut w, &mut p, &reg),
            Err("这个物品不能放置".into())
        );
    }

    #[test]
    fn full_main_inventory_overflows_into_the_pack_when_mining() {
        let (reg, mut p) = setup();
        let mut w = aimed_down();
        p.back
            .set(0, Some(ItemStack::new(reg.id("pouch").unwrap(), 1)));
        p.sync(&reg);
        let pick = reg.id("iron_pick").unwrap();
        for i in 0..p.inv.len() {
            p.inv.set(i, Some(ItemStack::new(pick, 1)));
        }
        mine(Mode::Survival, &mut w, &mut p, &reg).unwrap();
        assert_eq!(p.pack.count(reg.id("grass").unwrap()), 1);
    }

    #[test]
    fn creative_never_consumes_and_never_drops() {
        let (reg, _) = setup();
        let mut p = creative_kit(&reg);
        let mut w = aimed_down();
        let grass = reg.id("grass").unwrap();
        p.select(7);
        mine(Mode::Creative, &mut w, &mut p, &reg).unwrap();
        assert_eq!(p.inv.count(grass), 64);
        place(Mode::Creative, &mut w, &mut p, &reg).unwrap();
        assert_eq!(p.inv.count(grass), 64);
    }
}
