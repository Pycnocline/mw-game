//! 站点页的线上编码：服务端查询窗口时回给联机客户端。
//!
//! 首行是魔数，其后每行一条、制表符分隔。按钮只传键：客户端回传键，服务端按当前页面核对。

use super::{SiteAction, SitePage, SiteValue};

const MAGIC: &str = "SIT1\n";

impl SitePage {
    /// 这段窗口内容是不是站点页。
    pub fn matches(data: &[u8]) -> bool {
        data.starts_with(MAGIC.as_bytes())
    }

    /// 编码成窗口内容。值里的制表符与换行换成空格。
    pub fn encode(&self) -> Vec<u8> {
        let clean = |s: &str| s.replace(['\t', '\n'], " ");
        let mut out = format!("{MAGIC}k\t{}\n", self.kind);
        for (key, value) in &self.rows {
            let (tag, v) = match value {
                SiteValue::Text(t) => ("t", t.as_str()),
                SiteValue::Key(k) => ("k", k.as_ref()),
                SiteValue::Item(i) => ("i", i.as_str()),
                SiteValue::Fluid(f) => ("f", f.as_str()),
            };
            out.push_str(&format!("r\t{key}\t{tag}\t{}\n", clean(v)));
        }
        for a in &self.actions {
            out.push_str(&format!("a\t{}\n", a.key));
        }
        out.into_bytes()
    }

    /// 解码窗口内容。
    pub fn decode(data: &[u8]) -> Result<Self, String> {
        let bad = || "站点页内容无法解析".to_owned();
        let text = std::str::from_utf8(data).map_err(|_| bad())?;
        let mut page = SitePage {
            kind: String::new().into(),
            rows: Vec::new(),
            actions: Vec::new(),
        };
        for line in text.strip_prefix(MAGIC).ok_or_else(bad)?.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            match parts.as_slice() {
                ["k", kind] => page.kind = kind.to_string().into(),
                ["r", key, tag, v] => {
                    let v = v.to_string();
                    let value = match *tag {
                        "t" => SiteValue::Text(v),
                        "k" => SiteValue::Key(v.into()),
                        "i" => SiteValue::Item(v),
                        "f" => SiteValue::Fluid(v),
                        _ => return Err(bad()),
                    };
                    page.rows.push((key.to_string().into(), value));
                }
                ["a", key] => page.actions.push(SiteAction {
                    key: key.to_string().into(),
                    target: "".into(),
                    op: "".into(),
                    args: "".into(),
                }),
                _ => return Err(bad()),
            }
        }
        Ok(page)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_survives_the_wire_with_action_keys_only() {
        let page = SitePage {
            kind: "lab".into(),
            rows: vec![
                ("bank".into(), SiteValue::Text("1 / 3".into())),
                ("lab".into(), SiteValue::Key("idle".into())),
                ("short".into(), SiteValue::Item("circuit".into())),
                ("short".into(), SiteValue::Fluid("water".into())),
            ],
            actions: vec![SiteAction {
                key: "power_on".into(),
                target: "t".into(),
                op: "power".into(),
                args: "1 2".into(),
            }],
        };
        let data = page.encode();
        assert!(SitePage::matches(&data));
        let back = SitePage::decode(&data).unwrap();
        assert_eq!((back.kind, back.rows), (page.kind, page.rows));
        assert_eq!(back.actions[0].key, "power_on");
        assert!(back.actions[0].op.is_empty());
    }
}
