pub type Cell = [i32; 3];

pub trait Graph {
    fn neighbors(&self, c: Cell, out: &mut Vec<Cell>);
    fn service_ms(&self, c: Cell) -> Option<u32>;
    fn packet(&self, _c: Cell) -> u32 {
        u32::MAX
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
