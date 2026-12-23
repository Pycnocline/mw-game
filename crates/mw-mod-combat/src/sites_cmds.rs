//! 地面设施的命令与整秒结算：尖桩与捕兽夹的伤害、减速、定身，路障与护墙受损、修复与拆除。
use super::*;
use crate::commands::num;
use mw_combat::tools_base_turrets_later::{
    Durable, SpikeStake, BARRICADE_HP, SPIKE_SLOW_MS, WALL_HP,
};
use mw_runtime::Coord;

fn p3(x: &str, y: &str, z: &str) -> Result<[Coord; 3], String> {
    Ok([num(x)?, num(y)?, num(z)?])
}

impl CombatSystem {
    /// `spike|barricade|wall|siren x y z` 登记设施；`siren_power x y z 0|1` 设信号；
    /// `site_remove x y z` 拆除该格全部设施（返回个数）；`site_hit x y z 伤害` 打路障或护墙（毁了返回 1）；
    /// `site_repair x y z 量` 修复（返回实际修回量）；`root id 时刻 毫秒`、`slow id 时刻 百分比 毫秒` 记移动限制。
    pub(super) fn apply_sites(&mut self, words: &[&str]) -> Result<u32, String> {
        let sites = &mut self.state.later.sites;
        match words {
            ["spike", x, y, z] => {
                sites.spikes.insert(p3(x, y, z)?);
            }
            ["barricade", x, y, z] => {
                sites
                    .barricades
                    .entry(p3(x, y, z)?)
                    .or_insert_with(|| Durable::new(BARRICADE_HP));
            }
            ["wall", x, y, z] => {
                sites
                    .walls
                    .entry(p3(x, y, z)?)
                    .or_insert_with(|| Durable::new(WALL_HP));
            }
            ["siren", x, y, z] => {
                sites.sirens.entry(p3(x, y, z)?).or_insert(false);
            }
            ["siren_power", x, y, z, on] => {
                let on = match *on {
                    "0" => false,
                    "1" => true,
                    _ => return Err("开关只能是 0 或 1".into()),
                };
                *sites.sirens.get_mut(&p3(x, y, z)?).ok_or("没有警报器")? = on;
            }
            ["site_remove", x, y, z] => {
                let p = p3(x, y, z)?;
                let l = &mut self.state.later;
                let n = u32::from(l.sites.spikes.remove(&p))
                    + u32::from(l.sites.barricades.remove(&p).is_some())
                    + u32::from(l.sites.walls.remove(&p).is_some())
                    + u32::from(l.sites.sirens.remove(&p).is_some())
                    + u32::from(l.snares.remove(&p).is_some());
                return Ok(n);
            }
            ["site_hit", x, y, z, n] => {
                let (p, n): ([Coord; 3], u32) = (p3(x, y, z)?, num(n)?);
                let destroyed = sites.durable_at(p).ok_or("没有耐久设施")?.hit(n);
                return Ok(u32::from(destroyed));
            }
            ["site_repair", x, y, z, n] => {
                let (p, n): ([Coord; 3], u32) = (p3(x, y, z)?, num(n)?);
                return Ok(sites.durable_at(p).ok_or("没有耐久设施")?.repair(n));
            }
            ["root", id, now, ms] => {
                let id: u64 = num(id)?;
                self.state.enemies.get(&id).ok_or("敌人不存在")?;
                self.state.later.sites.root(id, num(now)?, num(ms)?);
            }
            ["slow", id, now, pct, ms] => {
                let (id, pct): (u64, u32) = (num(id)?, num(pct)?);
                self.state.enemies.get(&id).ok_or("敌人不存在")?;
                if pct > 100 {
                    return Err("减速不能超过 100".into());
                }
                self.state.later.sites.slow(id, num(now)?, pct, num(ms)?);
            }
            _ => return Err("战斗命令无效".into()),
        }
        Ok(0)
    }

    /// 整秒结算：后期守卫塔按目标名单与射程选敌，捕兽夹与尖桩对踩上的敌人结算伤害、定身与减速。
    /// 单机与服务端宿主没有运行期上下文，直接调它；返回本秒全部命中，倒下的敌人已移出战斗状态。
    pub fn settle(&mut self, now_ms: u64) -> Vec<TowerHit> {
        let mut out = Vec::new();
        let s = &mut self.state;
        for origin in s.later.rigs.keys().copied().collect::<Vec<_>>() {
            let seen = crate::later::creatures(&self.table, &s.enemies);
            let shots = s
                .later
                .rigs
                .get_mut(&origin)
                .expect("键来自表")
                .tick(1000, origin, &seen);
            for shot in shots {
                if !s.enemies.contains_key(&shot.target) {
                    break;
                }
                let (damage, killed) = s.damage(&self.table, shot.target, shot.damage, false);
                out.push(TowerHit {
                    at_ms: now_ms,
                    origin,
                    target: shot.target,
                    damage,
                    killed,
                });
            }
        }
        for at in s.later.snares.keys().copied().collect::<Vec<_>>() {
            let seen = crate::later::creatures(&self.table, &s.enemies);
            let Some(c) = seen.iter().find(|c| c.pos == at) else {
                continue;
            };
            let trap = s.later.snares.get_mut(&at).expect("键来自表");
            if let Some(hit) = trap.step_on(c.kind) {
                let (damage, killed) = s.damage(&self.table, c.id, hit.damage, false);
                if !killed {
                    s.later.sites.root(c.id, now_ms, hit.root_ms);
                }
                out.push(TowerHit {
                    at_ms: now_ms,
                    origin: at,
                    target: c.id,
                    damage,
                    killed,
                });
            }
        }
        let stake = SpikeStake::standard();
        for at in s.later.sites.spikes.iter().copied().collect::<Vec<_>>() {
            let seen = crate::later::creatures(&self.table, &s.enemies);
            for c in seen.iter().filter(|c| c.pos == at) {
                let Some(hit) = stake.step_on(c.kind) else {
                    continue;
                };
                let (damage, killed) = s.damage(&self.table, c.id, hit.damage, false);
                if !killed {
                    s.later
                        .sites
                        .slow(c.id, now_ms, hit.slow_percent, SPIKE_SLOW_MS);
                }
                out.push(TowerHit {
                    at_ms: now_ms,
                    origin: at,
                    target: c.id,
                    damage,
                    killed,
                });
            }
        }
        let alive: std::collections::BTreeSet<u64> = s.enemies.keys().copied().collect();
        s.later.sites.prune(now_ms, |id| alive.contains(&id));
        out
    }
}
