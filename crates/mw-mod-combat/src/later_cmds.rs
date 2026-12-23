//! 后期规则的命令：变种特性与地区变种、守护生物转敌对、新手保护、后期守卫塔与捕兽夹。
use super::*;
use crate::commands::num;
use crate::later::parent_of;
use mw_combat::tools_base_turrets_later::{Kind as CKind, Tower, TowerTier, Upgrade};
use mw_combat::tools_mob_variants_later::{
    apply_biome, variant_in_region, Biome, BiomeSwap, Trait, TraitBoard,
};
use mw_combat::tools_neutral_anger_later::{guard_links, Guard};
use mw_runtime::Coord;

fn p3(x: &str, y: &str, z: &str) -> Result<[Coord; 3], String> {
    Ok([num(x)?, num(y)?, num(z)?])
}
fn flag(v: &str) -> Result<bool, String> {
    match v {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err("开关只能是 0 或 1".into()),
    }
}

impl CombatSystem {
    pub(super) fn apply_later(&mut self, words: &[&str]) -> Result<u32, String> {
        match words {
            ["trait", mob, key] => {
                let t = Trait::parse(key).ok_or("特性无效")?;
                let mut board = TraitBoard::default();
                for (m, &t) in &self.state.later.traits {
                    board
                        .assign(&self.table, m, t)
                        .map_err(|e| format!("{e:?}"))?;
                }
                board
                    .assign(&self.table, mob, t)
                    .map_err(|e| format!("{e:?}"))?;
                self.state.later.traits.insert((*mob).to_owned(), t);
                Ok(0)
            }
            ["spawn_biome", id, key, x, y, z, idx, dist, at, biome, tier] => {
                let id: u64 = num(id)?;
                let biome = match *biome {
                    "-" => None,
                    "desert" => Some(Biome::Desert),
                    "frost" => Some(Biome::Frost),
                    _ => return Err("地区无效".into()),
                };
                let parent = parent_of(&self.table, key).to_owned();
                let kind = self.table.kind(&parent).ok_or("生物未登记")?;
                if parent != *key && !variant_in_region(kind, num(tier)?) {
                    return Err("档位不在变种范围内".into());
                }
                let hp = self.apply(&format!(
                    "spawn_at {id} {key} {x} {y} {z} {idx} {dist} {at}"
                ))?;
                let board = {
                    let mut b = TraitBoard::default();
                    for (m, &t) in &self.state.later.traits {
                        b.assign(&self.table, m, t).map_err(|e| format!("{e:?}"))?;
                    }
                    b
                };
                let (mut t, mut b) = (board.trait_of(&parent), None);
                if let (Some(biome), Some(spec)) = (biome, board.spec(&self.table, key)) {
                    let spec = apply_biome(
                        &spec,
                        &BiomeSwap {
                            biome,
                            appearance: biome.id(),
                            trait_: None,
                        },
                    );
                    (t, b) = (spec.trait_, spec.biome);
                } else if biome.is_some() {
                    b = biome;
                }
                let e = self.state.enemies.get_mut(&id).expect("刚刷出");
                (e.trait_, e.biome) = (t, b);
                Ok(hp)
            }
            ["guard", id, kind, x, y, z] => {
                if !Guard::ALL.iter().any(|g| g.id() == *kind) {
                    return Err("不是守护生物".into());
                }
                let id = num(id)?;
                let g = &mut self.state.later.guards;
                g.insert(id, ((*kind).to_owned(), p3(x, y, z)?));
                Ok(0)
            }
            ["unguard", id] => {
                let id = num(id)?;
                self.state
                    .later
                    .guards
                    .remove(&id)
                    .ok_or("守护生物不存在")?;
                Ok(0)
            }
            ["dig", block, x, y, z, now] => {
                let l = &mut self.state.later;
                let creatures: Vec<_> = l
                    .guards
                    .iter()
                    .map(|(&id, (k, pos))| (id, k.as_str(), *pos))
                    .collect();
                let hit =
                    l.anger
                        .on_dig(&guard_links(), block, p3(x, y, z)?, &creatures, num(now)?);
                Ok(hit.len() as u32)
            }
            ["angry", id, now] => Ok(u32::from(
                self.state.later.anger.is_hostile(num(id)?, num(now)?),
            )),
            ["join", player, now] => {
                let (player, now) = (num(player)?, num(now)?);
                self.state
                    .later
                    .protection
                    .entry(player)
                    .or_insert((now, false));
                Ok(0)
            }
            ["strike", player, now] => {
                let (player, now): (u64, u64) = (num(player)?, num(now)?);
                let mut p = self.state.later.protection_of(player).ok_or("玩家未登记")?;
                let was_active = p.active(now);
                p.on_player_strike(now);
                let entry = self
                    .state
                    .later
                    .protection
                    .get_mut(&player)
                    .expect("已登记");
                entry.1 |= was_active;
                Ok(0)
            }
            ["may_target", player, now] => {
                let p = self
                    .state
                    .later
                    .protection_of(num(player)?)
                    .ok_or("玩家未登记")?;
                Ok(u32::from(p.hostile_may_target(num(now)?)))
            }
            ["rig", x, y, z, tier, cap] => {
                let pos = p3(x, y, z)?;
                let tier = match *tier {
                    "1" => TowerTier::T1,
                    "2" => TowerTier::T2,
                    "3" => TowerTier::T3,
                    _ => return Err("守卫塔等级无效".into()),
                };
                if self.state.later.rigs.contains_key(&pos) {
                    return Err("守卫塔位置重复".into());
                }
                self.state
                    .later
                    .rigs
                    .insert(pos, Tower::new(tier, num(cap)?));
                Ok(0)
            }
            ["rig_up", x, y, z, up] => {
                let up = match *up {
                    "rate" => Upgrade::Rate,
                    "range" => Upgrade::Range,
                    "efficiency" => Upgrade::Efficiency,
                    _ => return Err("改装件无效".into()),
                };
                self.rig(p3(x, y, z)?)?
                    .add_upgrade(up)
                    .map_err(|e| format!("{e:?}"))?;
                Ok(0)
            }
            ["rig_expander", x, y, z] => {
                self.rig(p3(x, y, z)?)?.attach_expander();
                Ok(0)
            }
            ["rig_target", x, y, z, kind, on] => {
                let kind = match *kind {
                    "surface" => CKind::Surface,
                    "cave" => CKind::Cave,
                    "elite" => CKind::Elite,
                    _ => return Err("目标类别无效".into()),
                };
                let on = flag(on)?;
                Ok(u32::from(self.rig(p3(x, y, z)?)?.targets.set(kind, on)))
            }
            ["rig_charge", x, y, z, n] => Ok(self.rig(p3(x, y, z)?)?.charge(num(n)?)),
            ["snare", x, y, z] => {
                let pos = p3(x, y, z)?;
                self.state.later.snares.entry(pos).or_default();
                Ok(0)
            }
            ["rearm", x, y, z] => {
                self.state
                    .later
                    .snares
                    .get_mut(&p3(x, y, z)?)
                    .ok_or("没有捕兽夹")?
                    .rearm();
                Ok(0)
            }
            ["hound_add", id] => {
                let id: u64 = num(id)?;
                if self.state.later.hounds.contains_key(&id) {
                    return Err("工作犬已存在".into());
                }
                self.state.later.hounds.insert(id, mw_combat::Hound::new());
                Ok(0)
            }
            // 喂食：返回 1 表示此刻已驯服；喂错物品清零，已驯服的不再变。
            ["hound_feed", id, item] => {
                let h = self.hound(num(id)?)?;
                Ok(u32::from(h.feed(item)))
            }
            ["hound_hurt", id, at] => {
                let now: u64 = num(at)?;
                self.hound(num(id)?)?.knock_down(now);
                Ok(0)
            }
            ["hound_drop", id] => {
                self.state
                    .later
                    .hounds
                    .remove(&num::<u64>(id)?)
                    .ok_or("工作犬不存在")?;
                Ok(0)
            }
            ["take_loot"] => {
                let n = self.state.later.loot.len();
                self.state.later.loot.clear();
                Ok(n as u32)
            }
            _ => self.apply_sites(words),
        }
    }
    /// 运行期的整秒结算：交给 [`CombatSystem::settle`]，命中作为通知发出。
    pub(super) fn tick_later(&mut self, ctx: &mut Context<'_>) {
        for hit in self.settle(ctx.now_ms()) {
            ctx.emit(hit);
        }
    }
    fn hound(&mut self, id: u64) -> Result<&mut mw_combat::Hound, String> {
        self.state
            .later
            .hounds
            .get_mut(&id)
            .ok_or("工作犬不存在".into())
    }
    fn rig(&mut self, pos: [Coord; 3]) -> Result<&mut Tower, String> {
        self.state
            .later
            .rigs
            .get_mut(&pos)
            .ok_or("没有守卫塔".into())
    }
}
