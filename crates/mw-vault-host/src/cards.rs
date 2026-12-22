//! 工艺卡的内容与卡物品互转，以及拆方块时收卡。

use crate::VaultNet;
use mw_world::{BlockAccess, BlockPos};

use mw_items::{Grid, ItemId, ItemRegistry, ItemStack, RecipeRegistry};
use mw_vault::card::{Amount, Card, CardKind};
use mw_vault::codec::{decode_card, encode_card, Names};
use mw_vault::media::Medium;
use mw_vault::Key;

/// 卡内容在物品附加数据里的键名。
pub const CARD_ENTRY: &str = "vault.card";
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
    /// 九个输入格，按行排列。
    pub inputs: [Cell; 9],
    /// 仅加工模式使用，第一项是主产物。
    pub outputs: [Cell; 3],
}

/// 写卡失败的原因。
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
/// 按物品表互查名称。
pub struct ItemNames<'a>(pub &'a ItemRegistry);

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
/// 合成模式下摆放对应的成品。
pub fn assembled(recipes: &RecipeRegistry, draft: &PatternDraft) -> Option<ItemStack> {
    let mut g = Grid::new(3, 3);
    for (i, c) in draft.inputs.iter().enumerate() {
        if let Some((k, _)) = c {
            g.cells.set(i, Some(ItemStack::new(ItemId(*k), 1)));
        }
    }
    g.find(recipes).map(|r| r.output)
}

/// 编码终端摆好的内容对应的卡。
pub fn card_of(recipes: &RecipeRegistry, draft: &PatternDraft) -> Result<Card, PatternError> {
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
/// 读出卡物品的内容。
pub fn read_card(items: &ItemRegistry, stack: ItemStack) -> Option<Card> {
    let bytes = items.entry(stack, CARD_ENTRY)?;
    decode_card(&bytes, &ItemNames(items)).ok()
}

/// 把编码后的卡做成物品。
pub fn card_stack(items: &ItemRegistry, bytes: Vec<u8>) -> Option<ItemStack> {
    let card = decode_card(&bytes, &ItemNames(items)).ok()?;
    let key = if card.kind == CardKind::Process {
        PROC
    } else {
        ASM
    };
    let id = items.id(key)?;
    Some(items.with_entry(ItemStack::new(id, 1), CARD_ENTRY, Some(bytes)))
}

/// 按摆放直接写出一张卡物品；摆放不成立时为 `None`。空白卡由调用方扣。
pub fn written_card(
    items: &ItemRegistry,
    recipes: &RecipeRegistry,
    draft: &PatternDraft,
) -> Option<ItemStack> {
    let card = card_of(recipes, draft).ok()?;
    card_stack(items, encode_card(&card, &ItemNames(items)).ok()?)
}

impl VaultNet {
    /// 拆掉的装配台和供料口里的卡，收成物品交还。
    pub fn reap_cards(&mut self, items: &ItemRegistry, world: &dyn BlockAccess) -> Vec<ItemStack> {
        let gone: Vec<BlockPos> = self
            .providers
            .iter()
            .map(|(pos, _)| pos)
            .filter(|&pos| world.block(pos).is_some() && self.site().role_at(pos).is_none())
            .collect();
        gone.into_iter()
            .flat_map(|pos| self.providers.remove(pos))
            .filter_map(|bytes| card_stack(items, bytes))
            .collect()
    }
}
