use crate::grid::Grid;
use crate::types::{LoadReq, Power};

/// Anything outside the machines that draws power on the shared clock, such as a
/// motor pump. The driver owns time: a client never advances the grid.
///
/// At every event time the driver asks for the client's loads, allocates them with
/// all others, then calls `step` with what each load received. Energy for the
/// interval to the next event is settled by the grid. A client works the same
/// whichever way the caller cuts time, as long as it only acts at `next_event_ms`.
pub trait PowerClient: Send + Sync {
    /// Move fuel into the grid before loads are solved at `now_ms`, for example from
    /// a tank into a generator. Called at every solve, so topping up a deficit twice
    /// at one instant must change nothing.
    fn refuel(&mut self, _grid: &mut Grid, _now_ms: u64) {}

    /// Loads wanted from `now_ms` on. The driver chooses their ids.
    /// Queries here and in `next_event_ms` must leave machine, inventory and
    /// power state unchanged. Mutations belong in refuel, deliver or step.
    fn requests(&self, now_ms: u64) -> Vec<LoadReq>;

    /// Next time the client must see the clock, after `now_ms`, or `None` if idle.
    fn next_event_ms(&self, now_ms: u64) -> Option<u64>;

    /// 在排单前结算不依赖本轮供电的在途货物。同一时刻可能多次调用，
    /// 例如开工腾出了进料空间。用电动作仍只在 [`Self::step`] 执行。
    fn deliver(&mut self, _now_ms: u64) {}

    /// Bring the client to `now_ms`. `granted` has one entry per request, in order.
    /// The driver may call this more than once for the same instant, so acting
    /// twice at one time must change nothing.
    fn step(&mut self, now_ms: u64, granted: &[Power]);

    /// Whether this client can safely participate in a parallel production window.
    ///
    /// Returns `false` by default so existing clients keep falling back to the
    /// unmodified event driver until explicitly opted in.
    fn supports_parallel_window(&self) -> bool {
        false
    }
}
