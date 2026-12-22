//! 工艺卡终端在单机里的入口：编码预览与写卡、供料终端的分组、放入和取下。
//!
//! 卡的内容与规则在 `mw-vault-host`，这里只接上玩家所在的世界和界面用的名称。

mod providers;

use crate::game::VoxelGame;
use mw_items::ItemStack;
use mw_vault::codec::encode_card;
use mw_vault::media::Medium;
use mw_vault_host::{assembled, card_of, card_stack, ItemNames};
pub use mw_vault_host::{CardView, PatternDraft, PatternError, ProviderView, CARD_ENTRY};
use mw_world::{BlockAccess, BlockPos, BlockRegistry};

const BLANK: &str = "vault_rcard_blank";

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
