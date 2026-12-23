//! 箱罐放置者的授权面板。单机借当前格，联机只用服务端本次窗口附带的名单。

use super::VoxelUi;
use mw_play::{lock_ops::*, ContainerOp, LockWindow, VoxelGame};
use mw_ui::i18n::{tr, tr_args};
use mw_world::BlockPos;

#[derive(Default)]
pub(super) struct LockPanel {
    pos: Option<BlockPos>,
    tank: bool,
    remote: Option<LockWindow>,
    input: String,
    pending: Option<(BlockPos, ContainerOp)>,
}

impl LockPanel {
    pub(super) fn open(&mut self, pos: BlockPos, tank: bool, access: Option<LockWindow>) {
        if self.pos != Some(pos) {
            self.input.clear();
        }
        self.pos = Some(pos);
        self.tank = tank;
        self.remote = access;
    }

    #[cfg(feature = "factory")]
    pub(super) fn tank_pos(&self) -> Option<BlockPos> {
        self.pos.filter(|_| self.tank)
    }

    pub(super) fn draw(
        &mut self,
        ctx: &egui::Context,
        game: &VoxelGame,
        ui: &mut crate::gameui::GameUi,
        online: bool,
        tank: bool,
    ) {
        let Some(pos) = self.pos.filter(|_| self.tank == tank) else {
            return;
        };
        let Some(access) = (if online {
            self.remote.as_ref()
        } else {
            game.lock_window(pos)
        }) else {
            return;
        };
        let mut sounds = Vec::new();
        if let Some(op) = controls(ctx, access, &mut self.input, &mut sounds) {
            self.pending = Some((pos, op));
        }
        ui.push_sounds(sounds);
    }
}

impl VoxelUi {
    /// 取出授权面板这一帧发出的动作，走背包和容器共用的命令队列。
    pub(crate) fn take_lock_cmd(&mut self) -> Option<(BlockPos, ContainerOp)> {
        self.lock.pending.take()
    }

    /// 刷新被拒（例如授权被撤回）时关闭同一坐标的窗口。
    pub(crate) fn close_lock_target(&mut self, [x, y, z]: [i32; 3]) {
        if self.lock.pos == Some(BlockPos::new(x, y, z)) {
            self.lock = LockPanel::default();
            self.ui.ui.close();
            self.ui.notify(mw_ui::UiAction::Closed);
        }
    }
}

fn controls(
    ctx: &egui::Context,
    access: &LockWindow,
    input: &mut String,
    sounds: &mut Vec<mw_ui::UiSound>,
) -> Option<ContainerOp> {
    use mw_ui::UiSound;
    let mut action = None;
    let mut submit = |kind, count| {
        action = Some(ContainerOp {
            kind,
            slot: 0,
            count,
        })
    };
    egui::Window::new(tr("ui.lock.title"))
        .default_width(200.)
        .default_pos(egui::pos2(ctx.content_rect().right() - 230., 64.))
        .resizable(false)
        .show(ctx, |ui| {
            ui.label(tr_args(
                "ui.lock.owner",
                &[("id", &access.owner().to_string())],
            ));
            if !access.locked() {
                ui.label(tr("ui.lock.need"));
                let resp = ui.button(tr("ui.lock.install"));
                crate::sfx::push_egui_sound(sounds, &resp, UiSound::Click);
                if resp.clicked() {
                    submit(INSTALL, 1);
                }
                return;
            }
            ui.label(tr("ui.lock.players"));
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(input)
                        .char_limit(10)
                        .desired_width(100.),
                );
                let id = input.parse::<u32>().ok().filter(|&id| {
                    id > 0 && u64::from(id) != access.owner() && !access.players().contains(&id)
                });
                let resp = ui.add_enabled(id.is_some(), egui::Button::new(tr("ui.lock.grant")));
                crate::sfx::push_egui_sound(sounds, &resp, UiSound::Click);
                if resp.clicked() {
                    if let Some(id) = id {
                        submit(GRANT_PLAYER, id);
                    }
                }
            });
            egui::ScrollArea::vertical().max_height(100.).show_rows(
                ui,
                22.,
                access.players().len(),
                |ui, rows| {
                    for &id in &access.players()[rows] {
                        ui.horizontal(|ui| {
                            ui.label(id.to_string());
                            let resp = ui.small_button(tr("ui.lock.revoke"));
                            crate::sfx::push_egui_sound(sounds, &resp, UiSound::Click);
                            if resp.clicked() {
                                submit(REVOKE_PLAYER, id);
                            }
                        });
                    }
                },
            );
            ui.separator();
            ui.label(tr("ui.lock.devices"));
            egui::Grid::new("lock_ports").num_columns(2).show(ui, |ui| {
                for (id, label) in (1..=7).zip([
                    "+X",
                    "−X",
                    "+Y",
                    "−Y",
                    "+Z",
                    "−Z",
                    tr("ui.lock.buffer").as_ref(),
                ]) {
                    let mut allow = access.device(id);
                    let resp = ui.checkbox(&mut allow, label);
                    crate::sfx::push_egui_sound(sounds, &resp, UiSound::Toggle(allow));
                    if resp.changed() {
                        submit(if allow { GRANT_DEVICE } else { REVOKE_DEVICE }, id);
                    }
                    if id % 2 == 0 {
                        ui.end_row();
                    }
                }
            });
            let resp = ui.button(tr("ui.lock.remove"));
            crate::sfx::push_egui_sound(sounds, &resp, UiSound::Click);
            if resp.clicked() {
                submit(UNINSTALL, 1);
            }
        });
    action
}

#[test]
fn owner_panel_draws_grants_and_refresh_does_not_erase_edited_number() {
    let mut access = LockWindow::placed(1);
    assert!(access.install(1, true));
    assert!(access.edit(1, false, 23, true));
    assert!(access.edit(1, true, 4, true));
    let mut panel = LockPanel::default();
    let pos = BlockPos::new(3, 64, 2);
    panel.open(pos, true, Some(access.clone()));
    panel.input = "24".to_owned();
    let (data, _) = LockWindow::window(&access.owner_window(vec![3], 1)).unwrap();
    panel.open(pos, true, data);
    assert_eq!(panel.input, "24");
    let ctx = egui::Context::default();
    let mut sounds = Vec::new();
    let _ = ctx.run_ui(Default::default(), |_| {
        assert!(controls(
            &ctx,
            panel.remote.as_ref().unwrap(),
            &mut panel.input,
            &mut sounds
        )
        .is_none());
    });
    assert!(sounds.is_empty());
    assert_eq!(panel.remote, Some(access));
}
