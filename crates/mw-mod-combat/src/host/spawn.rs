//! 刷怪：落点与光照判定、精英骰序。骰序沿用旧单机包，同一世界刷出同样的精英。
use mw_runtime::coord;
use mw_runtime::Coord;

use super::data::{
    ARCHER_SPAWN_PERCENT, BLINKER_SPAWN_PERCENT, HOUND_KIND, HOUND_SPAWN_PERCENT, MAX_HOSTILE_MOBS,
    MAX_HOUNDS, MOB_ARCHER_KIND, MOB_BLINKER_KIND, MOB_SHOCKER_KIND, MOB_WANDERER_KIND,
    SHOCKER_SPAWN_PERCENT, SPAWN_INTERVAL_MS,
};
use super::driver::CombatHost;
use super::ground::{open_above, standable_feet, Ground};
use mw_combat::tools_hostile_fauna_later::hound_appears;
use mw_combat::{can_spawn_hostile, elite_roll, judge, pick_affixes, Elite};
use mw_runtime::Residency;

/// 落点头顶要露天的高度（格）。
const SURFACE_OPEN_HEIGHT: i32 = 12;

/// 一次已选好地点、等宿主落实的刷怪。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpawnPlan {
    /// 刷怪序号，也是骰序的第一个输入。
    pub idx: u64,
    /// 刷出的敌怪种类：近战僵尸类、远程骷髅类、震荡者或瞬移幼体。
    pub kind: &'static str,
    /// 落脚的整格位置。
    pub feet: [Coord; 3],
    /// 离基地（原点）的水平距离，决定精英概率。
    pub dist: u32,
    /// 个体留存策略：精英常驻，其余临时。
    pub residency: Residency,
}

/// 开局安稳期：世界时间到 `until_ms` 之前，远程怪按 `archer_percent` 出。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Calm {
    /// 安稳期结束的游戏时刻（毫秒）；0 表示没有安稳期。
    pub until_ms: u64,
    /// 安稳期里刷怪出远程怪的百分比。
    pub archer_percent: u32,
}

/// 按旧骰序判精英并选词缀：`[序号, 1]` 判是否精英，`[序号, 2..4]` 选词缀。
pub fn roll_elite(seed: u64, spawn_idx: u64, dist_blocks: u32) -> Option<Elite> {
    let roll = judge(seed, &[spawn_idx, 1]);
    if !elite_roll(true, dist_blocks, roll) {
        return None;
    }
    let j_count = judge(seed, &[spawn_idx, 2]);
    let j1 = judge(seed, &[spawn_idx, 3]);
    let j2 = judge(seed, &[spawn_idx, 4]);
    Some(Elite {
        affixes: pick_affixes(j_count, j1, j2),
    })
}

