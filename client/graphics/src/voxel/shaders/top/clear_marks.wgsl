// 冰和玻璃的顶点、介质表，以及上色之前记距离的那一步。先后次序见 voxel/clear.rs。
// 第 2 组另外用到 behind_color、behind_depth 和 wave_sampler，与水面同号，绑的是自己的那份。
struct Media {
    liquids: vec4<u32>,          // 哪些贴图层是液体
    items: array<vec4<f32>, 16>, // 每格吸收多少（红绿蓝）、散射多少；第 0 项是薄片，不用
}
// 红是最近的冰背面、绿是最近的水面，沿视线方向的格数；没有就是一个很大的数。
@group(2) @binding(12) var marks: texture_2d<f32>;
@group(2) @binding(13) var<uniform> media: Media;

struct Thick {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) tile: u32,
    @location(2) @interpolate(flat) normal: vec3<f32>,
    @location(3) light: vec3<f32>, // 天光、方块光、遮蔽
    @location(4) @interpolate(flat) flags: u32,
    @location(5) near: vec3<f32>,  // 相对相机，走到几十万格外也准
    @location(6) own: vec3<f32>,   // 所在空间里的位置；冰在转动的结构上时，裂纹跟着它走
}

fn is_water(flags: u32, tile: u32) -> bool {
    return (flags & EMISSIVE) == 0u && ((flags & LIQUID) != 0u || any(media.liquids == vec4(tile)));
}

fn thick_of(i: In, inst: u32) -> Thick {
    let world = placed(i, inst);
    let s = surface_of(i, world, face_normal(i, inst));
    return Thick(s.clip, s.uv, s.tile, s.normal, s.light, s.flags, world - g.eye_time.xyz,
        i.pos + origins[inst].xyz);
}

@vertex fn thick_vs(i: In, @builtin(instance_index) inst: u32) -> Thick {
    var o = thick_of(i, inst);
    // 水另有通道，整个面挪到画面外。
    if is_water(o.flags, o.tile) { o.clip = vec4(2., 2., 2., 1.); }
    return o;
}

// 水面按水面通道里真正的高度画。
@vertex fn marks_vs(i: In, @builtin(instance_index) inst: u32) -> Thick {
    var o = thick_of(i, inst);
    if is_water(o.flags, o.tile) {
        let w = water_place(i, inst, select(2u, 1u, (o.flags & LIQUID) != 0u));
        o.clip = on_film(w);
        o.near = w - g.eye_time.xyz;
    }
    return o;
}

// 介质编号，0 是没有厚度的薄片。
fn medium_of(tile: u32) -> u32 {
    let packed = u32(detail_load(vec2(0), tile, 0).z * 255. + 0.5);
    return select(0u, packed >> 4u, (packed & 8u) != 0u);
}

@fragment fn marks_fs(i: Thick, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let ahead = ahead_of(i.clip.z);
    if is_water(i.flags, i.tile) { return vec4(60000., ahead, 0., 0.); }
    // 加载范围之外的海不是网格，要等水面通道才补上，这里先认出它的记号（见 water_far.wgsl），冰留到它后面画。
    let at = vec2<i32>(i.clip.xy);
    let sea = select(60000., ahead_of(textureLoad(behind_depth, at, 0)), textureLoad(behind_color, at, 0).a < -0.5);
    if front || medium_of(i.tile) == 0u {
        if sea > 50000. { discard; }
        return vec4(60000., sea, 0., 0.);
    }
    return vec4(ahead, sea, 0., 0.);
}
