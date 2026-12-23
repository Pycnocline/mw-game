//! 把一个空间的全部方块打成一段字节，联机时整份发给客户端。
//!
//! 每页自带方块名称，两边方块编号不同也读得对。首尾相接的尺寸也在里面，
//! 收到的一方不用猜；附加数据不在里面，由调用方另外传。
use crate::save::{corrupt, decode_page, encode_page};
use crate::space::{page_of, Space, Wrap};
use mw_save::{Reader, SaveError, Writer};
use mw_world::BlockRegistry;
use std::collections::BTreeSet;

impl Space {
    /// 打包尺寸和现有的全部方块。
    #[must_use]
    pub fn pack(&self, registry: &dyn BlockRegistry) -> Vec<u8> {
        let filled = self.chunks().filter(|(_, chunk)| !chunk.is_empty());
        let pages: BTreeSet<_> = filled.map(|(p, _)| page_of(p.origin())).collect();
        let mut w = Writer::new();
        let [x, z] = self.wrap.map_or([0, 0], Wrap::sizes);
        w.i32(x).i32(z).u32(pages.len() as u32);
        for page in pages {
            for v in page {
                w.i32(v);
            }
            w.bytes(&encode_page(self, page, registry));
        }
        w.finish()
    }

    /// 解开 [`Space::pack`] 的结果。第二项是登记表里找不到、已换成空气的方块名称。
    ///
    /// # Errors
    ///
    /// 内容损坏时返回原因。
    pub fn unpack(
        bytes: &[u8],
        registry: &dyn BlockRegistry,
    ) -> Result<(Self, Vec<String>), SaveError> {
        let mut r = Reader::new(bytes);
        let (x, z) = (r.u32().map_err(corrupt)?, r.u32().map_err(corrupt)?);
        let wrap = Wrap::read(x, z).ok_or_else(|| corrupt("首尾相接的尺寸不对"))?;
        let mut space = Self::new(wrap);
        let mut missing = BTreeSet::new();
        for _ in 0..r.u32().map_err(corrupt)? {
            let mut page = [0; 3];
            for v in &mut page {
                *v = r.i32().map_err(corrupt)?;
            }
            let body = r.bytes().map_err(corrupt)?;
            decode_page(&mut space, page, body, registry, &mut missing)?;
        }
        if !r.is_empty() {
            return Err(corrupt("打包内容之后还有多余的字节"));
        }
        Ok((space, missing.into_iter().collect()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{BlockDef, BlockId, BlockPos, Registry, AIR};

    fn registry(names: &[&str]) -> Registry {
        let mut out = Registry::new();
        for name in names {
            out.register(BlockDef::solid(name, 1)).unwrap();
        }
        out
    }

    #[test]
    fn blocks_survive_a_trip_to_a_client_with_other_numbers() {
        let (here, there) = (registry(&["t:a", "t:b"]), registry(&["t:b", "t:c", "t:a"]));
        let wrap = Wrap::new(480, 80);
        let mut space = Space::new(wrap);
        let cells = [
            ([0, -1, 0], "t:a"),
            ([479, 3, 79], "t:b"),
            ([200, -3, 40], "t:a"),
        ];
        for ([x, y, z], name) in cells {
            space.set(BlockPos::new(x, y, z), here.lookup(name).unwrap());
        }
        let bytes = space.pack(&here);
        let (back, missing) = Space::unpack(&bytes, &there).unwrap();
        assert_eq!(back.wrap(), wrap, "尺寸要一起带到");
        assert!(missing.is_empty());
        assert_eq!(back.cells().len(), cells.len());
        for ([x, y, z], name) in cells {
            assert_eq!(Some(back.get(BlockPos::new(x, y, z))), there.lookup(name));
        }
        let (bare, missing) = Space::unpack(&bytes, &registry(&["t:b"])).unwrap();
        assert_eq!(missing, ["t:a"]);
        assert_eq!(bare.get(BlockPos::new(0, -1, 0)), AIR);
        assert_ne!(bare.get(BlockPos::new(-1, 3, -1)), BlockId(0));

        assert!(Space::unpack(&bytes[..bytes.len() - 1], &there).is_err());
        assert!(Space::unpack(&[&bytes[..], &[0]].concat(), &there).is_err());
    }
}
