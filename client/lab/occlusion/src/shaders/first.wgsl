// 第一遍：上一帧看得见的照画，其余实例数写 0。
struct Params { eye_proj: mat4x4<f32>, eye: vec4<f32>, size: vec2<f32>, count: u32, levels: u32 }
struct Command { index_count: u32, instance_count: u32, first_index: u32, base_vertex: i32, slot: u32 }

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> commands: array<Command>;
@group(0) @binding(2) var<storage, read> visible: array<u32>;
@group(0) @binding(3) var<storage, read_write> out: array<Command>;

@compute @workgroup_size(64)
fn first(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= params.count) {
        return;
    }
    var command = commands[i];
    command.instance_count = visible[command.slot];
    out[i] = command;
}
