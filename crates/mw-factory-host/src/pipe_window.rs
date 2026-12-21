//! 管件设置窗口的内容：一格管件上现有的入口过滤与分拣名单，供联机客户端回显。
//!
//! 与 [`crate::MachineWindow`] 走同一条窗口查询，靠首字节区分：机器窗口首字节是版本号，
//! 这里是 [`TAG`]。内容就是 [`crate::Industry::config_of`] 的设置文本行。

use crate::FactoryState;
use mw_world::BlockPos;

/// 首字节标记，与机器窗口的版本字节不同。
pub const TAG: u8 = b'P';

/// 一格管件上的设置。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PipeWindow {
    /// 工厂域修订。
    pub rev: u64,
    /// 设置文本行，见 `Industry::config_of`。
    pub lines: Vec<String>,
}

impl PipeWindow {
    /// 这段字节是不是管件窗口（而不是机器窗口）。
    pub fn is_pipe(bytes: &[u8]) -> bool {
        bytes.first() == Some(&TAG)
    }

    /// 编码为规范小端字节。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![TAG];
        out.extend(self.rev.to_le_bytes());
        out.extend((self.lines.len() as u16).to_le_bytes());
        for l in &self.lines {
            out.extend((l.len() as u16).to_le_bytes());
            out.extend(l.as_bytes());
        }
        out
    }

    /// 解码并拒绝截断、错误标记与多余字节。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = bytes;
        let mut take = |n: usize| -> Result<&[u8], String> {
            if r.len() < n {
                return Err("管件窗口被截断".into());
            }
            let (a, b) = r.split_at(n);
            r = b;
            Ok(a)
        };
        if take(1)?[0] != TAG {
            return Err("不是管件窗口".into());
        }
        let rev = u64::from_le_bytes(take(8)?.try_into().map_err(|_| "长度")?);
        let count = u16::from_le_bytes(take(2)?.try_into().map_err(|_| "长度")?);
        let mut lines = Vec::new();
        for _ in 0..count {
            let len = u16::from_le_bytes(take(2)?.try_into().map_err(|_| "长度")?) as usize;
            let text = std::str::from_utf8(take(len)?).map_err(|_| "设置不是文本")?;
            lines.push(text.to_owned());
        }
        if !r.is_empty() {
            return Err("管件窗口有多余字节".into());
        }
        Ok(Self { rev, lines })
    }
}

impl FactoryState {
    /// 一格管件的设置窗口；那里不是物品管为 `None`。`rev` 由宿主传入。
    pub fn pipe_window(&self, pos: BlockPos, rev: u64) -> Option<PipeWindow> {
        (self.industry.pipes().has_cell(pos) || self.industry.pipes().is_route(pos)).then(|| {
            PipeWindow {
                rev,
                lines: self.industry.config_of(pos),
            }
        })
    }
}
