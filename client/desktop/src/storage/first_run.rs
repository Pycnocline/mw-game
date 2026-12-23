//! 还没有设置文件时用的默认设置。

use mw_ui::settings::{GroundCover, Settings, ShaderTier};

/// 手机的内存、散热和显卡都比桌面紧，第一次打开先用保守的画质，玩家可以自己调高。
/// 帧率上限留给垂直同步。这些值还没有真机数据。
pub(super) fn settings(phone: bool) -> Settings {
    let mut s = Settings::default();
    if phone {
        s.render_distance = 6;
        s.detail_distance = 5;
        s.simulation_distance = 4;
        s.shaders = ShaderTier::Low;
        s.ground_cover = GroundCover::Off;
        s.bushy_leaves = false;
        s.upscale.scale = Some(67);
        s.fps_cap = 60;
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_phones_start_low() {
        assert_eq!(settings(false), Settings::default());
        let phone = settings(true);
        assert_eq!(phone.shaders, ShaderTier::Low);
        assert!(phone.render_distance < Settings::default().render_distance);
        assert_eq!(phone.simulation_distance, 4);
        let again = Settings::from_json(&serde_json::to_string(&phone).unwrap()).unwrap();
        assert_eq!(again, phone, "写进文件再读回来不能变");
    }
}
