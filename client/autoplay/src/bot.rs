//! 自动玩家的身体：推进一帧、转头瞄准、换手持、受伤和重生。

use crate::diary::Diary;
use crate::know::Book;
use crate::sense::Sense;
use glam::{Vec2, Vec3};
use mw_items::{ItemRegistry, PlayerInv, RecipeRegistry};
use mw_play::{Bindings, FrameOutput, Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::{PI, TAU};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// 每次推进的游戏时间，秒。玩家物理每帧最多补十步（每步 1/120 秒），再长就会丢步。
pub const DT: f32 = 0.05;
/// 转头的最快速度，弧度每秒。
const TURN: f32 = 8.0;

/// 自动玩家。
pub struct Bot {
    /// 这一局。
    pub game: VoxelGame,
    /// 物品表。
    pub items: Arc<ItemRegistry>,
    /// 配方表。
    pub recipes: Arc<RecipeRegistry>,
    /// 背包。
    pub inv: PlayerInv,
    /// 物品来源表。
    pub book: Book,
    /// 记账。
    pub diary: Diary,
    /// 看到过什么。
    pub sense: Sense,
    /// 已经留给某个目标、不能挪用的料。
    pub kept: BTreeMap<String, u32>,
    /// 自己摆下的方块，找路时不许挖穿。
    pub mine: BTreeSet<[i32; 3]>,
    /// 各处摆的是什么，走远了没载入也记得。
    pub placed_as: BTreeMap<[i32; 3], String>,
    /// 搭好的熔铸线：化料的和浇铸的各是什么，化料机在哪。
    pub(crate) foundries: Vec<(String, String, BlockPos)>,
    /// 上一帧的结果。
    pub last: Option<FrameOutput>,
    /// 本里程碑的截止时刻，累计秒数。
    pub deadline: f64,
    /// 正在凑的东西，从外到里。防止做法绕圈。
    pub chasing: Vec<String>,
    /// 走着找东西：这种方块看见的块数一变多就停下。
    pub watch: Option<(BlockId, usize)>,
    /// 正在过夜或收尸，不再为这两件事打断自己。
    pub resting: bool,
    /// 正在备家当。
    pub kitting: bool,
    /// 还没取回的遗物箱，和去过几次。
    pub graves: Vec<(BlockPos, u32)>,
    /// 自己摆的箱子。
    pub(crate) stashes: Vec<crate::stash::Stash>,
    pub(crate) stowing: bool,
    /// 正在浮上去换气。
    pub(crate) surfacing: bool,
    /// 走砸过的格和次数，找路时绕着点。
    pub(crate) sore: BTreeMap<[i32; 3], u32>,
    held_attack: bool,
    /// 正在打，不再为别的怪打断自己。
    pub(crate) in_fight: bool,
    /// 和够不着的怪僵住以后，到这个时刻前不再理它，累计秒数。
    pub(crate) truce: f64,
    /// 上一帧的血量。
    pub(crate) health: u32,
}

/// 做不下去的原因。
pub type Stuck = String;

impl Bot {
    /// 用默认玩法包在空目录 `dir` 里新开一局生存，等脚下的地形载入。
    /// 一定要给目录：不存档的局走远了会忘掉改过的方块，摆下的机器就没了。
    pub fn spawn(dir: &Path, seed: i64, cfg: StreamConfig) -> Result<Self, String> {
        let game = VoxelGame::open(Some(dir.to_owned()), seed, cfg)?;
        let (items, recipes) = game.shared_catalog();
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let book = Book::new(&game);
        let sense = Sense::new(&game);
        let mut bot = Self {
            game,
            items,
            recipes,
            inv,
            book,
            diary: Diary::default(),
            sense,
            kept: BTreeMap::new(),
            mine: BTreeSet::new(),
            placed_as: BTreeMap::new(),
            foundries: Vec::new(),
            last: None,
            deadline: f64::INFINITY,
            chasing: Vec::new(),
            watch: None,
            resting: false,
            kitting: false,
            graves: Vec::new(),
            stashes: Vec::new(),
            stowing: false,
            surfacing: false,
            sore: BTreeMap::new(),
            held_attack: false,
            in_fight: false,
            truce: 0.0,
            health: 0,
        };
        bot.wait(1.0);
        bot.diary = Diary::default();
        Ok(bot)
    }

    /// 方块与物品的对应。
    pub fn bindings(&self) -> &Bindings {
        self.game.bindings()
    }

    /// 脚的位置。
    pub fn feet(&self) -> Vec3 {
        self.game.player().body.pos.as_vec3()
    }

    /// 眼睛的位置。
    pub fn eye(&self) -> Vec3 {
        self.game.player().body.eye().as_vec3()
    }

    /// 脚所在的格。
    pub fn cell(&self) -> BlockPos {
        let p = self.feet();
        BlockPos::new(
            p.x.floor() as i32,
            (p.y + 0.05).floor() as i32,
            p.z.floor() as i32,
        )
    }

    /// 方块名，没载入为空串。
    pub fn name(&self, p: BlockPos) -> &str {
        self.game
            .block(p)
            .and_then(|b| self.game.registry().def(b))
            .map_or("", |d| d.name.as_str())
    }

    /// 是否超过本里程碑的时限。
    pub fn late(&self) -> bool {
        self.diary.all.total() > self.deadline
    }

    /// 推进一帧。先等脚边的地形载入，那段时间不算进游戏时间。
    pub fn tick(&mut self, input: FrameInput) {
        self.await_ground();
        if input.use_pressed || (input.attack_held && !self.held_attack) {
            self.diary.all.clicks += 1;
        }
        self.held_attack = input.attack_held;
        let before = self.feet();
        let out = self.raw_frame(&input, DT);
        self.diary.pass(f64::from(DT));
        self.diary.all.steps += f64::from((self.feet() - before).with_y(0.0).length());
        for n in &out.notices {
            self.diary.note(format!("提示：{n}"));
        }
        let (hp, died) = (out.vitals.health, out.died.is_some() || out.vitals.dead);
        let hurt = hp < self.health;
        if hurt {
            let near = self.threat(12.0).map_or("环境".to_owned(), |a| a.kind_name);
            self.diary.note(format!("受伤，附近：{near}"));
        }
        self.health = hp;
        self.bury(&out);
        self.last = Some(out);
        if died {
            self.die();
        }
        self.sense.look(&self.game);
        if self.diary.loud && ((self.diary.all.total() / f64::from(DT)) as u64).is_multiple_of(600)
        {
            let at = crate::diary::clock(self.diary.all.total());
            eprintln!(
                "  · {at} 在 {} {:?} 要 {:?}",
                self.feet(),
                self.diary.doing,
                self.chasing
            );
        }
        self.breathe();
        // 被远处射中也要还手，不能干站着挨打。
        let calm = self.diary.all.total() < self.truce;
        if !self.in_fight
            && !died
            && !calm
            && self.foe_in_sight(if hurt { 11.0 } else { 4.0 }).is_some()
        {
            self.fight();
        }
    }

    pub(crate) fn raw_frame(&mut self, input: &FrameInput, dt: f32) -> FrameOutput {
        let mut s = Survival {
            inv: &mut self.inv,
            items: &self.items,
            mode: Mode::Survival,
        };
        self.game.frame_with(input, dt, &mut s)
    }

    /// 借出背包，给机器窗口之类要背包的入口用。
    pub fn with_survival<R>(
        &mut self,
        f: impl FnOnce(&mut VoxelGame, &mut Survival<'_>) -> R,
    ) -> R {
        let mut s = Survival {
            inv: &mut self.inv,
            items: &self.items,
            mode: Mode::Survival,
        };
        f(&mut self.game, &mut s)
    }

    /// 等脚边的地形载入，不算游戏时间。
    pub fn await_ground(&mut self) {
        for _ in 0..5000 {
            let c = self.cell();
            let missing = (-1..=1).any(|x| {
                (-1..=1).any(|y| {
                    (-1..=1).any(|z| {
                        self.game
                            .block(c.offset([x * 16, y * 16, z * 16]))
                            .is_none()
                    })
                })
            });
            if !missing {
                return;
            }
            self.raw_frame(&FrameInput::default(), 0.0);
            std::thread::sleep(Duration::from_millis(2));
        }
        self.diary.note("脚边的地形十秒还没载入");
    }

    /// 什么也不做，等 `secs` 秒。
    pub fn wait(&mut self, secs: f32) {
        for _ in 0..(secs / DT).ceil() as u32 {
            self.tick(FrameInput::default());
        }
    }

    /// 朝 `at` 转一帧要用的鼠标位移，以及转完是否已经对准。
    pub fn turn_to(&self, at: Vec3) -> (Vec2, bool) {
        let p = self.game.player();
        let d = at - self.eye();
        let yaw = d.x.atan2(-d.z);
        let pitch = (d.y / d.length().max(1e-4)).clamp(-1.0, 1.0).asin();
        let dyaw = (yaw - p.look.yaw + PI).rem_euclid(TAU) - PI;
        let dpitch = pitch.clamp(-p.cfg.pitch_limit, p.cfg.pitch_limit) - p.look.pitch;
        let most = TURN * DT;
        let done = dyaw.abs() <= most && dpitch.abs() <= most;
        let k = p.cfg.sensitivity;
        (
            Vec2::new(dyaw.clamp(-most, most) / k, -dpitch.clamp(-most, most) / k),
            done,
        )
    }

    /// 转头直到对准 `at`。
    pub fn aim(&mut self, at: Vec3) {
        for _ in 0..40 {
            let (mouse_delta, done) = self.turn_to(at);
            self.tick(FrameInput {
                mouse_delta,
                ..FrameInput::default()
            });
            if done {
                return;
            }
        }
    }
}
