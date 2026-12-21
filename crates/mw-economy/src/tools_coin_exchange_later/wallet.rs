//! 个人与队伍钱包：切换、存币、退币和用所选钱包兑换。

use crate::{Account, BuyError, Exchange};

/// 钱包种类：个人钱包与队伍钱包。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalletKind {
    /// 个人钱包。
    Personal,
    /// 队伍钱包。
    Team,
}

/// 钱包操作失败的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalletError {
    /// 来源钱包余额不足。
    NotEnough {
        /// 需要的工分。
        need: u64,
        /// 现有的工分。
        have: u64,
    },
    /// 目标钱包加上后会溢出。
    Overflow,
}

/// 个人与队伍两个钱包，以及当前选中的那个。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wallets {
    /// 个人钱包余额。
    pub personal: u64,
    /// 队伍钱包余额。
    pub team: u64,
    /// 兑换时扣款的钱包。
    pub selected: WalletKind,
}

impl Wallets {
    /// 新建，默认选中个人钱包。
    pub fn new(personal: u64, team: u64) -> Self {
        Self {
            personal,
            team,
            selected: WalletKind::Personal,
        }
    }

    /// 某个钱包的余额。
    pub fn balance(&self, kind: WalletKind) -> u64 {
        match kind {
            WalletKind::Personal => self.personal,
            WalletKind::Team => self.team,
        }
    }

    fn slot(&mut self, kind: WalletKind) -> &mut u64 {
        match kind {
            WalletKind::Personal => &mut self.personal,
            WalletKind::Team => &mut self.team,
        }
    }

    /// 在个人与队伍钱包之间切换选中项，返回切换后的钱包。
    pub fn toggle(&mut self) -> WalletKind {
        self.selected = match self.selected {
            WalletKind::Personal => WalletKind::Team,
            WalletKind::Team => WalletKind::Personal,
        };
        self.selected
    }

    /// 存币：把 `amount` 从来源钱包存入自选的目的钱包；失败时两边都不变。
    pub fn deposit(
        &mut self,
        from: WalletKind,
        to: WalletKind,
        amount: u64,
    ) -> Result<(), WalletError> {
        let have = self.balance(from);
        if amount > have {
            return Err(WalletError::NotEnough { need: amount, have });
        }
        if from == to {
            return Ok(());
        }
        let dst = self
            .balance(to)
            .checked_add(amount)
            .ok_or(WalletError::Overflow)?;
        *self.slot(from) -= amount;
        *self.slot(to) = dst;
        Ok(())
    }

    /// 退币：把 `amount` 退回自选的目的钱包。
    pub fn refund(&mut self, to: WalletKind, amount: u64) -> Result<(), WalletError> {
        let dst = self
            .balance(to)
            .checked_add(amount)
            .ok_or(WalletError::Overflow)?;
        *self.slot(to) = dst;
        Ok(())
    }

    /// 用选中的钱包兑换。`acc` 只承载每日限购记录，其 `coins` 调用后与所选钱包一致；
    /// 失败时钱包与限购记录都不变。
    pub fn buy(
        &mut self,
        ex: &Exchange,
        acc: &mut Account,
        id: &str,
        times: u32,
        player_stage: u8,
        day: u32,
    ) -> Result<(String, u32), BuyError> {
        let mut tmp = acc.clone();
        tmp.coins = self.balance(self.selected);
        let out = ex.buy(&mut tmp, id, times, player_stage, day)?;
        *self.slot(self.selected) = tmp.coins;
        *acc = tmp;
        Ok(out)
    }
}
