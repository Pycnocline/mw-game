//! 不需要显卡的部分。画面是否与不剔除时一致，用 `--gpu-bench` 逐像素核对。
use crate::buffers::layout;

#[test]
fn pyramid_halves_up_to_one_texel_without_overlap() {
    let levels = layout([1921, 1081]);
    assert_eq!(levels[0].size, [961, 541]);
    assert_eq!(levels[levels.len() - 1].size, [1, 1]);
    for pair in levels.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        assert_eq!(b.offset, a.offset + a.size[0] * a.size[1]);
        assert_eq!(b.source, a.offset);
        assert_eq!(b.source_size, a.size);
        assert_eq!(b.size, a.size.map(|v| v.div_ceil(2)));
    }
    assert_eq!(layout([1, 1]).len(), 1);
}
