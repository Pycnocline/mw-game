// 监控画面的 WebGL 2 渲染：视野里的方块画成带贴图的小立方体，机器按状态染色，货物和实体是小方块。
import { cellPosition } from "./camera-frame.js";

const VS = `#version 300 es
layout(location=0) in vec3 corner;
layout(location=1) in vec3 normal;
layout(location=2) in vec2 uv;
layout(location=3) in vec3 center;
layout(location=4) in float scale;
layout(location=5) in vec2 tiles;
layout(location=6) in vec4 tint;
uniform mat4 view;
uniform vec2 atlas;
out vec2 tex;
out float light;
out vec4 paint;
void main() {
  float tile = abs(normal.y) > 0.5 ? tiles.x : tiles.y;
  tex = (vec2(mod(tile, atlas.x), floor(tile / atlas.x)) + uv * 0.98 + 0.01) / atlas;
  light = 0.62 + 0.38 * max(dot(normal, normalize(vec3(-0.5, 1.0, 0.35))), 0.0);
  paint = tint;
  gl_Position = view * vec4(center + corner * scale, 1.0);
}`;
const FS = `#version 300 es
precision mediump float;
in vec2 tex;
in float light;
in vec4 paint;
uniform sampler2D image;
out vec4 color;
void main() {
  vec4 t = texture(image, tex);
  if (paint.a >= 1.0) t = vec4(1.0);
  if (t.a < 0.5) discard;
  color = vec4(mix(t.rgb, paint.rgb, paint.a) * light, 1.0);
}`;
const STATUS = [null, [0.25, 0.8, 0.35, 0.35], [0.95, 0.65, 0.1, 0.6], [0.85, 0.2, 0.2, 0.6], [0.7, 0.35, 0.85, 0.6]];
const FLOATS = 10;

function cube() {
  const out = [];
  for (let axis = 0; axis < 3; axis++) for (const side of [-1, 1]) {
    const u = (axis + 1) % 3, w = (axis + 2) % 3;
    const quad = [[-1, -1], [1, -1], [1, 1], [-1, -1], [1, 1], [-1, 1]];
    for (const [a, b] of side > 0 ? quad : [...quad].reverse()) {
      const p = [0, 0, 0], n = [0, 0, 0];
      p[axis] = side * 0.5; p[u] = a * 0.5; p[w] = b * 0.5; n[axis] = side;
      // 侧面贴图竖直方向对世界的 y。
      const horizontal = axis === 0 ? p[2] : p[0], vertical = axis === 1 ? p[2] : -p[1];
      out.push(...p, ...n, horizontal + 0.5, vertical + 0.5);
    }
  }
  return new Float32Array(out);
}

function shader(gl, type, source) {
  const s = gl.createShader(type);
  gl.shaderSource(s, source);
  gl.compileShader(s);
  if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s));
  return s;
}

function viewMatrix(eye, target, aspect) {
  const sub = (a, b) => a.map((v, i) => v - b[i]);
  const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
  const unit = a => a.map(v => v / Math.hypot(...a));
  const dot = (a, b) => a.reduce((s, v, i) => s + v * b[i], 0);
  const f = unit(sub(target, eye)), r = unit(cross(f, [0, 1, 0])), u = cross(r, f);
  const near = 0.5, far = 300, scale = 1 / Math.tan(0.5);
  const a = (far + near) / (far - near), b = -2 * far * near / (far - near);
  const rows = [
    [...r.map(v => v * scale / aspect), -dot(r, eye) * scale / aspect],
    [...u.map(v => v * scale), -dot(u, eye) * scale],
    [...f.map(v => v * a), -dot(f, eye) * a + b],
    [...f, -dot(f, eye)],
  ];
  return new Float32Array([0, 1, 2, 3].flatMap(c => rows.map(row => row[c])));
}

