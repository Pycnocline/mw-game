//! 工艺卡：在编码终端里写卡，在供料终端里按机器查看、放入和取下。
//!
//! 写好的卡是一件带附加数据的物品（`vault_rcard_asm` / `vault_rcard_proc`）。放进自动装配台
//! 或供料口后，卡的内容随那个方块存档；方块拆掉时卡回到玩家手里。

mod providers;
pub use providers::{CardView, ProviderView};

use crate::game::VoxelGame;
use crate::vault::VaultNet;
use mw_items::{Grid, ItemId, ItemRegistry, ItemStack, RecipeRegistry};
use mw_vault::card::{Amount, Card, CardKind};
use mw_vault::codec::{decode_card, encode_card, Names};
use mw_vault::media::Medium;
use mw_vault::Key;
use mw_world::{BlockAccess, BlockPos, BlockRegistry};

/// 卡内容在物品附加数据里的键名。
pub const CARD_ENTRY: &str = "vault.card";
const BLANK: &str = "vault_rcard_blank";
const ASM: &str = "vault_rcard_asm";
const PROC: &str = "vault_rcard_proc";
/// 加工卡没有配方时长可抄时的预计用时，只用于超时提示。
const DEFAULT_MS: u64 = 1_000;

/// 一格摆放：物品编号与数量。
pub type Cell = Option<(u32, u32)>;

/// 编码终端里摆好的内容。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PatternDraft {
    /// 加工模式：输入不按形状，产物自己填。
    pub processing: bool,
    pub inputs: [Cell; 9],
    /// 仅加工模式使用，第一项是主产物。
    pub outputs: [Cell; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatternError {
    /// 合成模式下摆放没有对应配方。
    NoRecipe,
    /// 加工模式下缺输入或产物。
    Incomplete,
    /// 背包和网络里都没有空白工艺卡。
    NoBlank,
}

/// 物品名互查。流体还没有进工艺卡界面，按编号原样记。
pub(crate) struct ItemNames<'a>(pub &'a ItemRegistry);

impl Names for ItemNames<'_> {
    fn name(&self, medium: Medium, key: Key) -> Option<String> {
        match medium {
            Medium::Fluid => Some(key.to_string()),
            Medium::Item => {
                ((key as usize) < self.0.len()).then(|| self.0.get(ItemId(key)).key.clone())
            }
        }
    }

    fn key(&self, medium: Medium, name: &str) -> Option<Key> {
        match medium {
            Medium::Fluid => name.parse().ok(),
            Medium::Item => self.0.id(name).map(|i| i.0),
        }
    }
}

fn merged(cells: &[Cell]) -> Vec<Amount> {
    let mut out: Vec<Amount> = Vec::new();
    for &(key, n) in cells.iter().flatten() {
        if n == 0 {
            continue;
        }
        match out.iter_mut().find(|a| a.key == key) {
            Some(a) => a.qty += u64::from(n),
            None => out.push(Amount::item(key, u64::from(n))),
        }
    }
    out
}

/// 合成模式的成品。
pub(crate) fn assembled(recipes: &RecipeRegistry, draft: &PatternDraft) -> Option<ItemStack> {
    let mut g = Grid::new(3, 3);
    for (i, c) in draft.inputs.iter().enumerate() {
        if let Some((k, _)) = c {
            g.cells.set(i, Some(ItemStack::new(ItemId(*k), 1)));
        }
    }
    g.find(recipes).map(|r| r.output)
}

fn card_of(recipes: &RecipeRegistry, draft: &PatternDraft) -> Result<Card, PatternError> {
    let (kind, inputs, outputs) = if draft.processing {
        let (i, o) = (merged(&draft.inputs), merged(&draft.outputs));
        if i.is_empty() || o.is_empty() {
            return Err(PatternError::Incomplete);
        }
        (CardKind::Process, i, o)
    } else {
        let out = assembled(recipes, draft).ok_or(PatternError::NoRecipe)?;
        let ones = draft.inputs.map(|c| c.map(|(k, _)| (k, 1)));
        let made = Amount::item(out.item.0, u64::from(out.count));
        (CardKind::Assembly, merged(&ones), vec![made])
    };
    Ok(Card {
        id: 0,
        kind,
        priority: 0,
        inputs,
        outputs,
        duration_ms: DEFAULT_MS,
        machine: None,
        maybe: Vec::new(),
    })
}

