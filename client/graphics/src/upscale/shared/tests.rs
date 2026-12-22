//! 直接喂合成图给时域放大，不经过场景。没有合适显卡的机器上自动跳过。
use super::*;
use crate::upscale::bench::Bench;

#[test]
fn history_is_read_from_the_right_place() {
    let Some(b) = Bench::new([128; 2], [256; 2]) else {
        return;
    };
    let s = &b.screen;
    if let Some(why) = Shared::missing(&s.device, s.upscalers.backend) {
        eprintln!("跳过：{why}");
        return;
    }
    let mut upscaler = Shared::new(&s.device, &s.queue, false).expect("超分");
    b.check_history_place(&mut upscaler);
}
