//! 崩溃重放时各域“现在的修订”：按域名分派到玩家、体征、饮食、环境、容器、工厂和世界各自的读法。

use super::dim_switch::{ADMIT_DOMAIN, DIM_DOMAIN};
use super::exec_life::ENV_JOURNAL_DOMAIN;
use super::state::AuthorityState;
use anyhow::{anyhow, Result};
use mw_journal::Record;
use mw_mod_containers::CONTAINERS_ID;
use mw_mod_factory::FACTORY_ID;
use mw_mod_player::PlayerDomain;
use mw_runtime::Domain;
use mw_session::PlayerId;

pub(super) fn current_rev(st: &mut AuthorityState, rec: &Record, name: &str) -> Result<u64> {
    if name == ADMIT_DOMAIN {
        // 已在场或分片里有记录就算已含；分片损坏则报错，不当作首次登录。
        let player = PlayerId(rec.player);
        if st.players.is_present(player) {
            return Ok(1);
        }
        return match st.load_player_shard(player)? {
            Some(shard) => {
                let spawn = st.world_spawn();
                st.admit_player(player, Some(shard), spawn, rec.now_ms);
                Ok(1)
            }
            None => Ok(0),
        };
    }
    if name == <PlayerDomain as Domain>::ID || name == DIM_DOMAIN {
        st.ensure_player_replay(PlayerId(rec.player), rec.now_ms)?;
        Ok(st.players.stable_rev(PlayerId(rec.player)))
    } else if name == super::vitals::JOURNAL_DOMAIN {
        // 体征与玩家表同时入场；崩溃前的伤害与死亡只在日志里，修订从分片起算。
        st.ensure_player_replay(PlayerId(rec.player), rec.now_ms)?;
        Ok(st.vitals.stable_rev(rec.player))
    } else if name == super::diet::JOURNAL_DOMAIN {
        st.ensure_player_replay(PlayerId(rec.player), rec.now_ms)?;
        Ok(st.diets.stable_rev(rec.player))
    } else if name == super::wildlife::village::DOMAIN {
        Ok(st.wildlife.village.rev)
    } else if name == super::voyage_ledger::DOMAIN {
        Ok(st.voyage.rev)
    } else if name == super::hand_use::casting::DOMAIN {
        Ok(st.casting.rev)
    } else if name == ENV_JOURNAL_DOMAIN {
        // 环境域修订不跨重启，且时间与天气的管理命令不进日志：睡觉跳夜以太阳偏移（补码）作修订，
        // 等于提交后的值算已含，其余一律当作未含而重做（绝对写入），不因环境偏离而拒绝开服。
        let cur = st.wildlife.environment_state_mut().env().solar_offset_ms() as u64;
        let pre = rec
            .pre
            .iter()
            .find(|(n, _)| n == name)
            .map_or(cur, |(_, p)| *p);
        let post = rec
            .domains
            .iter()
            .find(|d| d.name == *name)
            .map_or(cur, |d| d.post_rev);
        Ok(if cur == post { post } else { pre })
    } else if super::state::split_qualified(name)?.0 == super::factory::vault::VAULT_JOURNAL {
        super::factory::vault::current_rev(st, name)
    } else if super::state::split_qualified(name)?.0 == CONTAINERS_ID {
        let (_, dim) = super::state::split_qualified(name)?;
        Ok(st.in_dim(&dim, |st| st.chests.rev())?)
    } else if super::state::split_qualified(name)?.0 == super::decks::DECKS_DOMAIN {
        super::decks::current_rev(st, name)
    } else if super::state::split_qualified(name)?.0 == super::area::DOMAIN {
        Ok(super::area::current_rev(st))
    } else if super::state::split_qualified(name)?.0 == super::circuit_chip::DOMAIN {
        super::circuit_chip::current_rev(st, name)
    } else if super::state::split_qualified(name)?.0 == super::factory::link::DOMAIN {
        super::factory::link::current_rev(st, name)
    } else if matches!(
        super::state::split_qualified(name)?.0,
        FACTORY_ID | super::factory::card::DOMAIN
    ) {
        super::factory::current_rev(st, name)
    } else {
        // 世界里的域（地形、掉落，以及之后注册的容器等）：修订由该维度的世界给出，
        // 额外维度的域名带 `@维度标识`。
        let (domain, dim) = super::state::split_qualified(name)?;
        st.in_dim(&dim, |st| st.world.revision(domain))?
            .ok_or_else(|| anyhow!("domain {name} is not mounted, cannot replay"))
    }
}
