//! 内置着色器包都能通过校验。不用显卡，线上检查的机器也真的会跑。
//!
//! 着色器写错时画面会退回基础档，只在日志里留一行，别的测试没有显卡就跳过，发现不了。
use mw_graphics::voxel::pack::{ShaderPack, Tier};
use wgpu::naga::front::wgsl;
use wgpu::naga::valid::{Capabilities, ValidationFlags, Validator};

fn check(pack: &ShaderPack) -> Result<(), String> {
    // 支不支持双源混合的显卡各用一种写法，两种都查。
    [true, false].into_iter().try_for_each(|dual| {
        let source = pack.compiled(dual);
        let module = wgsl::parse_str(&source).map_err(|e| e.emit_to_string(&source))?;
        Validator::new(ValidationFlags::all(), Capabilities::all())
            .validate(&module)
            .map(|_| ())
            .map_err(|e| e.emit_to_string(&source))
    })
}

#[test]
fn every_builtin_pack_is_valid() {
    for tier in [Tier::Baseline, Tier::Low, Tier::High, Tier::Top] {
        let pack = ShaderPack::builtin_for(tier);
        if let Err(e) = check(&pack) {
            panic!("{} 不可用：\n{e}", pack.origin);
        }
    }
}

#[test]
fn a_missing_struct_field_is_caught() {
    let mut pack = ShaderPack::builtin_top();
    pack.source += "struct Pair { a: u32, b: u32 }\nfn half() -> Pair { return Pair(1u); }\n";
    assert!(check(&pack).is_err());
}
