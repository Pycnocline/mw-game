//! 暂存差量：物理状态的绝对替换，加上拟议给地形域的格子写入。

use crate::cells::Pos;
use crate::{codec, PhysicsState};
use mw_runtime::{Reader, Writer};
use mw_world::BlockId;
use std::collections::BTreeMap;

/// 一次物理意图的暂存结果。
///
/// 编码：`u8 有无状态`，有则带 `u32` 长度前缀的 v1 状态字节；再 `u32 条数`，
/// 每条 `i32 x, i32 y, i32 z, u32 方块编号`，位置严格升序，小端。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PhysicsStage {
    pub(crate) state: Option<PhysicsState>,
    pub(crate) sets: BTreeMap<Pos, BlockId>,
    pub(crate) broke: Vec<(Pos, BlockId)>,
    pub(crate) decayed: Vec<(Pos, BlockId)>,
    pub(crate) loose: Vec<Vec<(Pos, BlockId)>>,
}

impl PhysicsStage {
    /// 提交后的物理状态；没有写入时为 `None`。
    pub fn state(&self) -> Option<&PhysicsState> {
        self.state.as_ref()
    }

    /// 拟议给地形域的写入，按位置升序。
    pub fn sets(&self) -> impl Iterator<Item = (Pos, BlockId)> + '_ {
        self.sets.iter().map(|(p, b)| (*p, *b))
    }

    /// 因失去支撑碎掉或掉落的方块，供宿主换成物品。不入编码。
    pub fn broke(&self) -> &[(Pos, BlockId)] {
        &self.broke
    }

    /// 失去原木支撑后自然枯萎的树叶，供宿主结算树苗概率掉落。不入编码。
    pub fn decayed(&self) -> &[(Pos, BlockId)] {
        &self.decayed
    }

    /// [`crate::FallMode::Bodies`] 模式下待移交的悬空重力方块连通簇。不入编码。
    pub fn loose(&self) -> &[Vec<(Pos, BlockId)>] {
        &self.loose
    }
}

impl mw_runtime::action::Stage for PhysicsStage {
    fn is_empty(&self) -> bool {
        self.state.is_none() && self.sets.is_empty()
    }

    fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        match &self.state {
            Some(s) => {
                let bytes = codec::encode_v1(s);
                w.u8(1).bytes(&bytes);
            }
            None => {
                w.u8(0);
            }
        }
        w.u32(self.sets.len() as u32);
        for (p, b) in &self.sets {
            w.i32(p[0]).i32(p[1]).i32(p[2]).u32(b.0);
        }
        w.finish()
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        let mut stage = Self::default();
        match r.u8()? {
            0 => {}
            1 => {
                stage.state = Some(codec::decode_v1(r.bytes()?)?);
            }
            _ => return Err("物理差量状态标记无效".into()),
        }
        let n = r.u32()?;
        let mut prev: Option<Pos> = None;
        for _ in 0..n {
            let p = [r.i32()?, r.i32()?, r.i32()?];
            if prev.is_some_and(|q| q >= p) {
                return Err("物理差量位置未严格升序".into());
            }
            prev = Some(p);
            stage.sets.insert(p, BlockId(r.u32()?));
        }
        if !r.is_empty() {
            return Err("物理差量存在多余字节".into());
        }
        Ok(stage)
    }
}
