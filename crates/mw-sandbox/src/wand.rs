//! 手持谐导棒与棒头的右键：只看背包、算出哪几格换成什么，单机与服务端共用。
//!
//! 棒的数值规则在 `mw_gear::magic_wand_industrial_assembly`，状态存法在 `mw_gear::magic_wand_state`。
//! 这里不碰世界：充谐台上有多少、点的是不是作物，由宿主查好再来问。

pub use mw_gear::magic_wand_industrial_assembly::Focus;
use mw_gear::magic_wand_state::{focus_of, wand_tier, WandState, WAND_KEY};
use mw_gear::ToolState;
use mw_items::{Inventory, ItemRegistry, ItemStack, ARMOR_WEAR_KEY};

/// 修补棒头一次修回的耐久。
pub const MEND_POINTS: u32 = 10;
/// 模块化工具存状态的物品数据键。
const TOOL_KEY: &str = "gear.tool";

/// 主背包一格换成 `stack`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edit {
    /// 格号。
    pub slot: usize,
    /// 换成的堆，空表示拿走。
    pub stack: Option<ItemStack>,
}

fn key(reg: &ItemRegistry, s: ItemStack) -> &str {
    &reg.get(s.item).key
}

/// 这件物品是不是谐导棒或棒头，右键充谐台时要不要接手。
pub fn is_wand_item(item: &str) -> bool {
    wand_tier(item).is_some() || focus_of(item).is_some()
}

/// 这一堆是谐导棒时的档位与状态。
pub fn wand(reg: &ItemRegistry, s: ItemStack) -> Option<(u8, WandState)> {
    let tier = wand_tier(key(reg, s))?;
    Some((tier, WandState::decode(reg.entry(s, WAND_KEY).as_deref())))
}

fn with_state(reg: &ItemRegistry, s: ItemStack, state: WandState) -> ItemStack {
    reg.with_entry(s, WAND_KEY, state.encode())
}

fn held(reg: &ItemRegistry, main: &Inventory, slot: usize) -> Option<(ItemStack, u8, WandState)> {
    let s = main.get(slot)?;
    wand(reg, s).map(|(tier, state)| (s, tier, state))
}

/// 手持谐导棒从台上的 `offer` 里取谐：返回换好的棒与取走的四个量。棒满或台空返回 `None`。
pub fn charge(
    reg: &ItemRegistry,
    main: &Inventory,
    slot: usize,
    offer: [u32; 4],
) -> Option<(Edit, [u32; 4])> {
    let (s, tier, mut state) = held(reg, main, slot)?;
    let taken = state.room(tier, offer);
    if taken == [0; 4] {
        return None;
    }
    for (have, n) in state.stock.iter_mut().zip(taken) {
        *have += n;
    }
    let edit = Edit {
        slot,
        stack: Some(with_state(reg, s, state)),
    };
    Some((edit, taken))
}

/// 手持棒头，装到背包里第一根还没有棒头的谐导棒上；一根都没有返回 `None`。
pub fn install(reg: &ItemRegistry, main: &Inventory, slot: usize) -> Option<[Edit; 2]> {
    let focus_stack = main.get(slot)?;
    let focus = focus_of(key(reg, focus_stack))?;
    let (at, s, mut state) = (0..main.len()).find_map(|i| {
        let (s, _, state) = held(reg, main, i)?;
        state.focus.is_none().then_some((i, s, state))
    })?;
    state.focus = Some(focus);
    let left = focus_stack.count.saturating_sub(1);
    Some([
        Edit {
            slot: at,
            stack: Some(with_state(reg, s, state)),
        },
        Edit {
            slot,
            stack: (left > 0).then(|| focus_stack.with_count(left)),
        },
    ])
}

/// 手持装着 `focus` 棒头且存量够的棒：返回扣过谐的棒。
pub fn spend(reg: &ItemRegistry, main: &Inventory, slot: usize, focus: Focus) -> Option<Edit> {
    let (s, _, state) = held(reg, main, slot)?;
    let (_, next) = state.spend().filter(|(f, _)| *f == focus)?;
    Some(Edit {
        slot,
        stack: Some(with_state(reg, s, next)),
    })
}

fn mended(reg: &ItemRegistry, s: ItemStack) -> Option<ItemStack> {
    let wear = reg.armor_wear(s);
    if wear > 0 {
        let left = wear.saturating_sub(MEND_POINTS);
        let value = (left > 0).then(|| left.to_le_bytes().to_vec());
        return Some(reg.with_entry(s, ARMOR_WEAR_KEY, value));
    }
    let mut tool = ToolState::from_bytes(&reg.entry(s, TOOL_KEY)?)?;
    (tool.wear > 0).then(|| {
        tool.wear = tool.wear.saturating_sub(MEND_POINTS);
        reg.with_entry(s, TOOL_KEY, Some(tool.to_bytes()))
    })
}

/// 手持修补棒头的棒：修背包里第一件有磨损的装备。返回换好的棒与装备；没东西可修或存量不足返回 `None`。
pub fn mend(reg: &ItemRegistry, main: &Inventory, slot: usize) -> Option<[Edit; 2]> {
    let wand = spend(reg, main, slot, Focus::Mend)?;
    let target = (0..main.len()).filter(|&i| i != slot).find_map(|i| {
        let stack = mended(reg, main.get(i)?)?;
        Some(Edit {
            slot: i,
            stack: Some(stack),
        })
    })?;
    Some([wand, target])
}
