//! 单机玩家的模式与两套背包，由宿主持有。
//!
//! 界面只借用当前背包来显示和操作；切换模式、读写 `player.json` v1 载荷和借给
//! 体素世界的 [`Survival`] 都从这里走。联机服务端的同类状态在 `mw-player-store`，
//! 两边共用物品表和 [`Mode`]，但存放位置与修订规则各自独立。

use crate::survival::{Mode, Survival};
use mw_items::{save, ItemRegistry, PlayerInv, PlayerProgress};
use std::sync::Arc;

/// 载荷读取失败的原因。界面据此生成当前语言的提示。
#[derive(Debug, PartialEq, Eq)]
pub enum PlayerLoadError {
    /// 不是合法 JSON，或背包内容无法还原。
    Corrupt(String),
    /// 缺少必需字段，附字段名。
    MissingField(String),
    /// 模式名不认识。
    UnknownMode,
    /// 当前物品表缺少的稳定物品键，原文必须原样保留。
    MissingItem(String),
}

/// 当前模式、当前背包和另一个模式的背包。
pub struct PlayerHost {
    items: Arc<ItemRegistry>,
    active: PlayerInv,
    other: PlayerInv,
    mode: Mode,
    progress: PlayerProgress,
}

impl PlayerHost {
    /// 新玩家：空背包的生存模式，`creative` 是创造背包的初始内容。
    pub fn new(items: Arc<ItemRegistry>, creative: PlayerInv) -> Self {
        Self {
            items,
            active: PlayerInv::new(),
            other: creative,
            mode: Mode::Survival,
            progress: PlayerProgress::default(),
        }
    }

    /// 玩家历练与铭刻候选池推进序号。
    pub fn progress(&self) -> PlayerProgress {
        self.progress
    }

    /// 可写访问玩家历练与铭刻候选池推进序号。
    pub fn progress_mut(&mut self) -> &mut PlayerProgress {
        &mut self.progress
    }

    /// 覆盖玩家历练与铭刻候选池推进序号。
    pub fn set_progress(&mut self, progress: PlayerProgress) {
        self.progress = progress;
    }

    /// 当前模式。
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// 宿主装配的物品表。
    pub fn items(&self) -> &ItemRegistry {
        &self.items
    }

    /// 当前模式的背包。
    pub fn inv(&self) -> &PlayerInv {
        &self.active
    }

    /// 当前模式的背包，可写。
    pub fn inv_mut(&mut self) -> &mut PlayerInv {
        &mut self.active
    }

    /// 换掉另一个模式的背包，例如体素世界按自己的方块表生成创造背包。
    pub fn set_other(&mut self, kit: PlayerInv) {
        self.other = kit;
    }

    /// 联机：以服务端背包替换，模式也随服务端。另一个模式的背包保持不动。
    pub fn adopt_server(&mut self, mode: Mode, inv: PlayerInv) {
        if self.mode != mode {
            std::mem::swap(&mut self.active, &mut self.other);
            self.mode = mode;
        }
        self.active = inv;
        self.active.sync(&self.items);
    }

    /// 切换模式，两套背包互换。调用方负责先确认界面没有拿着指针上的物品。
    pub fn toggle_mode(&mut self) -> Mode {
        self.mode = self.mode.other();
        std::mem::swap(&mut self.active, &mut self.other);
        self.active.sync(&self.items);
        self.mode
    }

    /// 借出背包与规则，交给体素世界按生存规则推进一帧。
    pub fn survival(&mut self) -> Survival<'_> {
        Survival {
            inv: &mut self.active,
            items: &self.items,
            mode: self.mode,
        }
    }

    /// 回到空背包的生存模式。
    pub fn reset(&mut self, creative: PlayerInv) {
        *self = Self::new(self.items.clone(), creative);
        self.active.sync(&self.items);
    }

    /// 编码为 `player.json` v1 文本，并按需附加 `PlayerProgress`（全零时省略以兼容旧档）。
    pub fn encode(&self) -> String {
        let (survival, creative) = match self.mode {
            Mode::Survival => (&self.active, &self.other),
            Mode::Creative => (&self.other, &self.active),
        };
        save::player_file_with_progress_to_json(
            &self.items,
            self.mode.key(),
            survival,
            creative,
            self.progress,
        )
    }

    /// 读取 v1 文本（缺失 `progress` 字段读作全零）。失败时保持原状。
    pub fn decode(&mut self, text: &str) -> Result<(), PlayerLoadError> {
        let (mode, survival, creative, progress) =
            save::player_file_with_progress_from_json(&self.items, text)?;
        let mode = Mode::from_key(&mode).ok_or(PlayerLoadError::UnknownMode)?;
        (self.active, self.other) = match mode {
            Mode::Survival => (survival, creative),
            Mode::Creative => (creative, survival),
        };
        self.mode = mode;
        self.progress = progress;
        self.active.sync(&self.items);
        Ok(())
    }
}

impl From<save::PlayerFileError> for PlayerLoadError {
    fn from(e: save::PlayerFileError) -> Self {
        match e {
            save::PlayerFileError::Corrupt(s) => Self::Corrupt(s),
            save::PlayerFileError::MissingField(s) => Self::MissingField(s),
            save::PlayerFileError::MissingItem(s) => Self::MissingItem(s),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host() -> PlayerHost {
        let (items, _) = crate::default_items().unwrap();
        let mut creative = PlayerInv::new();
        creative.sync(&items);
        PlayerHost::new(Arc::new(items), creative)
    }

    #[test]
    fn toggling_swaps_bags_and_the_payload_round_trips() {
        let mut a = host();
        let stone = a.items().id("stone").unwrap();
        a.survival().give_all([mw_items::ItemStack::new(stone, 7)]);
        assert_eq!(a.toggle_mode(), Mode::Creative);
        assert_eq!(a.inv().inv.count(stone), 0);
        let text = a.encode();
        let mut b = host();
        b.decode(&text).unwrap();
        assert_eq!(b.mode(), Mode::Creative);
        assert_eq!(b.toggle_mode(), Mode::Survival);
        assert_eq!(b.inv().inv.count(stone), 7);
        assert_eq!(b.encode(), a.toggle_encode());
    }

    impl PlayerHost {
        fn toggle_encode(&mut self) -> String {
            self.toggle_mode();
            self.encode()
        }
    }

    #[test]
    fn bad_payloads_leave_the_host_unchanged() {
        let mut a = host();
        let before = a.encode();
        assert!(matches!(a.decode("{"), Err(PlayerLoadError::Corrupt(_))));
        assert_eq!(
            a.decode("{}"),
            Err(PlayerLoadError::MissingField("mode".into()))
        );
        let renamed = before.replace(r#""mode":"survival""#, r#""mode":"x""#);
        assert_ne!(renamed, before);
        assert_eq!(a.decode(&renamed), Err(PlayerLoadError::UnknownMode));
        assert_eq!(a.encode(), before);
    }
}
