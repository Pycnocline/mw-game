//! 世界读写泵：把站点排在请求箱里的世界读写（见 `mw_runtime::sites::world_link`）交给世界执行，
//! 再用普通站点命令把结果答复回去。单机直接接世界，服务端把 [`WorldAccess`] 接到自己的授权与交接日志，
//! 站点代码两边相同。

use crate::SiteHost;
use mw_runtime::sites::world_link::{WorldRequest, WorldRequests};
use mw_runtime::sites::SiteViews;
use mw_world::BlockPos;

/// 宿主给泵的世界读写口。方块用名字表示，站点不认识编号。
pub trait WorldAccess {
    /// 读一格的方块名；区块没载入时返回 `None`。
    fn block_name(&self, pos: BlockPos) -> Option<String>;
    /// 把一格换成指定方块；方块名不存在或格子不可写时返回 `false`。
    fn set_block(&mut self, pos: BlockPos, name: &str) -> bool;
}

impl SiteHost {
    /// 执行 `target` 站点（视图类型 `V`）当前挂着的世界请求并答复，返回处理的请求数。
    ///
    /// 顺序固定：站点位置升序、编号升序，所以同样的世界与请求在单机与服务端结果相同。
    /// 答复命令失败（例如站点已被拆）时不再重试，请求随站点消失。
    pub fn pump_world<V: WorldRequests + Send + Sync + 'static>(
        &mut self,
        target: &str,
        world: &mut dyn WorldAccess,
    ) -> usize {
        let jobs: Vec<(BlockPos, Vec<WorldRequest>)> = match self.snapshot::<SiteViews<V>>() {
            Some(views) => views
                .iter()
                .map(|(p, v)| (BlockPos::new(p.x, p.y, p.z), v.world_requests()))
                .filter(|(_, r)| !r.is_empty())
                .collect(),
            None => return 0,
        };
        let mut done = 0;
        for (pos, requests) in jobs {
            for request in requests {
                let (op, args) = match request {
                    WorldRequest::Read { id, offsets } => {
                        let names: Vec<String> = offsets
                            .iter()
                            .map(|o| {
                                world
                                    .block_name(pos.offset(*o))
                                    .unwrap_or_else(|| "?".into())
                            })
                            .collect();
                        ("world", format!("{id} {}", names.join(" ")))
                    }
                    WorldRequest::Write {
                        id,
                        offset,
                        block,
                        expect,
                    } => {
                        let at = pos.offset(offset);
                        let matches = expect
                            .as_deref()
                            .is_none_or(|e| world.block_name(at).as_deref() == Some(e));
                        let ok = matches && world.set_block(at, &block);
                        ("done", format!("{id} {}", u8::from(ok)))
                    }
                };
                if let Err(e) = self.command(target, op, pos, &args) {
                    eprintln!("世界请求答复失败：{e}");
                }
                done += 1;
            }
        }
        done
    }
}
