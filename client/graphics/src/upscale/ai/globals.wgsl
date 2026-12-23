// 三次调度使用同一份只读相机记录，位姿按从新到旧的顺序保存。
struct Pose {
    jitter: vec4f, // 绘制像素抖动 xy、相机是否移动、保留
    row: vec4f,    // 重投影矩阵的最后一行
}
struct Globals {
    size: vec4u,   // 绘制宽高、显示宽高
    state: vec4u,  // 有效帧数、同一路径已有历史帧数、走动标志、本帧槽号
    planes: vec4f, // 近远面、线性输入标志、刚停止移动
    poses: array<Pose, 12>,
}
@group(0) @binding(0) var<uniform> globals: Globals;
