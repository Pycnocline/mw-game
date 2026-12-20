//! 暂存差量：整份台账与时钟的绝对写入，加本批产生的事件。

use crate::ActorEvent;
use mw_runtime::{ActorBook, Reader, Writer};

/// 编码：`u8 有无写入`；有则 `bytes 台账（v1）`、`u64 时钟`；随后 `u32 事件数` 与各事件。
///
/// 写入是绝对的“台账 := X、时钟 := Y”，同一差量重复提交结果相同。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ActorsStage {
    pub(crate) after: Option<(ActorBook, u64)>,
    pub(crate) events: Vec<ActorEvent>,
}

impl ActorsStage {
    /// 本差量里的事件。
    pub fn events(&self) -> &[ActorEvent] {
        &self.events
    }
}

impl mw_runtime::action::Stage for ActorsStage {
    fn is_empty(&self) -> bool {
        self.after.is_none()
    }

    fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        match &self.after {
            None => {
                w.u8(0);
            }
            Some((book, clock)) => {
                let mut b = Writer::new();
                book.encode(&mut b);
                w.u8(1).bytes(&b.finish()).u64(*clock);
            }
        }
        w.u32(self.events.len() as u32);
        self.events.iter().for_each(|e| e.encode(&mut w));
        w.finish()
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        let after = match r.u8()? {
            0 => None,
            1 => {
                let raw = r.bytes()?;
                let book = ActorBook::decode_mapped(&mut Reader::new(raw), None)?;
                Some((book, r.u64()?))
            }
            t => return Err(format!("非法生物差量标记 {t}")),
        };
        let n = r.u32()? as usize;
        if n > bytes.len() {
            return Err("生物差量事件数越界".into());
        }
        let events = (0..n)
            .map(|_| ActorEvent::decode(&mut r))
            .collect::<Result<_, _>>()?;
        if !r.is_empty() {
            return Err("生物差量存在多余字节".into());
        }
        Ok(Self { after, events })
    }
}
