//! 游戏里的监控屏：每路探头画一张小贴图，再贴到屏上。
//!
//! 对外只有 [`Renderer::set_monitors`]。贴图轮流重画，每帧最多一路；没有屏时什么都不建、
//! 什么都不画。画面本身见 `voxel/monitor.rs`。

mod screens;

use crate::effect::FrameInputs;
use crate::voxel::monitor::FeedView;
use crate::voxel::pipeline_set::PipelineSet;
use crate::voxel::VoxelRenderer;
use crate::Renderer;
use mw_scene::voxel::monitor::{feeds, Feed, Monitor};
use screens::Screens;
use std::collections::HashMap;
use wgpu::*;

/// 同一路画面至少隔这么多帧重画一次（60 帧时约每秒 12 张）。
const EVERY: u64 = 5;

struct Kit {
    pipelines: PipelineSet,
    feeds: HashMap<Feed, Slot>,
    screens: Screens,
}

struct Slot {
    view: FeedView,
    /// 画上一张时的帧号；还没画成过为 `None`。
    drawn: Option<u64>,
}

#[derive(Default)]
pub(crate) struct Monitors {
    wanted: Vec<Monitor>,
    kit: Option<Kit>,
    frame: u64,
    /// 管线建不起来时记下原因，不再反复试。
    broken: Option<String>,
}

impl Monitors {
    /// 主通道之前：挑一路最久没画的重画，再备好屏面。
    pub fn prepare(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        voxels: &VoxelRenderer,
        frame: &FrameInputs,
    ) {
        if self.wanted.is_empty() || self.broken.is_some() {
            self.kit = None;
            return;
        }
        if self.kit.is_none() {
            match voxels.monitor_pipelines(device) {
                Ok(pipelines) => {
                    self.kit = Some(Kit {
                        pipelines,
                        feeds: HashMap::new(),
                        screens: Screens::default(),
                    });
                }
                Err(why) => {
                    eprintln!("监控画面建不起来：{why}");
                    self.broken = Some(why);
                    return;
                }
            }
        }
        let Some(kit) = &mut self.kit else { return };
        self.frame += 1;
        let origin = frame.origin;
        let eye = frame.eye;
        let wanted = feeds(&self.wanted, eye, origin);
        kit.feeds.retain(|f, _| wanted.contains(f));
        for feed in &wanted {
            kit.feeds.entry(*feed).or_insert_with(|| Slot {
                view: voxels.monitor_view(device),
                drawn: None,
            });
        }
        let now = self.frame;
        let due = wanted
            .iter()
            .filter(|f| {
                kit.feeds[f]
                    .drawn
                    .is_none_or(|at| now.saturating_sub(at) >= EVERY)
            })
            .min_by_key(|f| kit.feeds[f].drawn);
        if let Some((feed, slot)) = due.and_then(|f| Some((f, kit.feeds.get_mut(f)?))) {
            if voxels.draw_monitor_view(queue, encoder, &kit.pipelines, &mut slot.view, feed) {
                slot.drawn = Some(now);
            }
        }
        let seen = self.wanted.iter().filter(|m| m.seen_from(eye, origin));
        let ready = |m: &Monitor| {
            let slot = kit.feeds.get(&m.feed()?)?;
            slot.drawn.map(|_| &slot.view.color)
        };
        kit.screens.prepare(device, queue, frame, seen, ready);
    }

    /// 画进场景通道。
    pub fn draw(&self, pass: &mut RenderPass<'_>) {
        if let Some(kit) = &self.kit {
            kit.screens.draw(pass);
        }
    }
}

impl Renderer {
    /// 这一帧有哪些监控屏在放画面。位置是世界坐标。
    pub fn set_monitors(&mut self, monitors: Vec<Monitor>) {
        self.monitors.wanted = monitors;
    }
}
