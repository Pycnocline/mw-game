//! 单机世界的加载票宿主接线：存读档、到期清理、出生区票配置与内部临时票接口。
//!
//! 只按整数游戏毫秒推进到期清理，不读取墙钟；游戏暂停时 `time.to` 不前进，
//! 临时票剩余时长不会流失。

use crate::dimension::DimensionInstance;
use crate::game::VoxelGame;
use crate::saving::Saving;
use mw_save::StateStore;
use mw_world::{
    BlockPos, ChunkPos, LoadTicket, LoadTickets, TicketBudget, TicketSource,
    DEFAULT_SPAWN_LOAD_RADIUS, DEFAULT_TICKET_VERTICAL_RADIUS, LOAD_TICKETS_DOMAIN,
};

/// 单机默认本地玩家所有者编号。
pub const LOCAL_TICKET_OWNER: u64 = 1;

/// 维度持有的加载票与“是否尚未初始化出生区票”标记（避免重载存档时把已关闭的 `0` 重设为 `1`）。
#[derive(Clone, Debug)]
pub(crate) struct PlayTickets {
    pub(crate) inner: LoadTickets,
    needs_spawn_init: bool,
}

impl Default for PlayTickets {
    fn default() -> Self {
        Self {
            inner: LoadTickets::new(TicketBudget::default()),
            needs_spawn_init: true,
        }
    }
}

/// 读取当前维度的加载票存档；损坏或未知版本拒绝静默覆盖。
pub(crate) fn open(saving: Option<&Saving>) -> Result<PlayTickets, String> {
    let Some(s) = saving else {
        return Ok(PlayTickets::default());
    };
    let raw = s
        .with_store(|st| st.read_state(LOAD_TICKETS_DOMAIN))
        .map_err(|e| format!("读取加载票存档失败：{e}"))?;
    match raw {
        Some(bytes) => Ok(PlayTickets {
            inner: LoadTickets::decode(&bytes).map_err(|e| format!("加载票存档无效：{e}"))?,
            needs_spawn_init: false,
        }),
        None => Ok(PlayTickets::default()),
    }
}

/// 将当前维度的加载票写入状态域。
pub(crate) fn save(tickets: &PlayTickets, store: &mut dyn StateStore) -> Result<(), String> {
    store
        .write_state(LOAD_TICKETS_DOMAIN, &tickets.inner.encode())
        .map_err(|e| e.to_string())
}

impl DimensionInstance {
    /// 仅在新建世界（无既有 `load_tickets` 存档域）时按默认半径初始化出生区票。
    pub(crate) fn init_spawn_ticket(&mut self, spawn: BlockPos, radius_h: u8) {
        if !self.tickets.needs_spawn_init {
            return;
        }
        self.tickets.needs_spawn_init = false;
        let _ =
            self.tickets
                .inner
                .set_spawn(spawn.chunk(), radius_h, DEFAULT_TICKET_VERTICAL_RADIUS);
    }
}

impl VoxelGame {
    /// 设置当前维度出生区强制加载的水平半径（`0` 表示关闭；垂直半径默认 `1`）。
    pub fn set_spawn_load_radius(&mut self, radius_h: u8) -> Result<Option<u64>, String> {
        let center = BlockPos::new(
            self.admin.spawn.x.floor() as i32,
            self.admin.spawn.y.floor() as i32,
            self.admin.spawn.z.floor() as i32,
        )
        .chunk();
        self.dim.tickets.needs_spawn_init = false;
        let out = self
            .dim
            .tickets
            .inner
            .set_spawn(center, radius_h, DEFAULT_TICKET_VERTICAL_RADIUS)
            .map_err(|e| e.to_string())?;
        let now = self.dim.simulation.now_ms();
        self.sync_load_tickets(now);
        Ok(out)
    }

    /// 新增一条加载票（可用于指令或内部临时票接口）；超出预算时原子拒绝。
    pub fn add_load_ticket(
        &mut self,
        source: TicketSource,
        owner: u64,
        center: ChunkPos,
        radius_h: u8,
        radius_v: u8,
        expires_at_ms: Option<u64>,
    ) -> Result<LoadTicket, String> {
        let now = self.dim.simulation.now_ms();
        let ticket = self
            .dim
            .tickets
            .inner
            .add(
                source,
                owner,
                center,
                radius_h,
                radius_v,
                expires_at_ms,
                now,
            )
            .map_err(|e| e.to_string())?;
        self.sync_load_tickets(now);
        Ok(ticket)
    }

