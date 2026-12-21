//! 机器界面的布局描述：槽位、量表与机器区尺寸，由设备在 `MachineModel::spec` 里给出。

use crate::draw::{Color, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotRole {
    Input,
    Fuel,
    /// 只能取出，不能放入。
    Output,
}

/// 槽位位置相对机器区左上角，单位为逻辑像素。
#[derive(Clone, Debug)]
pub struct SlotSpec {
    pub x: f32,
    pub y: f32,
    pub role: SlotRole,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GaugeKind {
    /// 加工进度，横向。
    Progress,
    /// 能量，竖向。
    Energy,
    /// 流体，竖向，带液体颜色。
    Fluid(Color),
}

#[derive(Clone, Debug)]
pub struct GaugeSpec {
    pub rect: Rect,
    pub kind: GaugeKind,
    pub label: String,
}

#[derive(Clone, Debug)]
pub struct MachineSpec {
    pub title: String,
    /// 机器区高度，背包区紧接其下。
    pub height: f32,
    pub slots: Vec<SlotSpec>,
    pub gauges: Vec<GaugeSpec>,
}
