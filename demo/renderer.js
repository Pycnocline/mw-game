// World space is right-handed. Y is up, the starting camera looks toward -Z.
const vsHeader = `#version 300 es
precision highp float;
layout(location=0) in vec3 point;
layout(location=1) in vec3 normal;
layout(location=2) in vec3 center;
layout(location=3) in vec3 size;
layout(location=4) in vec4 paint;
const vec3 sun=normalize(vec3(-.72,1.,.52));
const vec3 east=normalize(cross(vec3(0,1,0),sun));
const vec3 north=cross(sun,east);
vec3 lightSpace(vec3 q){
  return vec3(dot(q,east)/22.,dot(q,north)/22.,-dot(q,sun)/54.);
}
`;
const vsWorld = vsHeader+`
uniform vec3 eye;
uniform mat3 axes;
uniform vec2 scale;
out vec3 position,shadePoint;
out vec4 surface;
out vec3 n;
void main(){
  position=center+point*size;
  shadePoint=lightSpace(position+normal*.012)*.5+.5;
  n=normal;
  surface=paint;
  vec3 v=(position-eye)*axes;
  gl_Position=vec4(v.xy/scale, v.z*1.0004-.09, v.z);
}`;
const fsWorld = `#version 300 es
precision highp float;
precision highp sampler2DShadow;
in vec3 position,shadePoint,n;
in vec4 surface;
uniform vec3 eye;
uniform sampler2DShadow shadow;
uniform float clock;
out vec4 color;
float visibility(){
  vec3 p=shadePoint;
  if(any(greaterThan(abs(p-.5),vec3(.497)))) return 1.;
  p.z-=.00028;
  vec2 d=vec2(.00052);
  float a=texture(shadow,p+vec3(d,0));
  a+=texture(shadow,p-vec3(d,0));
  a+=texture(shadow,p+vec3(-d.x,d.y,0));
  a+=texture(shadow,p+vec3(d.x,-d.y,0));
  float fade=smoothstep(.38,.499,max(abs(p.x-.5),abs(p.y-.5)));
  return mix(a*.25,1.,fade);
}
float hash(vec2 x){ return fract(sin(dot(x,vec2(132.21,87.13)))*4175.); }
void main(){
  vec3 d=position-eye;
  float dist=length(d);
  float light=max(dot(n,normalize(vec3(-.72,1.,.52))),0.);
  vec3 sky=vec3(.67,.75,.86)+n.y*.115;
  vec3 key=vec3(1.,.9,.72)*(.48*light*visibility());
  vec3 rgb=surface.rgb*(sky+key);
  if(surface.a>1.5){
    vec2 v=position.xz;
    float w=.52+.24*sin(v.y*6.+sin(v.x*1.4)+clock*1.4)+.2*sin(v.y*10.-v.x*1.5-clock*1.7);
    rgb=mix(vec3(.075,.51,.58),vec3(.46,.83,.83), w*.62+min(.32,dist*.006));
    rgb+=.22*smoothstep(.88,.95,w);
  }else{
    rgb=mix(rgb,surface.rgb,surface.a);
    rgb+=(hash(gl_FragCoord.xy)-.5)*.013;
  }
  float fog=1.-exp(-pow(max(0.,dist-8.)*.0165,1.5));
  color=vec4(mix(rgb,vec3(.80,.895,.94),min(.95,fog)),1.);
}`;
const skyVS = `#version 300 es
out vec2 v;
void main(){
 v=vec2(gl_VertexID==1?3.:-1.,gl_VertexID==2?3.:-1.);
 gl_Position=vec4(v,1.,1.);
}`;
const skyFS = `#version 300 es
precision highp float;
in vec2 v;
uniform vec2 scale;
uniform mat3 axes;
out vec4 color;
void main(){
  vec3 ray=normalize(axes*vec3(v*scale,1));
  vec3 c=mix(vec3(.84,.917,.93),vec3(.255,.643,.879),pow(clamp(ray.y*1.6,0.,1.),.65));
  float h=max(dot(ray,normalize(vec3(-.64,.53,-1.))),0.);
  c+=vec3(.38,.28,.16)*pow(h,12.);
  color=vec4(c,1.);
}`;

const inkCache = new Map();
function rgb(hex){
  if(!inkCache.has(hex)) inkCache.set(hex, [1,3,5].map(i=>parseInt(hex.slice(i,i+2),16)/255));
  return inkCache.get(hex);
}
function cameraAxes(yaw,pitch){
  const c=Math.cos(yaw),s=Math.sin(yaw),h=Math.cos(pitch),v=Math.sin(pitch);
  return [c,0,s, -v*s,h,v*c, h*s,v,-h*c];
}

