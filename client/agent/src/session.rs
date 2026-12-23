//! 无头代理会话：持有 `VoxelGame`、背包、当前打开窗口与事件缓冲，按固定步长推进。

use crate::events::EventLog;
use crate::window::OpenWindow;
use mw_items::{ItemRegistry, ItemStack, PlayerInv, RecipeRegistry};
use mw_play::{FrameOutput, Mode, PackConfig, Survival, VoxelGame, WorldProfile};
use mw_player::FrameInput;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::BlockPos;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// 固定推进步长（秒）。每步 50 毫秒，与玩家物理和工业模拟拍长一致。
pub const DT: f32 = 0.05;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// 开局选项。
#[derive(Clone, Debug, Default)]
pub struct OpenOptions {
    /// 世界种子，省略时取 1。
    pub seed: Option<i64>,
    /// 试玩场景标识；指定时先在该目录搭好场景存档再打开。
    pub trial: Option<String>,
    /// 是否以创造模式开始。
    pub creative: bool,
    /// 存档目录；省略时自动在系统临时目录创建并随会话清理。
    pub dir: Option<PathBuf>,
    /// 新建普通世界时使用超平坦预设。
    pub flat: bool,
}

struct TempDir(Option<PathBuf>);

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Some(dir) = self.0.take() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// 一局无头代理测试会话。
pub struct Session {
    /// 底层单机游戏局。
    pub game: VoxelGame,
    /// 物品表（与游戏局共享）。
    pub items: Arc<ItemRegistry>,
    /// 配方表（与游戏局共享）。
    pub recipes: Arc<RecipeRegistry>,
    /// 玩家背包。
    pub inv: PlayerInv,
    /// 生存或创造模式。
    pub mode: Mode,
    /// 当前打开的界面窗口。
    pub window: Option<OpenWindow>,
    /// 最近一帧输出，用于查询准星目标和生命快照。
    pub last_out: Option<FrameOutput>,
    /// 增量事件日志。
    pub events: EventLog,
    /// 是否收到 `agent.quit` 退出请求。
    pub quit: bool,
    /// 当前存档目录。
    pub save_dir: PathBuf,
    /// 置于 `game` 之后，确保 `VoxelGame::drop` 先完成存档再清理临时目录。
    _temp_dir: TempDir,
}

impl Session {
    /// 按选项打开或新建一局无头世界，并等待脚边区块载入（不推进游戏时间）。
    pub fn open(opts: &OpenOptions) -> Result<Self, String> {
        let (save_dir, temp_dir) = match &opts.dir {
            Some(d) => {
                std::fs::create_dir_all(d).map_err(|e| format!("无法创建存档目录：{e}"))?;
                (d.clone(), None)
            }
            None => {
                let n = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
                let dir =
                    std::env::temp_dir().join(format!("mw-agent-world-{}-{n}", std::process::id()));
                if dir.exists() {
                    let _ = std::fs::remove_dir_all(&dir);
                }
                std::fs::create_dir_all(&dir).map_err(|e| format!("无法创建临时目录：{e}"))?;
                (dir.clone(), Some(dir))
            }
        };
        let cfg = StreamConfig {
            radius_h: 3,
            radius_v: 1,
            threads: 2,
            ..StreamConfig::default()
        };
        let seed = opts.seed.unwrap_or(1);
        let mut trial_meta = None;
        if let Some(id) = &opts.trial {
            let t = mw_trials::find(id).ok_or_else(|| format!("没有试玩场景：{id}"))?;
            mw_trials::build(id, &save_dir)?;
            trial_meta = Some(t);
        }
        let game = if opts.flat && opts.trial.is_none() && !save_dir.join("world.txt").exists() {
            VoxelGame::open_with_preset(
                &Models::default(),
                Some(save_dir.clone()),
                seed,
                cfg,
                WorldProfile::stable(),
                PackConfig::default(),
                mw_worldgen::FLAT_PRESET,
            )?
        } else {
            VoxelGame::open_with_preset(
                &Models::default(),
                Some(save_dir.clone()),
                seed,
                cfg,
                WorldProfile::stable(),
                PackConfig::default(),
                mw_worldgen::versioning::DEFAULT_PRESET,
            )?
        };
        let (items, recipes) = game.shared_catalog();
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let mode = if opts.creative || trial_meta.is_some_and(|t| t.creative) {
            Mode::Creative
        } else {
            Mode::Survival
        };
        if let Some(t) = trial_meta {
            for &(key, count) in t.items {
                if let Some(id) = items.id(key) {
                    inv.give(&items, ItemStack::new(id, count));
                }
            }
        }
        let mut session = Self {
            game,
            items,
            recipes,
            inv,
            mode,
            window: None,
            last_out: None,
            events: EventLog::new(),
            quit: false,
            save_dir,
            _temp_dir: TempDir(temp_dir),
        };
        session.game.allow_flight(mode == Mode::Creative);
        if let Some(t) = trial_meta {
            if t.flying {
                session.game.set_flying(true);
            }
            let p = session.game.player_mut();
            p.look.yaw = t.look.0;
            p.look.pitch = t.look.1;
        }
        session.await_ground();
        Ok(session)
    }