/// 距上次刷怪够久、敌怪未满时，在玩家附近按序号定的方向选落点，要求有立足处且光照够暗。
/// `active_mobs` 是此刻在世的敌怪数。不满足任何条件都不改状态，也不消耗序号。
pub(super) fn plan(
    host: &CombatHost,
    now_ms: u64,
    active_mobs: usize,
    player_feet: [f64; 3],
    g: &dyn Ground,
) -> Option<SpawnPlan> {
    let (idx, last) = (host.view().spawn_counter, host.view().last_spawn_ms);
    if now_ms < last.saturating_add(SPAWN_INTERVAL_MS) || active_mobs >= MAX_HOSTILE_MOBS {
        return None;
    }
    let seed = host.seed();
    let angle = judge(seed, &[idx, 10]) % 360;
    let rad = f32::from(angle as u16).to_radians();
    let dx = (rad.cos() * 10.0).round() as i32;
    let dz = (rad.sin() * 10.0).round() as i32;
    let py = player_feet[1].floor() as Coord;
    let (x, z) = (
        player_feet[0].floor() as Coord + coord(dx),
        player_feet[2].floor() as Coord + coord(dz),
    );
    let player = [
        player_feet[0].floor() as Coord,
        py,
        player_feet[2].floor() as Coord,
    ];
    // 玩家身在洞里时只在他附近的洞里找落点；否则只在地表刷，怪不会在地面上的人脚下冒出来。
    // 按玩家附近的地面高低往下找，不能直接用玩家脚高，否则会刷进沙里或悬空。
    let feet = if g.cavern(player) {
        standable_feet(g, x, z, py + 4, 8).filter(|&f| g.cavern(f))?
    } else {
        standable_feet(g, x, z, py + 6, 12).filter(|&f| open_above(g, f, SURFACE_OPEN_HEIGHT))?
    };
    if !can_spawn_hostile(g.light(feet)) || host.is_quiet(feet) {
        return None;
    }
    let dist = ((i128::from(feet[0]).pow(2) + i128::from(feet[2]).pow(2)) as f64).sqrt() as u32;
    // 种类单独用一个骰位，不动旧骰序里的方向与精英判定。
    let archers = if now_ms < host.calm.until_ms {
        host.calm.archer_percent
    } else {
        ARCHER_SPAWN_PERCENT
    };
    let kind = if judge(seed, &[idx, 20]) % 100 < archers {
        MOB_ARCHER_KIND
    } else if judge(seed, &[idx, 21]) % 100 < SHOCKER_SPAWN_PERCENT {
        MOB_SHOCKER_KIND
    } else if judge(seed, &[idx, 22]) % 100 < BLINKER_SPAWN_PERCENT {
        MOB_BLINKER_KIND
    } else if hound_appears(host.stage)
        && host.view().later.hounds.len() < MAX_HOUNDS
        && judge(seed, &[idx, 23]) % 100 < HOUND_SPAWN_PERCENT
    {
        HOUND_KIND
    } else {
        MOB_WANDERER_KIND
    };
    // 工作犬驯服后要常驻，一律留存。
    let residency = if roll_elite(seed, idx, dist).is_some() || kind == HOUND_KIND {
        Residency::Persistent
    } else {
        Residency::Ephemeral
    };
    Some(SpawnPlan {
        idx,
        kind,
        feet,
        dist,
        residency,
    })
}

impl CombatHost {
    /// 设置不刷敌怪的区域（中心格与半径），整个替换上一次的。只挡新刷出的，不赶走已有的。
    pub fn set_quiet_zones(&mut self, zones: Vec<([Coord; 3], u32)>) {
        self.quiet = zones;
    }

    /// `feet` 是否落在某个区域里：水平距离与高度差都不超过半径。
    fn is_quiet(&self, feet: [Coord; 3]) -> bool {
        self.quiet.iter().any(|&(c, r)| {
            let d = [0, 1, 2].map(|i| i64::from(feet[i]) - i64::from(c[i]));
            let r = i64::from(r);
            d[0].saturating_mul(d[0])
                .saturating_add(d[2].saturating_mul(d[2]))
                <= r * r
                && d[1].abs() <= r
        })
    }

    /// 设置开局安稳期。只影响之后刷出的种类，不动刷怪的骰序。
    pub fn set_calm(&mut self, calm: Calm) {
        self.calm = calm;
    }

    /// 见 [`plan`]：选出本次刷怪，没有则 `None`。
    pub fn plan_spawn(
        &self,
        now_ms: u64,
        active_mobs: usize,
        player_feet: [f64; 3],
        g: &dyn Ground,
    ) -> Option<SpawnPlan> {
        plan(self, now_ms, active_mobs, player_feet, g)
    }

    /// 宿主按 [`SpawnPlan`] 生成生物后回报结果：成功（给出编号）记入战斗状态；失败也消耗序号与时刻。
    pub fn finish_spawn(&mut self, plan: &SpawnPlan, spawned: Option<u64>, now_ms: u64) {
        let [x, y, z] = plan.feet;
        let text = match spawned {
            // 工作犬不是敌怪：只登记驯服状态，刷怪序号与时刻照常推进。
            Some(id) if plan.kind == HOUND_KIND => {
                self.send(now_ms, &format!("hound_add {id}"));
                format!("spawn_state {} {now_ms}", plan.idx.saturating_add(1))
            }
            Some(id) => format!(
                "spawn_at {id} {} {x} {y} {z} {} {} {now_ms}",
                plan.kind, plan.idx, plan.dist
            ),
            None => format!("spawn_state {} {now_ms}", plan.idx.saturating_add(1)),
        };
        self.send(now_ms, &text);
    }
}
