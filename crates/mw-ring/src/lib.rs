//! 环面坐标：把一座竖直大环的整张表皮摊平成两个方向都首尾相接的方格地。
//!
//! 方块、碰撞和存档都在摊平后的格子里算，只有画面和进出环面时才换到世界坐标。
//! 本包只做这层换算，不认识方块、玩家、存档和图形，尚未接入游戏。
//!
//! # 平地坐标
//!
//! - `u` 沿大环一圈，`s` 绕截面一圈，`h` 是离地面的高度，向外为正。
//! - 截面是“两段平直加两个半圆”：`s` 从 0 起依次是内甲板、边缘、外甲板、边缘。
//!   内甲板朝向圆心，外甲板背向圆心。
//! - 环立在世界的 x-y 平面，`u = 0` 在最低处，轴线沿 z。
//! - 世界方向依次取沿环、向上、沿截面，构成右手系，对应格子里的 x、y、z。
//!
//! # 拉伸
//!
//! 换算处处保持三个方向互相垂直，只有长度会变。平地上走一格对应的真实长度由 [`Stretch`]
//! 给出，移动速度、触达距离都要按它折算。甲板上沿截面方向没有拉伸，边缘上越高越宽，
//! 所以边缘只能走，不能盖，见 [`RingShape::buildable`]。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod field;
mod grid;
mod map;
mod orbital;
mod shape;

pub use field::{GravityField, FIELD_ENTER, FIELD_LEAVE};
pub use grid::Cell;
pub use map::{Flat, Frame, Stretch};
pub use orbital::{
    PlaceCheck, DEFAULT_MIN_GRAVITY_RATIO, DEFAULT_NARROW_EPSILON, LEGACY_ALONG, LEGACY_AROUND,
    LEGACY_RIM, ORBITAL_ALONG, ORBITAL_AROUND, ORBITAL_RIM,
};
pub use shape::{RingShape, ShapeError, Zone, MIN_RADIUS, SKIN_LAYERS};
