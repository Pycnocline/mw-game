//! 被动机器出货：待取产物折合成物品进宿主的出货盘。
use crate::FarmDeviceView;
use mw_runtime::sites::parse;
use mw_runtime::sites::world_link::Stocked;

impl Stocked for FarmDeviceView {
    fn stock(&self) -> Vec<(String, u64)> {
        let Some((item, each)) = shipped(self.kind) else {
            return Vec::new();
        };
        let n = u64::from(self.pending / each);
        if n == 0 {
            return Vec::new();
        }
        vec![(item.into(), n)]
    }
}

/// 出货的物品与一件折合的待取份数。集雨桶里的是水，不是物品。
/// 暂定：树液四份出一件树脂；苗圃出普通树苗。
fn shipped(kind: &str) -> Option<(&'static str, u32)> {
    match kind {
        "pond" | "large_pond" | "trap" => Some(("fish_raw", 1)),
        "sap_tap" => Some(("resin", 4)),
        "nursery" => Some(("sapling", 1)),
        _ => None,
    }
}

/// `unload 物品 件数`：从待取份数里扣掉出货的部分。
pub(super) fn unload(kind: &str, pending: &mut u32, args: &[&str]) -> Result<(), String> {
    let [item, n] = args else {
        return Err("应给出物品与件数".into());
    };
    let (name, each) = shipped(kind).ok_or("这台机器不出货")?;
    let n: u32 = parse(n)?;
    let used = n.checked_mul(each).filter(|u| *u <= *pending);
    match used {
        Some(used) if *item == name => *pending -= used,
        _ => return Err("没有这么多可出货".into()),
    }
    Ok(())
}
