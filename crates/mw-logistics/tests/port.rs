use mw_logistics::belt::{Line, Segment};
use mw_logistics::port::{Face, ItemPort};
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::Stack;
use std::collections::BTreeMap;

/// Stand-in for a machine: inputs are capped, outputs are plain stock.
#[derive(Default)]
struct Fake {
    input: BTreeMap<u32, u32>,
    output: BTreeMap<u32, u32>,
    cap: u32,
}

impl ItemPort for Fake {
    fn insert(&mut self, item: u32, n: u32) -> u32 {
        let have = self.input.entry(item).or_default();
        let k = n.min(self.cap - *have);
        *have += k;
        k
    }
    fn extract(&mut self, item: u32, n: u32) -> u32 {
        let have = self.output.entry(item).or_default();
        let k = n.min(*have);
        *have -= k;
        k
    }
}

#[test]
fn machine_output_flows_to_a_chest_and_full_input_blocks_without_loss() {
    let mut a = Fake {
        cap: 10,
        ..Fake::default()
    };
    a.output.insert(5, 10);
    let mut chest = Chest::new(4, 64);
    let mut line = Line::new(vec![Segment::FAST; 2]);
    line.advance(
        10_000,
        &mut Face {
            port: &mut a,
            outputs: &[5],
        },
        &mut chest,
    );
    assert_eq!((chest.count_of(5), a.output[&5]), (10, 0));

    // Feeding a machine whose input holds 6: the rest stays upstream.
    let mut src = Chest::new(1, 64);
    src.give(Stack { item: 5, count: 10 });
    let mut b = Fake {
        cap: 6,
        ..Fake::default()
    };
    let mut line = Line::new(vec![Segment::FAST; 2]);
    line.advance(
        10_000,
        &mut src,
        &mut Face {
            port: &mut b,
            outputs: &[],
        },
    );
    assert_eq!(b.input[&5], 6);
    assert_eq!(src.total() + line.in_transit() + b.input[&5], 10);
}
