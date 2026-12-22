//! 村民交易窗口：用通用的站点页摆出货单，按一下成交一手。

use super::VoxelUi;
use mw_play::village::{OfferRow, Profession, Side};
use mw_play::VoxelGame;
use mw_ui::i18n::{tr, tr_args};
use mw_ui::UiAction;

/// 开着的交易窗口。
pub(super) struct Open {
    villager: u64,
    /// 按钮顺序对应的条目名。
    offers: Vec<String>,
}

fn profession_key(p: Profession) -> &'static str {
    match p {
        Profession::Farmer => "ui.trade.farmer",
        Profession::Mason => "ui.trade.mason",
        Profession::Smith => "ui.trade.smith",
        Profession::Peddler => "ui.trade.peddler",
    }
}

fn label(row: &OfferRow) -> String {
    let key = match row.side {
        Side::Sell => "ui.trade.sell",
        Side::Buy => "ui.trade.buy",
    };
    let args = [
        ("item", row.item.as_str()),
        ("count", &row.count.to_string()),
        ("coins", &row.coins.to_string()),
    ];
    let mut text = tr_args(key, &args);
    if row.sold_out {
        text.push_str(&tr("ui.trade.sold_out"));
    } else if !row.ready {
        text.push_str(&tr("ui.trade.short"));
    }
    text
}

impl VoxelUi {
    /// 右键了村民就开窗。
    pub(super) fn open_requested_trade(&mut self, game: &mut VoxelGame) {
        let Some(villager) = game.take_trade_request() else {
            return;
        };
        self.trading = Some(Open {
            villager,
            offers: Vec::new(),
        });
        if self.show_trade(game) {
            self.ui.notify(UiAction::Opened);
        }
    }

    /// 交易窗口是否开着。
    pub(crate) fn trading(&self) -> bool {
        self.trading.is_some()
    }

    /// 按下第 `i` 个按钮：成交一手。
    pub(crate) fn trade(&mut self, game: &mut VoxelGame, i: usize) {
        let Some(open) = self.trading.as_ref() else {
            return;
        };
        let Some(offer) = open.offers.get(i).cloned() else {
            return;
        };
        let id = open.villager;
        self.ui.with_survival(|s| game.trade(id, &offer, s));
        self.show_trade(game);
    }

    /// 每帧刷新开着的窗口。
    pub(super) fn refresh_trade(&mut self, game: &VoxelGame) {
        if self.trading.is_some() && self.ui.ui.site_open() {
            self.show_trade(game);
        }
    }

    /// 摆页。村民不在了就关掉并返回假。
    fn show_trade(&mut self, game: &VoxelGame) -> bool {
        let Some(id) = self.trading.as_ref().map(|o| o.villager) else {
            return false;
        };
        let Some(who) = game.villager(id).map(|m| m.resident.clone()) else {
            self.trading = None;
            self.ui.ui.close();
            self.ui.notify(UiAction::Closed);
            return false;
        };
        let offers = self.ui.with_survival(|s| game.villager_offers(id, s));
        let title = tr_args(
            "ui.trade.title",
            &[
                ("name", who.name.as_str()),
                ("job", &tr(profession_key(who.profession))),
            ],
        );
        let coins = tr_args("ui.trade.coins", &[("coins", &game.coins().to_string())]);
        let buttons = offers.iter().map(label).collect();
        self.ui.ui.open_site(title, vec![coins], buttons);
        if let Some(open) = self.trading.as_mut() {
            open.offers = offers.into_iter().map(|o| o.offer).collect();
        }
        true
    }
}
