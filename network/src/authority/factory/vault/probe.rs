//! 探针读数：通道结果、本网通道用量、没接上的设备位置。内容与单机一致。

use super::super::FactoryHost;
use mw_vault_host::Verdict;
use mw_world::BlockPos;

/// 没接上通道的设备最多列出几台。
const SHOWN: usize = 4;

impl FactoryHost {
    /// `pos` 处线缆断面的掩码。
    pub(in crate::authority) fn vault_cut(&self, pos: [i32; 3]) -> u8 {
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        self.vault.as_ref().map_or(0, |v| v.net.site().cut_mask(at))
    }

    /// `center` 周围有断面的线缆。
    pub(in crate::authority) fn vault_cuts(
        &self,
        [x, y, z]: [i32; 3],
        radius: i32,
    ) -> Vec<([i32; 3], u8)> {
        let Some(v) = self.vault.as_ref() else {
            return Vec::new();
        };
        let near = v.net.site().cuts_near(BlockPos::new(x, y, z), radius);
        near.into_iter()
            .map(|(p, m)| ([p.x, p.y, p.z], m))
            .collect()
    }

    /// `pos` 处的探针读数；服务端没装库网返回 `None`。
    pub(in crate::authority) fn vault_probe(&mut self, pos: [i32; 3]) -> Option<String> {
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        let net = &self.vault.as_ref()?.net;
        let site = net.site();
        if site.role_at(at).is_none() {
            return Some("这里不是库网的线缆、控制核或设备".into());
        }
        let mut lines: Vec<String> = net.verdict(at).iter().map(verdict_text).collect();
        if let Some(usage) = site.usage_at(at) {
            lines.push(format!("通道已用 {} / {}", usage.used, usage.total));
            let places: Vec<String> = usage
                .offline
                .iter()
                .take(SHOWN)
                .filter_map(|&id| site.device_pos(id))
                .map(|p| format!("({}, {}, {})", p.x, p.y, p.z))
                .collect();
            if !usage.offline.is_empty() {
                let count = usage.offline.len();
                lines.push(format!("{count} 台设备没接上：{}", places.join(" ")));
            }
        }
        Some(lines.join(" · "))
    }
}

fn verdict_text(v: &Verdict) -> String {
    match v {
        Verdict::Online { hops } => format!("在线，距离 {hops} 格线缆"),
        Verdict::NoChannel => "离线：全网通道已满，需要更多控制核".into(),
        Verdict::NeedsController => "离线：小网设备超过 6 台，需要控制核".into(),
        Verdict::Unreachable => "离线：没有挨着任何线缆或控制核".into(),
    }
}
