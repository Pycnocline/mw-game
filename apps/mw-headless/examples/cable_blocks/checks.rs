//! 计时内全读并计算有序双摘要。计时外按库存、各区独立电量和环流守恒逐项核对。
use super::layout::{stock, Site, BATCH_MS, CAPACITY, FUEL, LOADS, ORDERS, OUTPUT, POWER, SECTOR};
use crate::production_read::{mix, parallel_read};
use mw_machine::{ParallelStats, ProductionRow};
use mw_power::{LinkKind, Wait};

pub(crate) fn decisions(stats: ParallelStats, expect_full: bool) {
    assert_eq!(stats.fallback_solves, 0);
    assert_eq!(
        stats.star_solves + stats.radial_solves + stats.mesh_solves,
        u64::from(expect_full)
    );
}

impl Site {
    // 全建图可能将断口后的节点号整体压紧一位。用原坐标序号统一两个读数。
    fn gap(&self, cut: Option<usize>) -> usize {
        let n = self.factory.plant.grid().spec().nodes;
        if n == self.positions.len() {
            return usize::MAX;
        }
        assert_eq!(n + 1, self.positions.len());
        self.nodes[cut.expect("闭环缺少节点")]
    }

    pub(crate) fn line_sum(&self, cut: Option<usize>) -> u64 {
        let gap = self.gap(cut);
        let links = &self.factory.plant.grid().spec().links;
        let used = &self.factory.plant.flows().link_used;
        parallel_read(links.len(), |range| {
            range.fold(0, |sum, i| {
                let link = links[i];
                let a = link.a + usize::from(link.a >= gap);
                let b = link.b + usize::from(link.b >= gap);
                mix(sum, used[i], a as u32, b as u32, link.capacity)
            })
        })
    }

    pub(crate) fn verify(
        &self,
        rows: &[ProductionRow],
        now: u64,
        cut: Option<usize>,
        rebuild: bool,
    ) {
        let plant = &self.factory.plant;
        let flows = plant.flows();
        assert_eq!(plant.now_ms(), now);
        let sectors = self.positions.len() / SECTOR;
        assert_eq!(flows.source_out.len(), sectors);
        for (i, &out) in flows.source_out.iter().enumerate() {
            let on = u64::from(i < self.live);
            assert_eq!(out, OUTPUT * on);
            assert_eq!(plant.grid().fuel(i), FUEL * on - out * now);
        }
        assert_eq!(flows.loads.len(), sectors * LOADS);
        assert_eq!(rows.len(), flows.loads.len());
        for (i, (row, load)) in rows.iter().zip(&flows.loads).enumerate() {
            let on = i < self.live * LOADS;
            let done = u64::from(on) * (now / BATCH_MS);
            let started = done + u64::from(on);
            assert_eq!((row.id, load.id), (i, i));
            assert_eq!(load.wait, if on { Wait::None } else { Wait::SourceShort });
            assert_eq!(load.granted, POWER * u64::from(on));
            assert_eq!(row.energy_used, now * load.granted);
            assert_eq!(row.next_seq, started);
            assert_eq!(row.remaining_batches, ORDERS - started);
            assert_eq!(row.input, stock(i) - 2 * started as u32);
            assert_eq!(row.output, done as u32);
        }
        self.lines(cut, rebuild);
    }

    fn lines(&self, cut: Option<usize>, rebuild: bool) {
        let n = self.positions.len();
        let plant = &self.factory.plant;
        let spec = plant.grid().spec();
        let gap = self.gap(cut);
        let segments = &plant.grid().topology().segment_of;
        assert_eq!(self.factory.cables.len(), n - usize::from(cut.is_some()));
        if !rebuild {
            assert_eq!(spec.nodes, n);
            if let Some(i) = cut {
                assert_eq!(self.factory.cable_node(self.positions[i]), None);
                for neighbor in [i - 1, i + 1] {
                    assert_eq!(
                        self.factory.cable_node(self.positions[neighbor]),
                        Some(self.nodes[neighbor])
                    );
                }
                assert_ne!(segments[self.nodes[i]], segments[self.nodes[i - 1]]);
            }
        }
        // 单个环被切开时，按各区净负载前缀求每条边到断口之间的净功率。
        let shift = cut.map_or(0, |i| self.closed[i]);
        let used = &plant.flows().link_used;
        assert_eq!(used.len(), n - 2 * usize::from(cut.is_some()));
        assert_eq!(spec.links.len(), used.len());
        let mut seen = vec![false; n];
        for (link, &usage) in spec.links.iter().zip(used) {
            assert_eq!(link.capacity, CAPACITY);
            assert_eq!(link.kind, LinkKind::Cable { rated_tier: 7 });
            let a = self.by_node[link.a + usize::from(link.a >= gap)];
            let b = self.by_node[link.b + usize::from(link.b >= gap)];
            assert!(cut != Some(a) && cut != Some(b));
            assert_eq!(segments[link.a], segments[link.b]);
            let edge = if (a + 1) % n == b {
                a
            } else {
                assert_eq!((b + 1) % n, a);
                b
            };
            assert!(!std::mem::replace(&mut seen[edge], true));
            assert_eq!(usage, self.closed[edge].abs_diff(shift), "edge {edge}");
            assert!(usage <= CAPACITY);
        }
    }
}
