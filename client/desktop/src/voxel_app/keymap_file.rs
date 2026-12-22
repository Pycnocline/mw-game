//! 按键方案的导出与导入：固定写在数据目录的 `keymap.json`。
#![forbid(unsafe_code)]

use super::Play;
use crate::storage;
use mw_ui::KeymapRequest;

/// 执行一次请求，返回给按键页显示的一句话。`export` 是当前方案文本，
/// `import` 换上读到的文本。
pub(super) fn serve(
    request: KeymapRequest,
    export: String,
    import: impl FnOnce(&str) -> bool,
) -> (String, bool) {
    let path = storage::keymap_path();
    let shown = path
        .as_ref()
        .map_or_else(|| "keymap.json".into(), |p| p.display().to_string());
    let mut why = String::new();
    let (key, imported) = match (request, path) {
        (KeymapRequest::Export, Some(p)) => match storage::write_keymap(&p, &export) {
            Ok(()) => ("key.page.exported", false),
            Err(e) => {
                why = e;
                ("key.page.export_failed", false)
            }
        },
        (KeymapRequest::Export, None) => {
            why = mw_ui::i18n::tr("desk.storage.no_save_dir");
            ("key.page.export_failed", false)
        }
        (KeymapRequest::Import, p) => {
            let ok = p
                .and_then(|p| std::fs::read_to_string(p).ok())
                .is_some_and(|text| import(&text));
            if ok {
                ("key.page.imported", true)
            } else {
                ("key.page.import_failed", false)
            }
        }
    };
    let args = [("path", shown.as_str()), ("reason", why.as_str())];
    (mw_ui::i18n::tr_args(key, &args), imported)
}

impl Play {
    /// 处理暂停菜单按键页上的导出导入。
    pub(super) fn serve_keymap_request(&mut self) {
        let Some(request) = self.vui.ui.ui.take_keymap_request() else {
            return;
        };
        let ui = &mut self.vui.ui.ui;
        let export = ui.export_keys();
        let (note, imported) = serve(request, export, |text| ui.import_keys(text));
        ui.set_keymap_note(note);
        if imported {
            self.save_settings_now();
        }
    }
}
