use mw_coord::Coord;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hound {
    pub(crate) feeds: u8,
    pub(crate) down_until: u64,
}
impl Hound {
    pub fn new() -> Self {
        Self::default()
    }
    /// 已连续喂对的次数，驯服前给界面显示进度。
    pub fn feeds(&self) -> u8 {
        self.feeds
    }
    pub fn tamed(&self) -> bool {
        self.feeds == 3
    }
    pub fn feed(&mut self, item: &str) -> bool {
        if self.tamed() {
            return true;
        }
        if item != "base:fat" {
            self.feeds = 0;
        } else {
            self.feeds += 1;
        }
        self.tamed()
    }
    /// Geometric query. Use alert_at when applying the down timer.
    pub fn alert(&self, me: [Coord; 3], hostiles: &[[Coord; 3]]) -> Option<[Coord; 3]> {
        if !self.tamed() {
            return None;
        }
        hostiles
            .iter()
            .filter_map(|&p| Some((crate::within(me, p, 8)?, p)))
            .min()
            .map(|(_, p)| p)
    }
    pub fn alert_at(
        &self,
        me: [Coord; 3],
        hostiles: &[[Coord; 3]],
        now_ms: u64,
    ) -> Option<[Coord; 3]> {
        if self.is_down(now_ms) {
            None
        } else {
            self.alert(me, hostiles)
        }
    }
    pub fn knock_down(&mut self, now_ms: u64) {
        self.down_until = self.down_until.max(now_ms.saturating_add(60000));
    }
    pub fn is_down(&self, now_ms: u64) -> bool {
        now_ms < self.down_until
    }
}
