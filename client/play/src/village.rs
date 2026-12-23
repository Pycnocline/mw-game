//! 村民的单机接线：邀请村民住下、让他们守着落脚点、右键交易。规则在 `mw-village`。
//!
//! 村民是生物台账里的常驻个体（[`VILLAGER_KIND`]）。村庄状态按维度各存一份，工分跟着玩家走。
//! 村民来自两处：自然生成的小村（`hamlets.rs`），和“村民邀请函”（工作台可做）。
//! 联机走 `remote/village.rs`。

use crate::game::VoxelGame;
use crate::output::FrameOutput;
use crate::saving::Saving;
use crate::survival::{Mode, Survival};
use mw_items::{ItemRegistry, ItemStack};
use mw_player::FrameInput;
use mw_runtime::{ActorPose, ActorSpec, Residency};
use mw_save::StateStore;
pub use mw_village::{Member, Profession, Side, TradeError};
use mw_village::{OfferBook, VillageState, DOMAIN, OFFERS_JSON};
use mw_world::environment::DEFAULT_DAY_MS;
use mw_world::BlockPos;

pub use mw_village::{INVITE_ITEM, VILLAGER_KIND};
/// 缺村民贴图时画的方块。
pub(crate) const VILLAGER_TILE: &str = "base:planks";
pub(crate) const VILLAGER_SPEC: ActorSpec = ActorSpec {
    half_width_mm: 300,
    height_mm: 1_700,
    speed_mm_s: 700,
    residency: Residency::Persistent,
};
/// 离落脚点超过这么多格就往回走。
const ROAM: f32 = 5.0;

/// 交易窗口里的一行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfferRow {
    /// 条目名。
    pub offer: String,
    /// 玩家卖还是买。
    pub side: Side,
    /// 物品显示名。
    pub item: String,
    /// 一手件数。
    pub count: u32,
    /// 这一手的工分。
    pub coins: u64,
    /// 现在能不能成交。
    pub ready: bool,
    /// 今天已经没有余量。
    pub sold_out: bool,
}

fn book() -> &'static OfferBook {
    static BOOK: std::sync::OnceLock<OfferBook> = std::sync::OnceLock::new();
    BOOK.get_or_init(|| OfferBook::from_json(OFFERS_JSON).expect("内置货单合法，有测试"))
}

/// 读本维度的村庄；读不出时记一行，当作没有村民。
pub(crate) fn open(saving: Option<&Saving>) -> VillageState {
    let read = saving.map(|s| s.with_store(|st| st.read_state(DOMAIN)));
    let state = match read {
        Some(Ok(Some(bytes))) => VillageState::decode(&bytes),
        Some(Err(e)) => Err(e.to_string()),
        _ => Ok(VillageState::default()),
    };
    state.unwrap_or_else(|e| {
        eprintln!("存档里的村庄读不出：{e}");
        VillageState::default()
    })
}

/// 写本维度的村庄，什么都没有就删掉这个域。
pub(crate) fn save(state: &VillageState, store: &mut dyn StateStore) -> Result<(), String> {
    if state.is_empty() {
        store.remove_state(DOMAIN)
    } else {
        store.write_state(DOMAIN, &state.encode())
    }
    .map_err(|e| e.to_string())
}

fn era(items: &ItemRegistry, s: &Survival<'_>) -> u8 {
    mw_village::era_of(|k| items.id(k).is_some_and(|id| s.inv.inv.count(id) > 0))
}

/// 每帧一次：拿着邀请函右键方块就请来一位村民，并让走远的村民往回走。
pub(crate) fn village_use(
    game: &mut VoxelGame,
    input: &FrameInput,
    survival: &mut Survival<'_>,
    out: &mut FrameOutput,
) {
    game.tend_villagers();
    game.found_hamlets();
    if !input.use_pressed {
        return;
    }
    let Some(held) = survival.inv.held() else {
        return;
    };
    if survival.items.get(held.item).key != INVITE_ITEM {
        return;
    }
    let Some(hit) = out.target else { return };
    let c = hit.cell + hit.normal;
    let at = BlockPos::new(c.x, c.y, c.z);
    if game.invite_villager(at).is_some() && survival.mode == Mode::Survival {
        survival.inv.inv.take_from(survival.inv.selected, 1);
    }
}

impl VoxelGame {
    /// 在 `at` 处请来一位村民。联机时返回 `None`。
    pub fn invite_villager(&mut self, at: BlockPos) -> Option<u64> {
        let mm = [at.x * 1000 + 500, at.y * 1000, at.z * 1000 + 500];
        let id = self.spawn_actor_kind(VILLAGER_KIND, mm, Some(Residency::Persistent))?;
        self.dim.village.settle(id, [at.x, at.y, at.z]);
        Some(id)
    }

