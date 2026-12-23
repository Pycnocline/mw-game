// 这一刻的光，由 mw-scene 的 daylight.rs 算好。亮度单位：正午太阳下的白色方块约为 1。
struct Daylight {
    sun: vec4<f32>,         // xyz 方向，w 看上去的角半径（弧度）
    sun_light: vec4<f32>,   // 大气外的亮度；w 为 1 时主光是太阳
    moon: vec4<f32>,
    moon_light: vec4<f32>,  // w 夜空有多暗，0 白天，1 深夜
    main_light: vec4<f32>,  // 投影子的那个光落到地面的颜色，已扣阴天，方向在 Globals.sun；w 相对正午的强弱
    cloud: vec4<f32>,       // 照到云上的颜色；w 阴天的程度
    night: vec4<f32>,       // 夜空的微光；w 留给地面湿润程度
    mist: vec4<f32>,        // 雾：每格挡掉多少光（x 到处都有，y 低处），z 低处的高度，w 往上散开的格数
    weather: vec4<f32>,     // x 雷暴的阴沉程度，y 积云、z 高云有多少（0.5 是平常），w 天空的颜色补浓几倍
    haze: vec4<f32>,        // 清晨和雨天的霾：x 在 mist.z 高度每格挡掉多少光，y 往上散开的格数，z 空气里的尘有多少，w 直射光来自太阳为 1、月亮为 0
    blush: vec4<f32>,       // 太阳贴着地平线时天空再乘上的红；其余几项光已乘过；w 月相，0 新月，0.5 满月
    sky: array<vec4<f32>, 9>, // 天光球谐系数
}