/// 一张卡物品里的内容；不是写好的卡时为 `None`。
pub(crate) fn read_card(items: &ItemRegistry, stack: ItemStack) -> Option<Card> {
    let bytes = items.entry(stack, CARD_ENTRY)?;
    decode_card(&bytes, &ItemNames(items)).ok()
}

fn card_stack(items: &ItemRegistry, bytes: Vec<u8>) -> Option<ItemStack> {
    let card = decode_card(&bytes, &ItemNames(items)).ok()?;
    let key = if card.kind == CardKind::Process {
        PROC
    } else {
        ASM
    };
    let id = items.id(key)?;
    Some(items.with_entry(ItemStack::new(id, 1), CARD_ENTRY, Some(bytes)))
}

impl VoxelGame {
    /// 编码终端的预览：合成模式下当前摆放能做出什么。
    pub fn pattern_preview(&self, draft: &PatternDraft) -> Option<(u32, u32)> {
        let out = assembled(self.recipes(), draft)?;
        Some((out.item.0, out.count))
    }

    /// 网络里空白工艺卡的数量。
    pub fn pattern_blanks(&mut self, term: BlockPos) -> u64 {
        let Some(id) = self.items().id(BLANK).map(|i| i.0) else {
            return 0;
        };
        self.vault_entries(term, &mw_vault::terminal::Terminal::default())
            .into_iter()
            .flatten()
            .find(|e| e.medium == Medium::Item && e.key == id)
            .map_or(0, |e| e.count)
    }

    /// 写一张卡。`blank_in_bag` 表示背包里有空白卡；否则从网络里扣一张。
    /// 返回写好的卡物品，以及是否用的是背包那张（由调用方扣掉）。
    pub fn pattern_write(
        &mut self,
        term: BlockPos,
        draft: &PatternDraft,
        blank_in_bag: bool,
    ) -> Result<(ItemStack, bool), PatternError> {
        let card = card_of(self.recipes(), draft)?;
        let items = self.items();
        let bytes = encode_card(&card, &ItemNames(items)).map_err(|_| PatternError::Incomplete)?;
        let stack = card_stack(items, bytes).ok_or(PatternError::Incomplete)?;
        if blank_in_bag {
            return Ok((stack, true));
        }
        let blank = self.items().id(BLANK).ok_or(PatternError::NoBlank)?.0;
        match self.vault_take_item(term, blank, 1) {
            1 => Ok((stack, false)),
            _ => Err(PatternError::NoBlank),
        }
    }
}

/// 拆掉的装配台和供料口里的卡，收成物品交还。
pub(crate) fn reap_cards(
    net: &mut VaultNet,
    items: &ItemRegistry,
    world: &dyn BlockAccess,
) -> Vec<ItemStack> {
    let gone: Vec<BlockPos> = net
        .providers
        .iter()
        .map(|(pos, _)| pos)
        .filter(|&pos| world.block(pos).is_some() && net.site().role_at(pos).is_none())
        .collect();
    gone.into_iter()
        .flat_map(|pos| net.providers.remove(pos))
        .filter_map(|bytes| card_stack(items, bytes))
        .collect()
}

/// 右键库网终端时开哪种窗口。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerminalPage {
    Stock,
    /// 工艺卡编码终端。
    Encoder,
    /// 供料终端。
    Providers,
}

impl VoxelGame {
    pub fn terminal_page(&self, pos: BlockPos) -> TerminalPage {
        let name = (self.dim.streamer.world().block(pos))
            .and_then(|id| self.registry.def(id))
            .map(|d| d.name.as_str());
        match name {
            Some("base:vault_term_card") => TerminalPage::Encoder,
            Some("base:vault_term_feed") => TerminalPage::Providers,
            _ => TerminalPage::Stock,
        }
    }
}

impl VoxelGame {
    /// 终端是否在线。编码和供料终端没有盘架也能开。
    pub fn terminal_online(&mut self, pos: BlockPos) -> bool {
        self.dim
            .simulation
            .edit(mw_mod_vault::VAULT_ID)
            .and_then(|p| p.vault.as_mut())
            .is_some_and(|net| net.site().online(pos))
    }
}
