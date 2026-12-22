//! 时域超分的启用与退路：在工作线程里编译时域超分要的一整套管线。
use super::{Built, Kit, Recipe, Stage, Temporal};
use crate::motion::Motion;
use crate::pipeline::Output;
use crate::targets::WIDE;
use crate::upscale::{self, Guides, Method, Source};
use crate::voxel::pipeline_set::PipelineSet;
use std::sync::mpsc::{Receiver, TryRecvError};
use wgpu::*;

/// 时域超分时场景颜色的格式。
pub(super) const TEMPORAL: Output = Output {
    format: WIDE,
    samples: 1,
};

impl Stage {
    /// 超分这一帧算好的运动与上一帧深度；没走时域超分、算法不提供或丢了历史时为 `None`。
    pub fn guides(&self) -> Option<Guides<'_>> {
        match &self.temporal {
            Temporal::Ready(kit) if self.targets.temporal.is_some() => kit.upscaler.guides(),
            _ => None,
        }
    }

    /// 当前算法不能再用：厂商算法先退到通用，通用算法再退到自研，都失败才退回普通放大。
    pub fn fail(&mut self, why: String) {
        // 编译到一半失败时还没有成品，按玩家选的算。
        let used = match &self.temporal {
            Temporal::Ready(kit) => kit.method,
            _ => self.quality.method,
        };
        if used == Method::XessSr && self.refused.is_none() {
            eprintln!("改用通用超分：{why}");
            self.refused = Some(why);
            self.restart();
            return;
        }
        if used == Method::General && self.refused.is_none() {
            eprintln!("改用自研超分：{why}");
            self.refused = Some(why);
            self.restart();
            return;
        }
        eprintln!("超分不可用，改用普通放大：{why}");
        self.temporal = Temporal::Failed(why);
    }

    /// 每帧开头推进后台编译。刚编好时返回区块渲染器要换上的管线。
    /// `wait` 供离屏渲染使用：等到编好再画，结果才可重复。
    pub fn advance(
        &mut self,
        device: &Device,
        queue: &Queue,
        source: &Source,
        recipe: impl FnOnce() -> Recipe,
        wait: bool,
    ) -> Option<PipelineSet> {
        if !self.quality.temporal {
            return None;
        }
        if matches!(self.temporal, Temporal::Off) {
            let method = match (&self.refused, self.quality.method) {
                (Some(_), Method::XessSr) => Method::General,
                (Some(_), Method::General) => Method::Own,
                _ => self.quality.method,
            };
            if let Some(why) = upscale::missing(device, source, method) {
                eprintln!("超分不可用，改用普通放大：{why}");
                self.temporal = Temporal::Failed(why.into());
                return None;
            }
            self.temporal = Temporal::Building(spawn(
                device,
                queue,
                (source, method, self.linear()),
                recipe(),
            ));
        }
        let Temporal::Building(job) = &self.temporal else {
            return None;
        };
        let gone = || Err("编译线程意外退出".into());
        let built = if wait {
            job.recv().unwrap_or_else(|_| gone())
        } else {
            match job.try_recv() {
                Ok(built) => built,
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => gone(),
            }
        };
        match built {
            Ok((kit, voxels)) => {
                self.temporal = Temporal::Ready(Box::new(kit));
                // 新算法还没有自己的贴图：让 [`Stage::fit`] 重建一遍，尺寸没变也不例外。
                self.targets.temporal = None;
                voxels
            }
            Err(why) => {
                self.fail(why);
                None
            }
        }
    }
}

/// 开始编译；`linear` 表示输入是线性亮度，结果从返回的接收端取。
fn spawn(
    device: &Device,
    queue: &Queue,
    (source, method, linear): (&Source, Method, bool),
    recipe: Recipe,
) -> Receiver<Built> {
    let (send, receive) = std::sync::mpsc::channel();
    let (device, queue, source) = (device.clone(), queue.clone(), source.clone());
    let work = move || {
        // 渲染器可能已经关掉，或玩家又改了设置，没人收也没关系。
        let _ = send.send(build(&device, &queue, (&source, method, linear), recipe));
    };
    // 线程开不出来时发送端随之丢掉，接收端会报“意外退出”。
    if let Err(e) = std::thread::Builder::new()
        .name("upscale pipelines".into())
        .spawn(work)
    {
        eprintln!("无法启动编译线程：{e}");
    }
    receive
}

fn build(
    device: &Device,
    queue: &Queue,
    (source, method, linear): (&Source, Method, bool),
    recipe: Recipe,
) -> Built {
    // 先试超分本身，不行就不必编译其余管线。
    let (upscaler, method) = upscale::create(device, queue, source, method, linear)?;
    let scope = device.push_error_scope(ErrorFilter::Validation);
    let passes = recipe.passes.build(device, TEMPORAL);
    let motion = Motion::new(device);
    if let Some(e) = pollster::block_on(scope.pop()) {
        return Err(e.to_string());
    }
    let voxels = recipe
        .voxels
        .map(|(layouts, pack)| layouts.build(device, &pack, TEMPORAL))
        .transpose()?;
    let kit = Kit {
        passes,
        motion,
        upscaler,
        method,
    };
    Ok((kit, voxels))
}
