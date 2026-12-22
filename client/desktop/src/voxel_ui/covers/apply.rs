//! 把表单里填的内容换回设置文本。

use super::{tier, FormTarget, MODES, SOURCES};
use crate::voxel_ui::VoxelUi;
use mw_play::sorter_api::cover::{cover_item, inline_item, CoverWant, InlineWant};
use mw_ui::i18n::tr;
use mw_ui::{FormChoice, FormValue};
use mw_world::BlockPos;

impl VoxelUi {
    pub(super) fn form_specs(
        &self,
        target: &FormTarget,
        form: &FormChoice,
    ) -> Result<(BlockPos, Vec<String>), String> {
        let reg = self.ui.items();
        let keys = |v: Option<&FormValue>| -> Vec<String> {
            match v {
                Some(FormValue::Items(ids)) => {
                    ids.iter().map(|&i| reg.get(i).key.clone()).collect()
                }
                _ => Vec::new(),
            }
        };
        let at = |i: usize| match form.values.get(i) {
            Some(FormValue::Choice(v)) => *v,
            _ => 0,
        };
        let num = |v: Option<&FormValue>| match v {
            Some(FormValue::Number(n)) => *n,
            _ => 0,
        };
        match target {
            FormTarget::Cover(t) => {
                if form.remove {
                    return Ok((t.pos, vec![cover_item(t.face, None)]));
                }
                let item = t.item.as_str();
                let pull = at(0) == 1;
                let listed = keys(form.values.last());
                let listed: Vec<&str> = listed.iter().map(String::as_str).collect();
                let want = if item.starts_with("cover_push") {
                    CoverWant::Push {
                        pull,
                        tier: tier(item),
                        keys: listed,
                    }
                } else if item.starts_with("cover_pump") {
                    CoverWant::Pump {
                        pull,
                        tier: tier(item),
                    }
                } else if item == "cover_meter" {
                    let Some(&key) = listed.first() else {
                        return Err(tr("ui.cover.need_item"));
                    };
                    CoverWant::Meter {
                        pull,
                        mode: MODES[at(1).min(MODES.len() - 1)],
                        n: num(form.values.get(2)),
                        key,
                    }
                } else if item == "cover_signal" {
                    CoverWant::Signal(SOURCES[at(0).min(SOURCES.len() - 1)])
                } else if item == "cover_readout" {
                    CoverWant::Readout
                } else {
                    CoverWant::Switch(num(form.values.first()).min(15) as u8)
                };
                Ok((t.pos, vec![cover_item(t.face, Some(&want))]))
            }
            FormTarget::Inline(pos, device) => {
                if *device == "base:inline_splitter" {
                    let shares = form.values.iter().map(|v| num(Some(v)) as u8).collect();
                    return Ok((*pos, vec![inline_item(&InlineWant::Share(shares))]));
                }
                let listed = keys(form.values.first());
                let names: Vec<&str> = listed.iter().map(String::as_str).collect();
                let mut specs = vec![inline_item(&InlineWant::Allow(names.clone()))];
                if *device == "base:inline_regulator" {
                    let n = num(form.values.get(1));
                    specs.extend(names.iter().map(|k| inline_item(&InlineWant::Count(k, n))));
                }
                Ok((*pos, specs))
            }
        }
    }
}