function createRenderer(canvas) {
  const gl=canvas.getContext('webgl2',{antialias:true,alpha:false,preserveDrawingBuffer:false});
  if(!gl) throw Error('需要启用 WebGL 2 才能显示三维场景。请检查硬件加速设置。');
  function program(vs,fs){
    const p=gl.createProgram();
    for(const [k,src] of [[gl.VERTEX_SHADER,vs],[gl.FRAGMENT_SHADER,fs]]){
      const s=gl.createShader(k);
      gl.shaderSource(s,src); gl.compileShader(s);
      if(!gl.getShaderParameter(s,gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(s));
      gl.attachShader(p,s);gl.deleteShader(s);
    }
    gl.linkProgram(p);
    if(!gl.getProgramParameter(p,gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(p));
    return p;
  }
  const world=program(vsWorld,fsWorld);
  const sky=program(skyVS,skyFS);
  const depth=program(vsHeader+`
    void main(){gl_Position=vec4(lightSpace(center+size*point),1.);}`,
    '#version 300 es\nprecision highp float;void main(){}');
  const loc=(p,key)=>gl.getUniformLocation(p,key);
  const cube=[];
  for(let k=0;k<3;k++) for(const side of [-1,1]){
    const n=[0,0,0]; n[k]=side;
    for(const i of [0,1,3,0,3,2]){
      const q=n.map(v=>v*.5);
      q[(k+1)%3]=(i&1?.5:-.5)*side;
      q[(k+2)%3]=i&2?.5:-.5;
      cube.push(...q,...n);
    }
  }
  const buf=gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER,buf);
  gl.bufferData(gl.ARRAY_BUFFER,new Float32Array(cube),gl.STATIC_DRAW);
  function binding(id,dim,stride,offset,step){
    gl.enableVertexAttribArray(id);
    gl.vertexAttribPointer(id,dim,gl.FLOAT,false,stride*4,offset*4);
    gl.vertexAttribDivisor(id,step);
  }
  function batch(dynamic=false) {
    const vao=gl.createVertexArray(),instances=gl.createBuffer();
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER,buf);
    binding(0,3,6,0,0);binding(1,3,6,3,0);
    gl.bindBuffer(gl.ARRAY_BUFFER,instances);
    binding(2,3,10,0,1);binding(3,3,10,3,1);binding(4,4,10,6,1);
    let count=0;
    return {
      build(fill){
        const data=[];
        fill((x,y,z,a,b,c,hex,glow=0)=>data.push(x,y,z,a,b,c,...rgb(hex),glow));
        gl.bindBuffer(gl.ARRAY_BUFFER,instances);
        gl.bufferData(gl.ARRAY_BUFFER,new Float32Array(data),dynamic?gl.DYNAMIC_DRAW:gl.STATIC_DRAW);
        count=data.length/10;
      },
      draw(){
        gl.bindVertexArray(vao);
        gl.drawArraysInstanced(gl.TRIANGLES,0,36,count);
      }
    };
  }
  const terrain=batch(),machinery=batch(),moving=batch(true);
  const shadowSize=1536;
  const map=gl.createTexture(),fb=gl.createFramebuffer();
  gl.bindTexture(gl.TEXTURE_2D,map);
  gl.texStorage2D(gl.TEXTURE_2D,1,gl.DEPTH_COMPONENT24,shadowSize,shadowSize);
  for(const k of [gl.TEXTURE_MIN_FILTER,gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D,k,gl.LINEAR);
  for(const k of [gl.TEXTURE_WRAP_S,gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D,k,gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_COMPARE_MODE,gl.COMPARE_REF_TO_TEXTURE);
  gl.bindFramebuffer(gl.FRAMEBUFFER,fb);
  gl.framebufferTexture2D(gl.FRAMEBUFFER,gl.DEPTH_ATTACHMENT,gl.TEXTURE_2D,map,0);
  gl.drawBuffers([gl.NONE]);gl.readBuffer(gl.NONE);
  if(gl.checkFramebufferStatus(gl.FRAMEBUFFER)!==gl.FRAMEBUFFER_COMPLETE) throw Error('无法分配投影缓冲');
  gl.bindFramebuffer(gl.FRAMEBUFFER,null);
  let dirty=true;
  function frame(cam,seconds){
    const width=canvas.clientWidth,height=canvas.clientHeight;
    const ratio=Math.min(window.devicePixelRatio||1,1.65,Math.sqrt(2600000/(width*height)));
    const w=Math.max(1,Math.floor(width*ratio)),h=Math.max(1,Math.floor(height*ratio));
    if(canvas.width!==w||canvas.height!==h){canvas.width=w;canvas.height=h;}
    const axes=cameraAxes(cam.yaw,cam.pitch);
    const yScale=Math.min(.97,Math.max(.523,.84*h/w));
    const scale=[yScale*w/h,yScale];
    gl.enable(gl.DEPTH_TEST);gl.enable(gl.CULL_FACE);
    if(dirty){
      gl.bindFramebuffer(gl.FRAMEBUFFER,fb);
      gl.viewport(0,0,shadowSize,shadowSize);
      gl.useProgram(depth);gl.clear(gl.DEPTH_BUFFER_BIT);
      terrain.draw();machinery.draw();
      gl.bindFramebuffer(gl.FRAMEBUFFER,null);dirty=false;
    }
    gl.viewport(0,0,w,h);
    gl.disable(gl.DEPTH_TEST);gl.useProgram(sky);
    gl.clear(gl.DEPTH_BUFFER_BIT);
    gl.uniformMatrix3fv(loc(sky,'axes'),false,axes);gl.uniform2fv(loc(sky,'scale'),scale);
    gl.bindVertexArray(null);
    gl.drawArrays(gl.TRIANGLES,0,3);
    gl.enable(gl.DEPTH_TEST);gl.useProgram(world);
    gl.uniform3fv(loc(world,'eye'),[cam.x,cam.y,cam.z]);
    gl.uniformMatrix3fv(loc(world,'axes'),false,axes);
    gl.uniform2fv(loc(world,'scale'),scale);
    gl.uniform1f(loc(world,'clock'),seconds);
    gl.bindTexture(gl.TEXTURE_2D,map);
    terrain.draw();machinery.draw();moving.draw();
  }
  return {frame,land(fill){terrain.build(fill);dirty=true;},
    build(fill){machinery.build(fill);dirty=true;},animate:moving.build};
}
