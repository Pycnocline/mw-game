// 从深度还原像素处的表面点和轴向法线。
@group(0) @binding(1) var depth: texture_depth_2d;
fn depth_at(p: vec2<i32>) -> f32 { return textureLoad(depth, p, 0); }

struct Surface { found: bool, at: vec3<f32>, normal: vec3<f32> }

fn step_along(p: vec2<i32>, axis: vec2<i32>, here: vec3<f32>) -> vec3<f32> {
    let edge = vec2<i32>(u.size) - 1;
    let a = clamp(p + axis, vec2<i32>(0), edge);
    let b = clamp(p - axis, vec2<i32>(0), edge);
    let fwd = world_at(vec2<f32>(a) + 0.5, depth_at(a)) - here;
    let back = here - world_at(vec2<f32>(b) + 0.5, depth_at(b));
    // 取较小的一侧，避开轮廓边。
    if (dot(fwd, fwd) < dot(back, back)) {
        return fwd;
    }
    return back;
}

fn surface(p: vec2<i32>) -> Surface {
    let z = depth_at(p);
    if (z >= 1.0) {
        return Surface(false, vec3<f32>(0.0), vec3<f32>(0.0));
    }
    let at = world_at(vec2<f32>(p) + 0.5, z);
    if (distance(at, u.eye.xyz) > RANGE) {
        return Surface(false, vec3<f32>(0.0), vec3<f32>(0.0));
    }
    var n = cross(step_along(p, vec2<i32>(0, 1), at), step_along(p, vec2<i32>(1, 0), at));
    if (dot(n, u.eye.xyz - at) < 0.0) {
        n = -n;
    }
    let a = abs(n);
    var axis = vec3<f32>(0.0, 0.0, sign(n.z));
    if (a.x >= a.y && a.x >= a.z) {
        axis = vec3<f32>(sign(n.x), 0.0, 0.0);
    } else if (a.y >= a.z) {
        axis = vec3<f32>(0.0, sign(n.y), 0.0);
    }
    return Surface(true, at, axis);
}
