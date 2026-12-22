// 深度金字塔的公共部分：所有层排在一个缓冲里，每层记起点和尺寸。
struct Level { offset: u32, source: u32, size: vec2<u32>, source_size: vec2<u32> }

@group(0) @binding(0) var<uniform> level: Level;
@group(0) @binding(1) var<storage, read_write> pyramid: array<f32>;
