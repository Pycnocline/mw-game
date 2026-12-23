//! 畜牧个体交互接线：骑鞍装配、挤奶、剪毛、手喂繁殖与幼体催熟。

use crate::i18n::{tr, tr_args};
use crate::pack_ctx::{InteractionOutcome, PackContext};
use crate::packs::husbandry_host::CtxHost;
use mw_items::ItemStack;
use mw_mod_husbandry::host::{AnimalUse, HusbandryHost};
use mw_runtime::Residency;
use mw_transport::{MOUNT_HOST_KIND, MOUNT_KIND, SADDLE_ITEM};
use mw_world::BlockPos;

fn sec_left(remaining_ms: u64) -> String {
    remaining_ms.div_ceil(1_000).to_string()
}

fn give_or_drop(ctx: &mut PackContext<'_>, at: BlockPos, item_key: &str, count: u32) {
    if count == 0 {
        return;
    }
    let Some(id) = ctx.items.id(item_key) else {
        return;
    };
    let leftover = match ctx.inv.as_deref_mut() {
        Some(inv) => inv.give(ctx.items, ItemStack::new(id, count)),
        None => Some(ItemStack::new(id, count)),
    };
    if let Some(rem) = leftover {
        let _ = ctx.drop_by_key(at, item_key, rem.count);
    }
}

/// 处理玩家手持物品右键牲畜：先保留未入栏乳牛装鞍，再交给共享畜牧宿主裁决。
pub(crate) fn use_actor(
    host: &mut HusbandryHost,
    actor_id: u64,
    ctx: &mut PackContext<'_>,
) -> InteractionOutcome {
    let Some(held) = ctx.held_key().map(str::to_owned) else {
        return InteractionOutcome::Ignored;
    };
    let Some(rec) = ctx.actors.record(actor_id) else {
        return InteractionOutcome::Ignored;
    };
    let Some(species) = ctx.actors.kind_name(rec.kind).map(str::to_owned) else {
        return InteractionOutcome::Ignored;
    };
    let pos_mm = rec.pose.pos_mm;
    let at = BlockPos::new(
        pos_mm[0].div_euclid(1_000),
        pos_mm[1].div_euclid(1_000),
        pos_mm[2].div_euclid(1_000),
    );
    // 手持鞍对野生奶畜：鞍扣一件，牲畜换成可以骑的坐骑。
    if held == SADDLE_ITEM && !host.penned(actor_id) {
        if species != MOUNT_HOST_KIND || !ctx.consume_held(1) {
            return InteractionOutcome::Ignored;
        }
        if ctx
            .actors
            .spawn_kind(MOUNT_KIND, pos_mm, Some(Residency::Persistent))
            .is_some()
        {
            ctx.actors.remove(actor_id);
        }
        return InteractionOutcome::Consumed;
    }
    let now = ctx.now_ms;
    match host.interact_animal(actor_id, &species, &held, now, &mut CtxHost(&mut *ctx)) {
        AnimalUse::Milked { item, count } => {
            give_or_drop(ctx, at, item, count);
            ctx.notice(tr("play.husbandry.milked"));
            InteractionOutcome::Consumed
        }
        AnimalUse::Sheared { item, count } => {
            give_or_drop(ctx, at, item, count);
            ctx.notice(tr("play.husbandry.sheared"));
            InteractionOutcome::Consumed
        }
        AnimalUse::FedLove => {
            let _ = ctx.consume_held(1);
            ctx.notice(tr("play.husbandry.fed_love"));
            InteractionOutcome::Consumed
        }
        AnimalUse::Bred { .. } => {
            let _ = ctx.consume_held(1);
            ctx.notice(tr("play.husbandry.bred"));
            InteractionOutcome::Consumed
        }
        AnimalUse::FedJuvenile {
            remaining_ms,
            matured,
        } => {
            let _ = ctx.consume_held(1);
            if matured {
                ctx.notice(tr("play.husbandry.matured"));
            } else {
                let sec = sec_left(remaining_ms);
                ctx.notice(tr_args("play.husbandry.fed_juvenile", &[("sec", &sec)]));
            }
            InteractionOutcome::Consumed
        }
        AnimalUse::Juvenile { remaining_ms } => {
            let sec = sec_left(remaining_ms);
            ctx.notice(tr_args("play.husbandry.juvenile_wait", &[("sec", &sec)]));
            InteractionOutcome::Handled
        }
        AnimalUse::Cooldown { remaining_ms } => {
            let sec = sec_left(remaining_ms);
            ctx.notice(tr_args("play.husbandry.cooldown", &[("sec", &sec)]));
            InteractionOutcome::Handled
        }
        AnimalUse::AlreadyInLove => {
            ctx.notice(tr("play.husbandry.already_love"));
            InteractionOutcome::Handled
        }
        AnimalUse::Ignored => InteractionOutcome::Ignored,
    }
}