    /// 右键开交易；左键只在创造模式送走村民，生存模式打不到他。返回是否用掉了这次右键。
    pub(crate) fn meet_villager(
        &mut self,
        id: u64,
        input: &FrameInput,
        survival: Option<&mut Survival<'_>>,
    ) -> bool {
        if input.use_pressed {
            self.utility.trading = Some(id);
            return true;
        }
        if survival.is_some_and(|s| s.mode == Mode::Creative) {
            self.dim.actors.remove_actor(id);
            self.dim.village.leave(id);
        }
        false
    }

    fn tend_villagers(&mut self) {
        let now = self.actor_sim_ms();
        let astray: Vec<(u64, ActorPose)> = self
            .dim
            .actors
            .active_iter()
            .filter(|r| self.dim.actors.kind_name(r.kind) == Some(VILLAGER_KIND))
            .filter_map(|r| {
                let home = self.dim.village.member(r.id)?.home;
                let d = [0, 2].map(|i| home[i] as f32 + 0.5 - r.pose.pos_mm[i] as f32 / 1000.0);
                let far = d[0].hypot(d[1]);
                let speed = VILLAGER_SPEC.speed_mm_s as f32;
                let vy = r.pose.vel_mm_s[1];
                let vel = [(d[0] / far * speed) as i32, vy, (d[1] / far * speed) as i32];
                let yaw = d[0].atan2(d[1]).to_degrees().rem_euclid(360.0);
                (far > ROAM && r.pose.vel_mm_s != vel).then_some((
                    r.id,
                    ActorPose {
                        vel_mm_s: vel,
                        yaw_mdeg: (yaw * 1000.0) as i32 % 360_000,
                        ..r.pose
                    },
                ))
            })
            .collect();
        for (id, pose) in astray {
            self.dim.actors.set_actor_pose(id, pose);
            self.dim.actors.set_actor_next_turn_ms(id, now + 2_000);
        }
    }

    /// 取走本帧右键找的村民。
    pub fn take_trade_request(&mut self) -> Option<u64> {
        self.utility.trading.take()
    }

    /// 某位村民；走了返回 `None`。
    pub fn villager(&self, id: u64) -> Option<&Member> {
        self.dim.village.member(id)
    }

    /// 玩家手上的工分。
    pub fn coins(&self) -> u64 {
        self.dim.village.coins
    }

    /// 这位村民现在摆出来的货。没装对应玩法包、物品不存在的条目不列。
    pub fn villager_offers(&self, id: u64, s: &Survival<'_>) -> Vec<OfferRow> {
        let Some(member) = self.villager(id) else {
            return Vec::new();
        };
        let (era, day) = (era(s.items, s), self.clock_ms() / DEFAULT_DAY_MS);
        book()
            .open_for(member.resident.profession, era)
            .filter_map(|o| {
                let item = s.items.id(&o.item)?;
                let quote = self.dim.village.quote(book(), id, &o.id, era, day);
                let coins = match &quote {
                    Ok(q) => q.coins,
                    Err(TradeError::Poor { need }) => *need,
                    Err(_) => u64::from(o.price),
                };
                let stocked = o.side == Side::Buy || s.inv.inv.count(item) >= o.count;
                Some(OfferRow {
                    offer: o.id.clone(),
                    side: o.side,
                    item: s.items.get(item).name.clone(),
                    count: o.count,
                    coins,
                    ready: quote.is_ok() && stocked,
                    sold_out: matches!(quote, Err(TradeError::SoldOut { .. })),
                })
            })
            .collect()
    }

    /// 成交一手：收付物品与工分。条件不够返回假，什么都不动。
    pub fn trade(&mut self, id: u64, offer: &str, s: &mut Survival<'_>) -> bool {
        let (era, day) = (era(s.items, s), self.clock_ms() / DEFAULT_DAY_MS);
        let Ok(quote) = self.dim.village.quote(book(), id, offer, era, day) else {
            return false;
        };
        let Some(item) = s.items.id(&quote.item) else {
            return false;
        };
        // 联机由服务端收付，本机只发命令。
        let stocked = quote.side == Side::Buy || s.inv.inv.count(item) >= quote.items;
        if stocked && self.send_trade(id, offer) {
            return true;
        }
        match quote.side {
            Side::Sell => {
                if s.inv.inv.count(item) < quote.items {
                    return false;
                }
                s.inv.inv.remove(item, quote.items);
            }
            Side::Buy => {
                let max = s.items.max_stack(item);
                let mut left = quote.items;
                while left > 0 {
                    let n = left.min(max);
                    left -= n;
                    if let Some(over) = s.inv.give(s.items, ItemStack::new(item, n)) {
                        let p = self.player.body.pos;
                        self.drop_item(
                            (p + glam::DVec3::Y * 0.5).as_vec3().to_array(),
                            over,
                            max,
                            0.5,
                        );
                    }
                }
            }
        }
        self.dim.village.commit(id, &quote);
        true
    }
}
