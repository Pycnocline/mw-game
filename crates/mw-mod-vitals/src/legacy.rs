//! 旧桌面 `vitals.txt` 的导入：可选首行 `respawn x y z`，随后 `生命 氧气毫秒`。

use crate::{VitalsConfig, VitalsRec};
use mw_vitals::Vitals;

/// 旧文件解析结果。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Legacy {
    /// 体征记录。读不懂或生命为 0 时给满生命，不会读档即死；死亡序号从 0 起。
    pub rec: VitalsRec,
    /// 首行里的个人重生点。归玩家域，本域只负责读出，不使用。
    pub respawn: Option<[f64; 3]>,
}

/// 解析旧 `vitals.txt` 文本，不会失败：与 `Vitals::restore` 同样宽容。
pub fn parse_legacy(cfg: &VitalsConfig, text: &str) -> Legacy {
    let mut respawn = None;
    let mut rest = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        match line.strip_prefix("respawn") {
            Some(tail) if i == 0 && tail.starts_with(char::is_whitespace) => {
                respawn = parse_point(tail);
            }
            _ => rest.push(line),
        }
    }
    let mut v = Vitals::new(cfg.clone());
    v.restore(&rest.join("\n"));
    Legacy {
        rec: VitalsRec::from_vitals(&v, 0, 0, false),
        respawn,
    }
}

fn parse_point(s: &str) -> Option<[f64; 3]> {
    let mut it = s.split_whitespace().map(|t| t.parse::<f64>().ok());
    let p = [it.next()??, it.next()??, it.next()??];
    (it.next().is_none() && p.iter().all(|x| x.is_finite())).then_some(p)
}
