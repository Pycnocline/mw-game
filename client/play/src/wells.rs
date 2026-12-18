//! 工厂使用底座同一份井口系统。流体名称与来源闸门由工厂装配。

pub(crate) use mw_mod_fluidfield::{Wells, DOMAIN};

#[cfg(test)]
mod tests {
    use super::*;
    use mw_fluidfield::{Field, CYCLE_MS};
    use mw_machine::SourceGate;
    use mw_world::BlockPos;

    fn wells_with(seed: i64) -> Wells {
        let names = [(1, "water"), (2, "crude_oil"), (3, "light_gas")]
            .into_iter()
            .map(|(i, n)| (i, n.to_string()))
            .collect();
        Wells::new(seed, names)
    }

    /// 找一个有指定流体的田的中心列。
    fn find(w: &Wells, fluid: &str) -> (BlockPos, Field) {
        for x in (-3000..3000).step_by(48) {
            let p = BlockPos::new(x, 40, 0);
            if let Some(f) = w.field_at(p).filter(|f| f.fluid == fluid) {
                return (p, f);
            }
        }
        panic!("没有 {fluid} 田");
    }

    #[test]
    fn a_tap_gets_one_cycle_then_waits_for_the_next() {
        let mut w = wells_with(9);
        let (p, f) = find(&w, "water");
        assert_eq!(w.draw(p, 1, 1_000_000), f.rate);
        assert_eq!(w.draw(p, 1, 1_000), 0);
        w.advance(CYCLE_MS - 1);
        assert_eq!(w.draw(p, 1, 1_000), 0);
        w.advance(1);
        // 第二个周期按储量折算，略少于基础产率。
        let second = w.draw(p, 1, 1_000_000);
        assert!(second > 0 && second <= f.rate, "{second}");
    }

    #[test]
    fn a_batch_takes_only_what_it_wants_and_the_rest_waits() {
        let mut w = wells_with(9);
        let (p, f) = find(&w, "water");
        assert_eq!(w.draw(p, 1, 300), 300);
        assert_eq!(w.draw(p, 1, 100_000), f.rate - 300);
    }

    #[test]
    fn the_wrong_fluid_or_no_field_gives_nothing() {
        let mut w = wells_with(9);
        let (p, _) = find(&w, "water");
        assert_eq!(w.draw(p, 2, 1_000), 0);
        assert_eq!(w.draw(p, 99, 1_000), 0);
    }

    #[test]
    fn two_taps_on_one_field_settle_in_call_order() {
        let mut w = wells_with(9);
        let (p, f) = find(&w, "water");
        let q = BlockPos::new(p.x, p.y + 1, p.z);
        let a = w.draw(p, 1, 1_000_000);
        let b = w.draw(q, 1, 1_000_000);
        assert_eq!(a, f.rate);
        assert!(b < a, "后一台看到前一台扣减后的储量：{a} {b}");
    }

    #[test]
    fn the_ledger_survives_save_and_load() {
        let mut w = wells_with(9);
        let (p, _) = find(&w, "water");
        w.draw(p, 1, 1_000_000);
        let bytes = w.save();
        let mut back = wells_with(9);
        back.load(&bytes).unwrap();
        assert_eq!(back.save(), bytes);
    }
}
