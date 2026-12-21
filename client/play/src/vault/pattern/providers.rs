//! 供料终端：按装配台和机器分组的卡，放入与取下。

use super::{card_stack, read_card, ItemNames, CARD_ENTRY};
use crate::game::VoxelGame;
use mw_items::{ItemRegistry, ItemStack};
use mw_vault::card::{Amount, CardKind};
use mw_vault::codec::decode_card;
use mw_vault_site::CARD_SLOTS;
use mw_world::{BlockAccess, BlockPos, BlockRegistry};

/// 供料终端上的一张卡：图标用主产物，提示里列出输入输出。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardView {
    pub output: u32,
    pub inputs: Vec<(u32, u64)>,
    pub outputs: Vec<(u32, u64)>,
}

/// 供料终端上的一组：一台装配台或一个供料口。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderView {
    pub pos: BlockPos,
    /// 组名：装配台，或供料口挨着的机器名。
    pub name: String,
    /// 放加工卡（供料口）还是装配卡（装配台）。
    pub processing: bool,
    pub cards: Vec<Option<CardView>>,
}

fn pairs(list: &[Amount]) -> Vec<(u32, u64)> {
    list.iter().map(|a| (a.key, a.qty)).collect()
}

fn card_view(items: &ItemRegistry, bytes: &[u8]) -> Option<CardView> {
    let c = decode_card(bytes, &ItemNames(items)).ok()?;
    Some(CardView {
        output: c.outputs.first()?.key,
        inputs: pairs(&c.inputs),
        outputs: pairs(&c.outputs),
    })
}

/// 供料口挨着的第一台非库网方块的名称键。
fn neighbor(world: &dyn BlockAccess, blocks: &dyn BlockRegistry, at: BlockPos) -> Option<String> {
    let steps = [
        [1, 0, 0],
        [-1, 0, 0],
        [0, 1, 0],
        [0, -1, 0],
        [0, 0, 1],
        [0, 0, -1],
    ];
    steps.into_iter().find_map(|d| {
        let id = world.block(at.offset(d))?;
        let def = blocks.def(id)?;
        let name = def.name.strip_prefix("base:").unwrap_or(&def.name);
        (def.usable && !name.starts_with("vault_")).then(|| def.name.clone())
    })
}

impl VoxelGame {
    /// 供料终端的分组，按组名再按位置排。
    pub fn pattern_providers(&mut self, term: BlockPos) -> Vec<ProviderView> {
        let Some(p) = self.dim.simulation.edit(mw_mod_vault::VAULT_ID) else {
            return Vec::new();
        };
        let Some(net) = p.vault.as_mut() else {
            return Vec::new();
        };
        let items = &p.base.items;
        let world = self.dim.streamer.world();
        let mut out: Vec<ProviderView> = net
            .site()
            .peers_of(term)
            .into_iter()
            .filter_map(|pos| {
                let id = world.block(pos)?;
                let block = &self.registry.def(id)?.name;
                let processing = block.ends_with("vault_port_feed");
                if !processing && !block.ends_with("vault_assembler") {
                    return None;
                }
                let named = processing
                    .then(|| neighbor(world, &*self.registry, pos))
                    .flatten()
                    .unwrap_or_else(|| block.clone());
                let title = items
                    .id(named.strip_prefix("base:").unwrap_or(&named))
                    .map_or_else(
                        || crate::look_info::readable_name(&named),
                        |i| crate::i18n::item_def_name(items.get(i)),
                    );
                let stored = net.providers.get(pos);
                let cards = (0..CARD_SLOTS)
                    .map(|i| card_view(items, stored?.cards[i].as_deref()?))
                    .collect();
                Some(ProviderView {
                    pos,
                    name: title,
                    processing,
                    cards,
                })
            })
            .collect();
        out.sort_by(|a, b| a.name.cmp(&b.name).then(a.pos.cmp(&b.pos)));
        out
    }

    /// 把手上的卡放进空位。卡的种类要和方块对得上。
    pub fn pattern_insert(&mut self, pos: BlockPos, slot: usize, stack: ItemStack) -> bool {
        let Some(id) = self.dim.streamer.world().block(pos) else {
            return false;
        };
        let Some(block) = self.registry.def(id).map(|d| d.name.clone()) else {
            return false;
        };
        let Some(card) = read_card(self.items(), stack) else {
            return false;
        };
        let fits = match card.kind {
            CardKind::Process => block.ends_with("vault_port_feed"),
            CardKind::Assembly => block.ends_with("vault_assembler"),
        };
        let Some(bytes) = self.items().entry(stack, CARD_ENTRY).filter(|_| fits) else {
            return false;
        };
        self.dim
            .simulation
            .edit(mw_mod_vault::VAULT_ID)
            .and_then(|p| p.vault.as_mut())
            .is_some_and(|net| net.providers.insert(pos, slot, bytes).is_ok())
    }

    /// 从方块里取下一张卡，变回卡物品。
    pub fn pattern_eject(&mut self, pos: BlockPos, slot: usize) -> Option<ItemStack> {
        let p = self.dim.simulation.edit(mw_mod_vault::VAULT_ID)?;
        let net = p.vault.as_mut()?;
        let bytes = net.providers.take(pos, slot)?;
        match card_stack(&p.base.items, bytes.clone()) {
            Some(s) => Some(s),
            None => {
                let _ = net.providers.insert(pos, slot, bytes);
                None
            }
        }
    }
}
