//! 发电站控制台的停堆按钮：页面给出哪一座设成多少，这里给那座堆芯发它自己的阀门设置。
//!
//! 单机直接设，联机发 `Configure` 命令到堆芯的位置，权限由服务端按那个位置核对。

use super::machine::KIND_CONFIGURE;
use super::{MachineCmd, VoxelUi};
use mw_play::{parse_station_valve, SiteAction, SiteValue, VoxelGame, SCRAM_ALL};
use mw_ui::i18n::{tr, tr_args};
use mw_world::BlockPos;

/// 按钮文字；不是停堆按钮为 `None`。
pub(super) fn label(key: &str) -> Option<String> {
    let (number, _, want) = parse_station_valve(key)?;
    let text = match want {
        0 => "ui.site.act.scram",
        _ => "ui.site.act.restart",
    };
    Some(tr_args(text, &[("n", &number.to_string())]))
}

/// 停着的设备那一行：键里带着种类和台数。不是这种行为 `None`。
pub(super) fn row(key: &str, value: &SiteValue) -> Option<String> {
    let (kind, n) = key.strip_prefix("station_idle.")?.rsplit_once('.')?;
    let SiteValue::Key(why) = value else {
        return None;
    };
    let why = tr(&format!("ui.site.value.{why}"));
    let line = format!("ui.site.row.station_idle.{kind}");
    Some(tr_args(&line, &[("n", n), ("v", &why)]))
}

/// 按下 `key` 要改的堆芯与设定；不是停堆按钮为空。
fn orders(key: &str, page: &[SiteAction]) -> Vec<([i32; 3], u64)> {
    let one = |k: &str| parse_station_valve(k).map(|(_, pos, want)| (pos, want));
    if key != SCRAM_ALL {
        return one(key).into_iter().collect();
    }
    let all = page.iter().filter_map(|a| one(&a.key));
    all.filter(|&(_, want)| want == 0).collect()
}

impl VoxelUi {
    /// 停堆或恢复。不是这类按钮返回 `None`，交给别的处理；否则返回失败提示（没有失败为空）。
    pub(super) fn press_station(
        &mut self,
        game: &mut VoxelGame,
        key: &str,
        page: &[SiteAction],
        remote: bool,
    ) -> Option<Option<String>> {
        let orders = orders(key, page);
        if orders.is_empty() {
            return None;
        }
        let mut failed = None;
        for (pos, want) in orders {
            if remote {
                self.local.machine_cmds.push(MachineCmd {
                    pos,
                    kind: KIND_CONFIGURE,
                    item: mw_play::valve_item(want),
                    count: 1,
                });
            } else if !game.set_turbine_valve(BlockPos::new(pos[0], pos[1], pos[2]), want) {
                failed = Some(tr("desk.vui.station_gone"));
            }
        }
        Some(failed)
    }
}

#[cfg(test)]
mod tests {
    use super::orders;
    use mw_play::SiteAction;

    #[test]
    fn stopping_everything_leaves_the_ones_already_stopped_alone() {
        let page: Vec<SiteAction> = [
            "scram_all",
            "valve:1:1 2 3:0",
            "valve:2:4 5 6:32000",
            "valve:3:7 8 9:0",
        ]
        .map(|key| SiteAction {
            key: key.into(),
            target: "".into(),
            op: "".into(),
            args: "".into(),
        })
        .into();
        assert_eq!(orders("scram_all", &page), [([1, 2, 3], 0), ([7, 8, 9], 0)]);
        assert_eq!(orders("valve:2:4 5 6:32000", &page), [([4, 5, 6], 32_000)]);
        assert!(orders("register", &page).is_empty());
    }
}