export function createRenderer(canvas, atlasImage, atlasIndex, names) {
  const gl = canvas.getContext("webgl2", { antialias: true });
  if (!gl) throw new Error("浏览器不支持 WebGL 2");
  const program = gl.createProgram();
  gl.attachShader(program, shader(gl, gl.VERTEX_SHADER, VS));
  gl.attachShader(program, shader(gl, gl.FRAGMENT_SHADER, FS));
  gl.linkProgram(program);
  const mesh = gl.createBuffer(), instances = gl.createBuffer(), vao = gl.createVertexArray();
  gl.bindVertexArray(vao);
  gl.bindBuffer(gl.ARRAY_BUFFER, mesh);
  gl.bufferData(gl.ARRAY_BUFFER, cube(), gl.STATIC_DRAW);
  [[0, 3, 0], [1, 3, 3], [2, 2, 6]].forEach(([loc, n, off]) => {
    gl.enableVertexAttribArray(loc);
    gl.vertexAttribPointer(loc, n, gl.FLOAT, false, 32, off * 4);
  });
  gl.bindBuffer(gl.ARRAY_BUFFER, instances);
  [[3, 3, 0], [4, 1, 3], [5, 2, 4], [6, 4, 6]].forEach(([loc, n, off]) => {
    gl.enableVertexAttribArray(loc);
    gl.vertexAttribPointer(loc, n, gl.FLOAT, false, FLOATS * 4, off * 4);
    gl.vertexAttribDivisor(loc, 1);
  });
  const texture = gl.createTexture();
  gl.bindTexture(gl.TEXTURE_2D, texture);
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, atlasImage);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);

  // 方块名里的状态后缀（如朝向）在图集里没有单独条目时退回基名。
  const tiles = names.map(name => atlasIndex.blocks[name] || atlasIndex.blocks[name.split(":").slice(0, 2).join(":")] || [0, 0]);
  const orbit = { yaw: 0.6, pitch: 0.55, distance: 24 };
  let view = null, target = [0, 0, 0], matrix = null, framed = false;

  function fill(data, previous, mix) {
    const [, w, h] = view.volume.size, out = [];
    const push = (p, scale, t, tint) => out.push(p[0] + 0.5, p[1] + 0.5, p[2] + 0.5, scale, t[0], t[1], ...tint);
    const machines = new Map(data.machines.map(m => [m.index, m]));
    for (let i = 0; i < data.cells.length; i++) {
      const block = data.cells[i];
      if (!block) continue;
      const at = cellPosition(data.volume, i), m = machines.get(i);
      push(at, 1, tiles[block] || [0, 0], (m && STATUS[m.status]) || [0, 0, 0, 0]);
    }
    for (const c of data.cargo) {
      const p = cellPosition(data.volume, c.index);
      push([p[0], p[1] + 0.62, p[2]], 0.28, [0, 0], [0.95, 0.85, 0.3, 1]);
    }
    data.actors.forEach((a, i) => {
      // 实体按游戏时间在前后两帧之间插值。
      const from = previous?.actors?.[i];
      const near = from && Math.hypot(...a.pos.map((v, k) => v - from.pos[k])) < 4;
      const p = near ? a.pos.map((v, k) => from.pos[k] + (v - from.pos[k]) * mix) : a.pos;
      const color = a.player ? [0.3, 0.55, 0.95, 1] : [0.8, 0.3, 0.25, 1];
      for (const dy of [0, 0.7]) push([p[0] - 0.5, p[1] + dy - 0.15, p[2] - 0.5], 0.65, [0, 0], color);
    });
    return new Float32Array(out);
  }

  return {
    orbit,
    set(data) {
      view = data;
      const [d, w, h] = data.volume.size;
      const mid = [d / 2, w / 2, h / 2];
      target = [0, 1, 2].map(i => data.volume.origin[i] + 0.5 + mid.reduce((s, n, k) => s + n * data.volume.axes[k][i], 0));
      if (!framed) { orbit.distance = Math.max(d, w) * 1.3 + 4; framed = true; }
    },
    draw(data, previous, mix) {
      const dpr = devicePixelRatio || 1, box = canvas.getBoundingClientRect();
      canvas.width = Math.round(box.width * dpr);
      canvas.height = Math.round(box.height * dpr);
      gl.viewport(0, 0, canvas.width, canvas.height);
      gl.clearColor(0.07, 0.08, 0.1, 1);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      if (!data || data.dark || !view) return;
      const { yaw, pitch, distance } = orbit;
      const eye = [target[0] + distance * Math.cos(pitch) * Math.sin(yaw), target[1] + distance * Math.sin(pitch), target[2] + distance * Math.cos(pitch) * Math.cos(yaw)];
      matrix = viewMatrix(eye, target, canvas.width / Math.max(1, canvas.height));
      const buffer = fill(data, previous, mix);
      gl.enable(gl.DEPTH_TEST);
      gl.useProgram(program);
      gl.uniformMatrix4fv(gl.getUniformLocation(program, "view"), false, matrix);
      gl.uniform2f(gl.getUniformLocation(program, "atlas"), atlasIndex.columns, atlasIndex.rows);
      gl.bindVertexArray(vao);
      gl.bindBuffer(gl.ARRAY_BUFFER, instances);
      gl.bufferData(gl.ARRAY_BUFFER, buffer, gl.DYNAMIC_DRAW);
      gl.drawArraysInstanced(gl.TRIANGLES, 0, 36, buffer.length / FLOATS);
    },
    // 点击处最近的机器：把每台机器的中心投到屏幕上比距离。
    pick(data, x, y) {
      if (!data || data.dark || !matrix) return null;
      const box = canvas.getBoundingClientRect();
      let best = null, bestDistance = 28;
      for (const m of data.machines) {
        const p = cellPosition(data.volume, m.index).map(v => v + 0.5);
        const c = [0, 1, 3].map(r => matrix[r] * p[0] + matrix[4 + r] * p[1] + matrix[8 + r] * p[2] + matrix[12 + r]);
        if (c[2] <= 0) continue;
        const d = Math.hypot((c[0] / c[2] + 1) / 2 * box.width - x, (1 - c[1] / c[2]) / 2 * box.height - y);
        if (d < bestDistance) { best = m; bestDistance = d; }
      }
      return best;
    },
  };
}
