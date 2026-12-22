//! 窗口的整体布局。

use crate::state::State;
use crate::{lanes, source, states, strip, tables};
use egui::{CentralPanel, Key, Panel, ScrollArea, Ui};
use std::path::PathBuf;

enum Pick {
    Open(PathBuf),
    Base(PathBuf),
}

fn files(ui: &mut Ui, state: &mut State) {
    ui.heading("录制");
    if ui.button("从运行中的游戏抓一份").clicked() {
        state.attempt(State::grab);
    }
    if ui.button("刷新列表").clicked() {
        state.files = source::recent();
    }
    ui.separator();
    let mut pick = None;
    ScrollArea::vertical().show(ui, |ui| {
        if state.files.is_empty() {
            ui.label("还没有录制。用 --probe 启动游戏，卡顿时会自动存一份。也可以把文件拖进来。");
        }
        for path in &state.files {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            ui.horizontal(|ui| {
                if ui.selectable_label(state.title == name, &*name).clicked() {
                    pick = Some(Pick::Open(path.clone()));
                }
                if ui.small_button("作对比").clicked() {
                    pick = Some(Pick::Base(path.clone()));
                }
            });
        }
    });
    match pick {
        Some(Pick::Open(p)) => state.attempt(|s| s.open(&p)),
        Some(Pick::Base(p)) => state.attempt(|s| s.open_base(&p)),
        None => {}
    }
}

fn input(ui: &Ui, state: &mut State) {
    let (step, dropped) = ui.input(|i| {
        let back = i.key_pressed(Key::ArrowLeft) as isize;
        let on = i.key_pressed(Key::ArrowRight) as isize;
        let files = i.raw.dropped_files.iter();
        (on - back, files.filter_map(|f| f.path.clone()).next_back())
    });
    if step != 0 {
        state.step(step);
    }
    if let Some(path) = dropped {
        state.attempt(|s| s.open(&path));
    }
}

fn notice(ui: &mut Ui, state: &State) {
    if let Some(e) = &state.notice {
        ui.colored_label(egui::Color32::from_rgb(230, 120, 110), e);
    }
}

pub fn show(root: &mut Ui, state: &mut State) {
    input(root, state);
    Panel::left("files")
        .default_size(230.)
        .show_inside(root, |ui| files(ui, state));
    if let Some(report) = &state.states {
        CentralPanel::default().show_inside(root, |ui| {
            ui.strong(&state.title);
            notice(ui, state);
            states::show(ui, report);
        });
        return;
    }
    // 一开始就要看数值时多留些地方，那张表行数多。
    let values = state.tab == crate::state::Tab::Values;
    let tables = if values { 560. } else { 260. };
    Panel::bottom("tables")
        .resizable(true)
        .default_size(tables)
        .show_inside(root, |ui| tables::show(ui, state));
    CentralPanel::default().show_inside(root, |ui| {
        ui.horizontal(|ui| {
            ui.strong(&state.title);
            for (k, v) in &state.time.meta {
                ui.label(format!("{k} {v}"));
            }
            ui.weak("滚轮缩放，拖动平移，双击看全部，左右键换帧");
        });
        notice(ui, state);
        strip::show(ui, state);
        ui.add_space(4.);
        lanes::show(ui, state);
    });
}
