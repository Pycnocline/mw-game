//! 管线标签与标签外观的存档：各占一个域，字节编码在 `mw-logistics::tag_codec`。
//!
//! 读不出的域只报告那一域，对应的表保持读档前的样子，另一域和游戏照常运行。

use super::conduits::Conduits;
use mw_logistics::arrow::Arrows;
use mw_logistics::tag::TagMap;
use mw_logistics::tag_codec::{decode_looks, decode_tags, encode_looks, encode_tags};
use mw_logistics::tag_look::TagLooks;
use mw_runtime::{load_all, save_all, Persist, StateStore};

struct TagsDomain<'a>(&'a mut TagMap);
struct LooksDomain<'a>(&'a mut TagLooks);
struct ArrowsDomain<'a>(&'a mut Arrows);

impl Persist for ArrowsDomain<'_> {
    fn domain(&self) -> &'static str {
        "conduit-arrows"
    }

    fn save_state(&self) -> Vec<u8> {
        self.0.encode()
    }

    fn load_state(&mut self, bytes: &[u8]) -> Result<(), String> {
        *self.0 = Arrows::decode(bytes)?;
        Ok(())
    }
}

impl Persist for TagsDomain<'_> {
    fn domain(&self) -> &'static str {
        "conduit-tags"
    }

    fn save_state(&self) -> Vec<u8> {
        encode_tags(self.0)
    }

    fn load_state(&mut self, bytes: &[u8]) -> Result<(), String> {
        *self.0 = decode_tags(bytes)?;
        Ok(())
    }
}

impl Persist for LooksDomain<'_> {
    fn domain(&self) -> &'static str {
        "conduit-looks"
    }

    fn save_state(&self) -> Vec<u8> {
        encode_looks(self.0)
    }

    fn load_state(&mut self, bytes: &[u8]) -> Result<(), String> {
        *self.0 = decode_looks(bytes)?;
        Ok(())
    }
}

impl Conduits {
    /// 写进存储。返回没写成的域和原因，供界面提示。
    pub fn save_state(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let (tags, looks, arrows) = self.tables_mut();
        let (tags, looks, arrows) = (TagsDomain(tags), LooksDomain(looks), ArrowsDomain(arrows));
        save_all(store, &[&tags, &looks, &arrows])
            .into_iter()
            .map(|(d, e)| format!("{d}：{e}"))
            .collect()
    }

    /// 从存储还原。没存过的域保持原样，读不出的域记在返回值里，那张表不变。
    pub fn load_state(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        self.tables_replaced();
        let (tags, looks, arrows) = self.tables_mut();
        let (mut tags, mut looks, mut arrows) =
            (TagsDomain(tags), LooksDomain(looks), ArrowsDomain(arrows));
        load_all(store, &mut [&mut tags, &mut looks, &mut arrows])
    }
}
