use mw_coord::Coord;

pub type Cell = [Coord; 3];

pub trait Graph {
    fn neighbors(&self, c: Cell, out: &mut Vec<Cell>);
    fn service_ms(&self, c: Cell) -> Option<u32>;
    fn packet(&self, _c: Cell) -> u32 {
        u32::MAX
    }
    /// A promise that every edge joins two cells one step apart along one axis,
    /// and that every passable cell takes at least this long. It lets
    /// [`crate::route_astar`] stop at the goal. `None` promises nothing. A graph
    /// that breaks its promise gets wrong routes.
    fn local_min_ms(&self) -> Option<u32> {
        None
    }
    fn version(&self) -> u64 {
        0
    }
}

pub(crate) fn cost(g: &dyn Graph, c: Cell, packet: u32) -> Option<u64> {
    match g.service_ms(c) {
        Some(ms) if ms > 0 && g.packet(c) >= packet.max(1) => Some(ms.into()),
        _ => None,
    }
}
