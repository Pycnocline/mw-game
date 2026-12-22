//! 管件设置窗口的内容：一格管件上现有的入口过滤与分拣名单，供联机客户端回显。
//!
//! 与 [`crate::MachineWindow`] 走同一条窗口查询，靠首字节区分：机器窗口首字节是版本号，
//! 这里是 [`TAG`]。内容就是 [`crate::Industry::config_of`] 的设置文本行。

use crate::FactoryState;
use mw_world::BlockPos;

/// 首字节标记，与机器窗口的版本字节不同。
pub const TAG: u8 = b'P';

/// 面件设置附在任意窗口内容前面时的标记。
const COVERS: &[u8] = b"\xffCVR";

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

    /// 拆开窗口内容前面附带的面件设置：返回设置行（没有附带即空）与原内容。
    pub fn split_covers(bytes: &[u8]) -> Result<(Vec<String>, &[u8]), String> {
        let Some(rest) = bytes.strip_prefix(COVERS) else {
            return Ok((Vec::new(), bytes));
        };
        let (len, rest) = rest.split_first_chunk::<4>().ok_or("面件设置被截断")?;
        let len = u32::from_le_bytes(*len) as usize;
        if rest.len() < len {
            return Err("面件设置被截断".into());
        }
        let (head, inner) = rest.split_at(len);
        Ok((Self::decode(head)?.lines, inner))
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
    /// 这一格装着面件时，把设置附在窗口内容 `data` 前面，联机客户端据此按现值开面件窗口；
    /// 没装面件时原样返回。
    pub fn with_covers(&self, pos: BlockPos, rev: u64, data: Option<Vec<u8>>) -> Option<Vec<u8>> {
        let lines: Vec<String> = (self.industry.covers.at(pos))
            .map(|(face, c)| self.industry.cover_text(face, c))
            .collect();
        if lines.is_empty() {
            return data;
        }
        let head = PipeWindow { rev, lines }.encode();
        let mut out = COVERS.to_vec();
        out.extend((head.len() as u32).to_le_bytes());
        out.extend(head);
        out.extend(data.unwrap_or_default());
        Some(out)
    }

    /// 一格管件的设置窗口；那里不是物品管为 `None`。`rev` 由宿主传入。
    pub fn pipe_window(&self, pos: BlockPos, rev: u64) -> Option<PipeWindow> {
        let industry = &self.industry;
        let settings = industry.pipes().has_cell(pos)
            || industry.pipes().is_route(pos)
            || industry.inline.has(pos)
            || industry.controllers.has(pos);
        settings.then(|| PipeWindow {
            rev,
            lines: self.industry.config_of(pos),
        })
    }
}
