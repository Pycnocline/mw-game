//! 小型发生器页：种类、状态、燃料与功率。燃料按钮从背包里放入。

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_magic::{GeneratorKind, GeneratorView, GENERATOR_BLOCKS};
use mw_runtime::sites::power_link::Generates;
use mw_runtime::sites::SiteViews;
use mw_runtime::{BlockPos, World};

/// 页面上给按钮的燃料至多几种，其余仍可从格子里放入。
const BUTTONS: usize = 4;

pub(super) fn is_block(block: &str) -> bool {
    GENERATOR_BLOCKS.iter().any(|(b, _)| *b == block)
}

pub(super) fn describe(sim: &World, [x, y, z]: [i32; 3]) -> Option<SitePage> {
    let (_, views) = sim.snapshot::<SiteViews<GeneratorView>>()?;
    views.get(&BlockPos::new(x, y, z)).map(|v| page(v))
}

fn page(view: &GeneratorView) -> SitePage {
    let state = match view.kind {
        _ if view.offer_mu() > 0 => "gen_ready",
        GeneratorKind::Thermal => "gen_no_difference",
        GeneratorKind::Decay => "gen_no_essence",
        _ => "gen_no_fuel",
    };
    let mut rows = vec![
        ("gen_state".into(), SiteValue::Key(state.into())),
        (
            "gen_output".into(),
            SiteValue::Text(view.output.to_string()),
        ),
    ];
    if view.kind != GeneratorKind::Thermal {
        if let Some((item, n)) = &view.fuel {
            if !item.is_empty() {
                rows.push(("input_item".into(), SiteValue::Item(item.clone())));
            }
            rows.push(("input_count".into(), SiteValue::Text(n.to_string())));
        }
        let reserve = (view.reserve_mu / 1000).to_string();
        rows.push(("gen_reserve".into(), SiteValue::Text(reserve)));
    }
    let actions = view
        .kind
        .fuels()
        .iter()
        .take(BUTTONS)
        .map(|item| SiteAction {
            key: format!("put:{item}:1").into(),
            target: "".into(),
            op: "".into(),
            args: "".into(),
        })
        .collect();
    SitePage {
        kind: "generator".into(),
        rows,
        actions,
    }
}