    /// 切换世界（关闭旧局、存档后打开新局）。
    pub fn replace_world(&mut self, opts: &OpenOptions) -> Result<(), String> {
        let _ = self.game.save();
        let next = Self::open(opts)?;
        *self = next;
        Ok(())
    }

    /// 推进一帧，时间增量为 `dt`（传 `0.0` 时不推进游戏时间，仅处理区块流与待办动作）。
    pub fn raw_frame(&mut self, input: &FrameInput, dt: f32) -> FrameOutput {
        let mut s = Survival {
            inv: &mut self.inv,
            items: &self.items,
            mode: self.mode,
        };
        self.game.frame_with(input, dt, &mut s)
    }

    /// 按固定步长 `DT` 推进一帧并记录本帧事件。
    pub fn step(&mut self, input: &FrameInput) {
        self.await_ground();
        let out = self.raw_frame(input, DT);
        self.record_output(&out);
        self.last_out = Some(out);
    }

    /// 零时长执行一帧，让排队动作或即时交互生效而不推进游戏时间。
    pub fn flush(&mut self, input: &FrameInput) {
        self.await_ground();
        let out = self.raw_frame(input, 0.0);
        self.record_output(&out);
        self.last_out = Some(out);
    }

    /// 把帧输出里的提示、死亡与存档消息写入事件日志，并更新打开的窗口。
    pub fn record_output(&mut self, out: &FrameOutput) {
        let t_ms = self.game.clock_ms();
        for n in &out.notices {
            self.events.push(t_ms, "notice", n.clone());
        }
        for s in &out.save_notices {
            self.events.push(t_ms, "save", format!("{s:?}"));
        }
        if let Some(d) = &out.died {
            self.events
                .push(t_ms, "death", format!("玩家死亡：{:?}", d.source));
        }
        crate::scene_tools::record_fx_events(self, &out.fx_events);
        if let Some(p) = out.chest {
            self.window = Some(OpenWindow::Chest(p));
        } else if let Some(p) = out.furnace {
            self.window = Some(OpenWindow::Furnace(p));
        } else if out.bench {
            self.window = Some(OpenWindow::Bench);
        } else if let Some(p) = out.opened {
            self.window = Some(OpenWindow::Machine(p));
        } else if let Some(p) = out.opened_vault {
            self.window = Some(OpenWindow::Vault(p));
        } else if let Some(p) = out.tank {
            self.window = Some(OpenWindow::Tank(p));
        } else if let Some(p) = out.sorter {
            self.window = Some(OpenWindow::Sorter(p));
        }
    }

    /// 等待脚边区块载入，期间只传 `dt = 0.0`，不推进游戏时间。
    pub fn await_ground(&mut self) {
        for _ in 0..500 {
            let p = self.game.player().body.pos;
            let c = BlockPos::new(
                p.x.floor() as i32,
                (p.y + 0.05).floor() as i32,
                p.z.floor() as i32,
            );
            let missing = (-1..=1).any(|x| {
                (-1..=1).any(|z| self.game.block(c.offset([x * 16, 0, z * 16])).is_none())
            }) || self.game.block(c.offset([0, -1, 0])).is_none();
            if !missing {
                return;
            }
            let out = self.raw_frame(&FrameInput::default(), 0.0);
            self.last_out = Some(out);
            std::thread::sleep(Duration::from_millis(2));
        }
        let t_ms = self.game.clock_ms();
        self.events.push(t_ms, "notice", "脚边区块等待超时");
    }

    /// 保存当前世界到存档目录。
    pub fn save(&mut self) -> Result<(), String> {
        self.game.save()?;
        let t_ms = self.game.clock_ms();
        self.events.push(t_ms, "save", "已存档");
        Ok(())
    }

    /// 把物品键解析为稳定格式（带 `base:` 前缀或原键）。
    pub fn block_name(&self, pos: BlockPos) -> Option<String> {
        use mw_world::BlockRegistry;
        let id = self.game.block(pos)?;
        Some(self.game.registry().def(id)?.name.clone())
    }
}
