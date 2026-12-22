//! 在工作线程里编译时域超分要的一整套管线。
use super::{Built, Kit, Recipe, TEMPORAL};
use crate::motion::Motion;
use crate::upscale::{self, Method, Source};
use std::sync::mpsc::Receiver;
use wgpu::*;

/// 开始编译；结果从返回的接收端取。
pub(super) fn spawn(
    device: &Device,
    queue: &Queue,
    (source, method): (&Source, Method),
    recipe: Recipe,
) -> Receiver<Built> {
    let (send, receive) = std::sync::mpsc::channel();
    let (device, queue, source) = (device.clone(), queue.clone(), source.clone());
    let work = move || {
        // 渲染器可能已经关掉，或玩家又改了设置，没人收也没关系。
        let _ = send.send(build(&device, &queue, (&source, method), recipe));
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
    (source, method): (&Source, Method),
    recipe: Recipe,
) -> Built {
    // 先试超分本身，不行就不必编译其余管线。
    let (upscaler, method) = upscale::create(device, queue, source, method)?;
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
