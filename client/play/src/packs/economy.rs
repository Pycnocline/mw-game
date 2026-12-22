//! 经济玩法包：精英敌怪倒下时发奖励袋，袋内物品经经济账本开出后掉在倒下处。
//! 规则与账本在 `mw_mod_economy::host`（与服务端共用），本包只把结果落到单机的掉落与提示。
//! 收到战斗包发出的 [`PackEvent::EliteKilled`]，两包互不依赖。

use crate::pack::GameplayPack;
use crate::pack_ctx::{PackContext, PackEvent};
use mw_mod_economy::host::{EconomyHost, ECONOMY_STATE_DOMAIN};
use mw_runtime::StateStore;

/// 单机玩法包标识，与清单标识相同。
pub const ECONOMY_PACK_ID: &str = mw_mod_economy::MANIFEST.id;
/// 单机只有一名玩家，账本里记为 1（0 留给宿主）。
const SOLO_PLAYER: u64 = 1;

/// 构建一个默认的经济玩法包实例。
pub fn economy_pack() -> Box<dyn GameplayPack> {
    Box::new(EconomyPack::default())
}

/// 可选经济玩法包。宿主需要世界种子，读档时拿不到，所以存档字节先放在 `stored`，首次用到时再装入。
#[derive(Default)]
pub struct EconomyPack {
    host: Option<EconomyHost>,
    stored: Option<Vec<u8>>,
}

impl EconomyPack {
    fn core(&mut self, seed: i64) -> &mut EconomyHost {
        if self.host.is_none() {
            let bytes = self.stored.take();
            let host = EconomyHost::open(seed as u64, bytes.as_deref()).unwrap_or_else(|e| {
                eprintln!("economy state unreadable, starting empty: {e}");
                EconomyHost::new(seed as u64)
            });
            self.host = Some(host);
        }
        self.host.as_mut().expect("just installed")
    }
}

impl GameplayPack for EconomyPack {
    fn id(&self) -> &'static str {
        ECONOMY_PACK_ID
    }

    fn manifest(&self) -> Option<mw_runtime::PackManifest> {
        Some(mw_mod_economy::MANIFEST)
    }

    fn load(&mut self, _now_ms: u64, store: &mut dyn StateStore) -> Result<(), String> {
        self.host = None;
        self.stored = store
            .read_state(ECONOMY_STATE_DOMAIN)
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn save(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        // 没装入过就原样写回读到的字节，不丢档。
        let bytes = match (&self.host, &self.stored) {
            (Some(host), _) => host.save(),
            (None, Some(raw)) => raw.clone(),
            _ => return Vec::new(),
        };
        match store.write_state(ECONOMY_STATE_DOMAIN, &bytes) {
            Ok(()) => Vec::new(),
            Err(e) => vec![format!("{ECONOMY_STATE_DOMAIN}：{e}")],
        }
    }

    fn on_event(&mut self, event: &PackEvent, ctx: &mut PackContext<'_>) {
        let PackEvent::EliteKilled {
            actor_id,
            affixes,
            pos,
            dist,
        } = *event
        else {
            return;
        };
        let now = ctx.now_ms;
        let seed = ctx.seed;
        let items = match self
            .core(seed)
            .elite_kill(now, (actor_id, SOLO_PLAYER), (affixes, dist))
        {
            Ok(items) => items,
            Err(e) => {
                eprintln!("elite bag refused: {e}");
                return;
            }
        };
        let mut total = 0u32;
        for (key, n) in items {
            if ctx.drop_by_key(pos, &key, n) {
                total += n;
            } else {
                eprintln!("elite bag item {key} is not in the item table, skipped");
            }
        }
        if total > 0 {
            ctx.notice(crate::i18n::tr_args(
                "play.economy.elite_bag",
                &[("n", &total.to_string())],
            ));
        }
    }
}