    /// 按票据编号续期（`None` 转为永久票）。
    pub fn renew_load_ticket(
        &mut self,
        id: u64,
        expires_at_ms: Option<u64>,
    ) -> Result<LoadTicket, String> {
        let out = self
            .dim
            .tickets
            .inner
            .renew(id, expires_at_ms)
            .map_err(|e| e.to_string())?;
        let now = self.dim.simulation.now_ms();
        self.sync_load_tickets(now);
        Ok(out)
    }

    /// 内部接口：按编号撤销任意来源的加载票。
    pub fn remove_load_ticket(&mut self, id: u64) -> Option<LoadTicket> {
        let out = self.dim.tickets.inner.remove(id)?;
        let now = self.dim.simulation.now_ms();
        self.sync_load_tickets(now);
        Some(out)
    }

    /// 指令接口：仅允许撤销 `TicketSource::Command` 票，拒绝删除出生区或内部票。
    pub fn remove_command_ticket(&mut self, id: u64) -> Result<LoadTicket, String> {
        let Some(t) = self.dim.tickets.inner.get(id) else {
            return Err(format!("找不到加载票 #{id}"));
        };
        if t.source != TicketSource::Command {
            return Err(format!(
                "加载票 #{id} 来源为 {}，指令不能移除非指令票",
                t.source.as_str()
            ));
        }
        let removed = self.dim.tickets.inner.remove(id).expect("刚已查到");
        let now = self.dim.simulation.now_ms();
        self.sync_load_tickets(now);
        Ok(removed)
    }

    /// 撤销中心位于 `center` 的全部指令加载票。
    pub fn remove_load_tickets_at(&mut self, center: ChunkPos) -> Vec<LoadTicket> {
        let out = self
            .dim
            .tickets
            .inner
            .remove_matching(|t| t.source == TicketSource::Command && t.center == center);
        let now = self.dim.simulation.now_ms();
        self.sync_load_tickets(now);
        out
    }

    /// 撤销当前维度所有由指令创建的加载票。
    pub fn remove_all_command_tickets(&mut self) -> Vec<LoadTicket> {
        let out = self
            .dim
            .tickets
            .inner
            .remove_matching(|t| t.source == TicketSource::Command);
        let now = self.dim.simulation.now_ms();
        self.sync_load_tickets(now);
        out
    }

    /// 列出当前维度的所有加载票（按编号升序）。
    pub fn list_load_tickets(&self) -> Vec<LoadTicket> {
        self.dim.tickets.inner.list()
    }

    /// 查询覆盖 `pos` 的所有加载票。
    pub fn query_load_tickets(&self, pos: ChunkPos) -> Vec<LoadTicket> {
        self.dim.tickets.inner.tickets_covering(pos)
    }

    /// 返回当前维度 `(已用去重强制区块数, 世界预算上限)`。
    pub fn load_ticket_usage(&self) -> (usize, usize) {
        (
            self.dim.tickets.inner.world_chunk_count(),
            self.dim.tickets.inner.budget().world_limit,
        )
    }

    /// 当前维度的整数游戏毫秒时钟（供调用方计算临时票到期时刻）。
    pub fn sim_now_ms(&self) -> u64 {
        self.dim.simulation.now_ms()
    }

    /// 按当前整数游戏毫秒清理过期票据，并把并集推送到区块流式加载器。
    pub(crate) fn sync_load_tickets(&mut self, now_ms: u64) {
        let _ = self.dim.tickets.inner.expire(now_ms);
        self.dim
            .streamer
            .set_tickets(self.dim.tickets.inner.forced_chunks().iter().copied());
    }

    /// 当前是否按默认半径初始化出生区加载票（`DEFAULT_SPAWN_LOAD_RADIUS`）。
    pub(crate) fn apply_default_spawn_ticket(&mut self) {
        let spawn = BlockPos::new(
            self.admin.spawn.x.floor() as i32,
            self.admin.spawn.y.floor() as i32,
            self.admin.spawn.z.floor() as i32,
        );
        self.dim.init_spawn_ticket(spawn, DEFAULT_SPAWN_LOAD_RADIUS);
        let now = self.dim.simulation.now_ms();
        self.sync_load_tickets(now);
    }
}
