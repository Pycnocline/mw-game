// World space uses Y up. Only this backend knows the packed GPU layout.
struct Camera {
    view: mat4x4<f32>, // 以视点为原点，乘之前先减去 eye_time.xyz
    inverse: mat4x4<f32>,
    light: mat4x4<f32>,
    eye_time: vec4<f32>,
    sun: vec4<f32>,
    // sun.w 为 3 时才有值：主光、朝上和朝下的面收到的天光，都是线性亮度。
    direct: vec4<f32>,
    above: vec4<f32>,
    below: vec4<f32>,
}
@group(0) @binding(0) var<uniform> cam: Camera;
@group(1) @binding(0) var shadows: texture_depth_2d;
@group(1) @binding(1) var pcf: sampler_comparison;

struct Cube {
    @location(0) corner: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) center: vec3<f32>,
    @location(3) size: vec3<f32>,
    @location(4) color: vec4<f32>,
    @location(5) orientation: vec4<f32>,
}
struct Varying {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
}
fn output(c: vec3<f32>) -> vec4<f32> {
    let srgb = clamp(c, vec3(0.), vec3(1.));
    // 线性输出：换回亮度，与 voxel/shaders/frame.wgsl 的 untone 相同。
    if cam.sun.w > 1.5 { return vec4(-log(1. - min(srgb * srgb, vec3(0.9975))) / 1.25, 1.); }
    return vec4(select(srgb, pow(srgb, vec3(2.2)), cam.sun.w > 0.5), 1.);
}

fn orient(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let t = 2. * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}

@vertex fn depth(c: Cube) -> @builtin(position) vec4<f32> {
    let p = c.center + c.corner*c.size;
    return cam.light * vec4(p, 1.);
}

@vertex fn world(c: Cube) -> Varying {
    let p = c.center + orient(c.orientation, c.corner*c.size);
    return Varying(cam.view * vec4(p - cam.eye_time.xyz, 1.), p, orient(c.orientation, c.normal), c.color);
}

fn visibility(p: vec3<f32>, n: vec3<f32>) -> f32 {
    let l = cam.light * vec4(p+n*0.014,1.);
    let uv = l.xy * vec2(0.5,-0.5) + 0.5;
    let c = l.z - 0.00008;
    let a = vec2(0.8,0.3)/2048.;
    let b = vec2(-0.3,0.8)/2048.;
    let v = textureSampleCompareLevel(shadows,pcf,uv-a,c)
          + textureSampleCompareLevel(shadows,pcf,uv+a,c)
          + textureSampleCompareLevel(shadows,pcf,uv-b,c)
          + textureSampleCompareLevel(shadows,pcf,uv+b,c);
    return mix(v*0.25,1.,smoothstep(.78,1.,max(abs(l.x),abs(l.y))));
}
const horizon=vec3(0.835,0.92,0.942);

@fragment fn shade(i: Varying) -> @location(0) vec4<f32> { return shaded(i); }

// 画水中倒影时去掉水面这一边的部分，水面高度放在 direct.w。
@fragment fn shade_above(i: Varying) -> @location(0) vec4<f32> {
    if (i.world.y < cam.direct.w) != (cam.eye_time.y > cam.direct.w) { discard; }
    return shaded(i);
}

fn shaded(i: Varying) -> vec4<f32> {
    let d = i.world-cam.eye_time.xyz;
    let dist = length(d);
    let shadow = visibility(i.world,i.normal);
    let diffuse = max(dot(i.normal,cam.sun.xyz),0.)*shadow;
    if cam.sun.w > 2.5 {
        let sky = mix(cam.below.rgb, cam.above.rgb, i.normal.y * 0.5 + 0.5);
        let light = mix(cam.direct.rgb * diffuse + sky, vec3(1.), clamp(i.color.w, 0., 1.));
        return vec4(pow(i.color.rgb, vec3(2.2)) * light, 1.);
    }
    let ambient = vec3(0.64,0.715,0.824) + i.normal.y*0.121;
    let light = vec3(1.,0.913,0.72)*0.52*diffuse;
    var rgb = i.color.rgb * (ambient + light);
    rgb = mix(rgb,i.color.rgb,clamp(i.color.w,0.,1.));
    if (i.color.w < 0.) {
        let t = cam.eye_time.w;
        let v = i.world.xz;
        let u = sin(v.x*.91+t*.4);
        let w = .49+.24*sin(v.y*4.7+u+t*1.4)+.19*sin(v.y*8.9-v.x*1.45-t*1.5);
        let fresnel = pow(clamp(1.+normalize(d).y,0.,1.),3.);
        rgb = mix(vec3(.035,.48,.553),vec3(.53,.875,.849),w*.66+fresnel*.21);
        rgb *= .78 + .22*shadow;
        rgb += .255*smoothstep(.856,.924,w);
    }
    let fog = 1.-exp(-pow(max(0.,dist-8.)*.015,1.54));
    return output(mix(rgb,horizon,min(.975,fog)));
}

struct Sky {
    @builtin(position) clip: vec4<f32>,
    @location(0) dir: vec3<f32>,
}
@vertex fn sky(@builtin(vertex_index) k: u32) -> Sky {
    let p = vec4(f32((k<<1u)&2u)*2.-1.,f32(k&2u)*2.-1.,1.,1.);
    let far = cam.inverse*p;
    return Sky(p,far.xyz);
}
@fragment fn air(i:Sky) -> @location(0) vec4<f32> {
    let ray = normalize(i.dir);
    let h = pow(clamp(ray.y*1.48,0.,1.),.65);
    var c = mix(horizon,vec3(.236,.606,.876),h);
    let light = max(dot(ray,cam.sun.xyz),0.);
    c += vec3(.42,.32,.16)*pow(light,12.);
    c += vec3(.75,.62,.49)*smoothstep(.997,.999,light);
    return output(c);
}
