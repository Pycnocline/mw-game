//! 战斗命令文本的解析与执行。
use super::*;
use mw_runtime::Coord;

pub(crate) fn num<T: std::str::FromStr>(s: &str) -> Result<T, String> {
    s.parse().map_err(|_| "数值无效".into())
}
fn affix(code: u8) -> Result<Affix, String> {
    Ok(match code {
        0 => Affix::Sturdy,
        1 => Affix::Swift,
        2 => Affix::Heavy,
        3 => Affix::Regen,
        4 => Affix::Guard,
        5 => Affix::Fireproof,
        _ => return Err("词缀编号无效".into()),
    })
}
/// 宿主刷怪使用的基础生命。
const HOST_BASE_HP: u32 = 10;
fn pos(x: &str, y: &str, z: &str) -> Result<[Coord; 3], String> {
    Ok([num(x)?, num(y)?, num(z)?])
}

impl CombatSystem {
    pub(super) fn known(&self, key: &str) -> bool {
        key == crate::later::SHOCKER_KIND
            || key == crate::later::BLINKER_KIND
            || self
                .table
                .kinds
                .iter()
                .any(|k| k.id == key || k.variants.iter().any(|v| v.id == key))
    }
    fn insert_enemy(&mut self, id: u64, key: &str, p: [Coord; 3], elite: Option<Elite>, base: u32) {
        let max_hp = elite.as_ref().map_or(base, |e| e.max_hp(base));
        let regen_per_s = elite.as_ref().map_or(0, Elite::regen_per_s);
        self.state.enemies.insert(
            id,
            Hostile {
                kind: key.to_string(),
                pos: p,
                elite,
                fighter: Fighter {
                    hp: max_hp,
                    max_hp,
                    regen_per_s,
                },
                last_attack_ms: 0,
                trait_: None,
                biome: None,
            },
        );
    }
    pub(super) fn apply(&mut self, text: &str) -> Result<u32, String> {
        let words: Vec<_> = text.split_ascii_whitespace().collect();
        match words.as_slice() {
            ["spawn", id, key, x, y, z, base, light, dist] => {
                let id = num(id)?;
                let base: u32 = num(base)?;
                if base == 0
                    || !can_spawn_hostile(num(light)?)
                    || !self.known(key)
                    || self.state.enemies.contains_key(&id)
                {
                    return Err("生成条件不满足".into());
                }
                let roll = |n| judge(self.seed, &[id, n]);
                let elite = elite_roll(true, num(dist)?, roll(0)).then(|| Elite {
                    affixes: pick_affixes(roll(1), roll(2), roll(3)),
                });
                let max_hp = elite.as_ref().map_or(base, |e| e.max_hp(base));
                self.insert_enemy(id, key, pos(x, y, z)?, elite, base);
                Ok(max_hp)
            }
            ["spawn_at", id, key, x, y, z, idx, dist, at] => {
                let (id, idx): (u64, u64) = (num(id)?, num(idx)?);
                if !self.known(key) || self.state.enemies.contains_key(&id) {
                    return Err("生成条件不满足".into());
                }
                let roll = |n| judge(self.seed, &[idx, n]);
                let elite = elite_roll(true, num(dist)?, roll(1)).then(|| Elite {
                    affixes: pick_affixes(roll(2), roll(3), roll(4)),
                });
                let p = pos(x, y, z)?;
                self.insert_enemy(id, key, p, elite, HOST_BASE_HP);
                self.state.spawn_counter = idx.saturating_add(1);
                self.state.last_spawn_ms = num(at)?;
                Ok(self.state.enemies[&id].fighter.max_hp)
            }
            ["spawn_state", n, at] => {
                self.state.spawn_counter = num(n)?;
                self.state.last_spawn_ms = num(at)?;
                Ok(0)
            }
            ["despawn", id] => {
                self.state
                    .enemies
                    .remove(&num::<u64>(id)?)
                    .ok_or("敌人不存在")?;
                Ok(0)
            }
            ["attacked", id, at] => {
                self.state
                    .enemies
                    .get_mut(&num::<u64>(id)?)
                    .ok_or("敌人不存在")?
                    .last_attack_ms = num(at)?;
                Ok(0)
            }
            ["adopt", id, key, x, y, z, hp, max, at, codes] => {
                let id = num::<u64>(id)?;
                let (hp, max): (u32, u32) = (num(hp)?, num(max)?);
                let mut affixes = Vec::new();
                if *codes != "-" {
                    for c in codes.split(',') {
                        affixes.push(affix(num(c)?)?);
                    }
                }
                let elite = (!affixes.is_empty()).then_some(Elite { affixes });
                if hp == 0 || hp > max || !self.known(key) || self.state.enemies.contains_key(&id) {
                    return Err("导入的敌人非法".into());
                }
                self.insert_enemy(id, key, pos(x, y, z)?, elite, max);
                let e = self.state.enemies.get_mut(&id).expect("刚插入");
                // 上限已按词缀折算过，导入时以存档为准。
                e.fighter.max_hp = max;
                e.fighter.hp = hp;
                e.last_attack_ms = num(at)?;
                Ok(hp)
            }
            ["mode", "regen_on_hit", v] => {
                self.state.regen_on_hit = match *v {
                    "0" => false,
                    "1" => true,
                    _ => return Err("开关只能是 0 或 1".into()),
                };
                Ok(0)
            }
            ["turret", x, y, z, tier, energy] => {
                let p = pos(x, y, z)?;
                let tier = num(tier)?;
                if !matches!(tier, 1 | 2) || self.state.towers.contains_key(&p) {
                    return Err("炮塔位置或等级无效".into());
                }
                let mut t = Turret::new(tier, u32::MAX);
                let added = t.charge(num(energy)?);
                self.state.towers.insert(p, t);
                Ok(added)
            }
            ["charge", x, y, z, n] => Ok(self
                .state
                .towers
                .get_mut(&pos(x, y, z)?)
                .ok_or("没有炮塔")?
                .charge(num(n)?)),
            ["move", id, x, y, z] => {
                self.state
                    .enemies
                    .get_mut(&num::<u64>(id)?)
                    .ok_or("敌人不存在")?
                    .pos = pos(x, y, z)?;
                Ok(0)
            }
            ["hit", id, n] => {
                let id = num::<u64>(id)?;
                let n = num(n)?;
                if n == 0 {
                    return Err("伤害不能为零".into());
                }
                self.state.enemies.get(&id).ok_or("敌人不存在")?;
                Ok(self
                    .state
                    .damage(&self.table, id, n, self.state.regen_on_hit)
                    .0)
            }
            _ => self.apply_later(&words),
        }
    }
}
