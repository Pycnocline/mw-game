use std::cmp::Reverse;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Source {
    pub id: u32,
    pub cost: u64,
    pub have: u32,
    pub reserve: u32,
    pub committed: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sink {
    pub id: u32,
    pub priority: u32,
    pub cost: u64,
    pub room: u32,
    pub in_flight: u32,
}

pub fn plan_supply(mut need: u32, sources: &[Source]) -> Vec<(u32, u32)> {
    let mut sorted = sources.to_vec();
    sorted.sort_by_key(|s| (s.cost, s.id));
    let mut out = Vec::new();
    for s in sorted {
        if need == 0 {
            break;
        }
        let amount = need.min(s.have.saturating_sub(s.reserve).saturating_sub(s.committed));
        if amount > 0 {
            out.push((s.id, amount));
            need -= amount
        }
    }
    out
}

pub fn choose_sink(sinks: &[Sink], count: u32) -> Option<u32> {
    sinks
        .iter()
        .filter(|s| sink_room(s.room, s.in_flight) >= count)
        .min_by_key(|s| (Reverse(s.priority), s.cost, s.id))
        .map(|s| s.id)
}
pub fn maintain_request(target: u32, have: u32, in_flight: u32) -> u32 {
    target.saturating_sub(have).saturating_sub(in_flight)
}
pub fn sink_room(room: u32, in_flight: u32) -> u32 {
    room.saturating_sub(in_flight)
}
