//! 框架形状方块（斜坡、内角、外角、半砖、楼梯）与分层方块：物理属性取贴上的方块，
//! 挖下后返还框架与贴面各 1 个；分层方块 1 至 8 层，右键层数加一。

/// 分层方块的最大层数。
pub const LAYER_MAX: u8 = 8;

/// 框架形状（不含分层方块）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameShape {
    /// 斜坡。
    Slope,
    /// 内角。
    InnerCorner,
    /// 外角。
    OuterCorner,
    /// 半砖。
    Slab,
    /// 楼梯。
    Stair,
}

impl FrameShape {
    /// 该形状的内容 id。
    pub fn id(self) -> &'static str {
        match self {
            FrameShape::Slope => "base:frame_slope",
            FrameShape::InnerCorner => "base:frame_inner_corner",
            FrameShape::OuterCorner => "base:frame_outer_corner",
            FrameShape::Slab => "base:frame_slab",
            FrameShape::Stair => "base:frame_stair",
        }
    }
}

/// 挖下框架方块的返还：框架本体与贴面各 1 个。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameDrop {
    /// 框架方块的 id，数量 1。
    pub frame: String,
    /// 贴面方块的 id，数量 1；未贴面时为 `None`。
    pub facing: Option<String>,
}

/// 挖下一个框架方块得到的物品。
pub fn frame_drop(frame_id: &str, facing: Option<&str>) -> FrameDrop {
    FrameDrop {
        frame: frame_id.to_owned(),
        facing: facing.map(str::to_owned),
    }
}

/// 框架的物理属性取贴上的方块：有贴面则用贴面的属性，没有贴面时用框架自身的。
pub fn frame_physics<'a, T>(own: &'a T, facing: Option<&'a T>) -> &'a T {
    facing.unwrap_or(own)
}

/// 分层方块：1 至 8 层的可调厚度。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameLayer {
    layers: u8,
}

impl FrameLayer {
    /// 放下时为 1 层。
    pub fn new() -> Self {
        Self { layers: 1 }
    }

    /// 指定层数；超出 1 至 8 返回 `None`。
    pub fn with_layers(layers: u8) -> Option<Self> {
        (1..=LAYER_MAX).contains(&layers).then_some(Self { layers })
    }

    /// 当前层数。
    pub fn layers(&self) -> u8 {
        self.layers
    }

    /// 右键层数加一；已满 8 层则不再增加并返回 `false`。
    pub fn right_click(&mut self) -> bool {
        if self.layers < LAYER_MAX {
            self.layers += 1;
            true
        } else {
            false
        }
    }
}

impl Default for FrameLayer {
    fn default() -> Self {
        Self::new()
    }
}
