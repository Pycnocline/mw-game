const $=id=>document.getElementById(id);
const canvas=$('scene'), clamp=(x,a,b)=>Math.min(b,Math.max(a,x));
const saveKey='mw.island.01', rates=[1,5,20,60];
let renderer,map,grid,sim,cam,dirty=true,selected=5,power=true;
let paused=false,speed=5,mode='',flight=false,vertical=0,onGround=false;
let elapsed=0,now=0,pendingMs=0,toastTimer;
const initial=()=>({x:1.65,y:2.17,z:6.78,yaw:-.143,pitch:-.156});
const keys=new Set(),undo=[];
let autoSave=true,lastView=0;
let pointer=null,hover=null,reticle=null;
const homeHeight=2.17;

function writeSave(silent=false){
  if(silent&&!autoSave)return false;
  try{localStorage.setItem(saveKey,serialize());autoSave=true;if(!silent)toast('已保存到此设备');return true;}
  catch{if(!silent)toast('本地存储不可用，请导出存档');return false;}
}
function toast(text){
  clearTimeout(toastTimer);$('flash').textContent=text;$('flash').hidden=false;
  toastTimer=setTimeout(()=>$('flash').hidden=true,2200);
}
function reconnect(){
  grid=topology(map,power);commit('links',grid.links);
}
function togglePower(){
  if(!grid.m.generator)return toast('请先放置发电机');
  power=!power;reconnect();toast(power?'发电机已启动':'总电源已关闭 · 加工进度已保留');
}
function select(i){
  selected=(i+types.length)%types.length;
  for(const b of $('toolbar').children)b.classList.toggle('chosen',+b.dataset.slot===selected);
}
function drawStation(box,device,animated){
  const {t,k,pos,neighbors}=device;
  const powered=t==='generator'?power:t==='press'?!!(grid.links&1):
    t==='assembler'?!!(grid.links&2):t==='cable'?grid.live.has(k):true;
  const active=t==='press'?sim.pressing:t==='assembler'?sim.assembling:
    t==='warehouse'?sim.stock:t==='pipe'?grid.transfer.length&&sim.in_transit:powered;
  const progress=t==='press'?sim.press_progress_ms/10000:sim.assembly_progress_ms/12000;
  drawMachine(box,t,...pos,neighbors,{powered,active:!!active,progress,time:elapsed},animated);
}
function staticScene(box){
  ground(box,map);
  for(const d of grid.devices)drawStation(box,d,false);
}
function movingScene(box){
  for(const d of grid.devices)drawStation(box,d,true);
  if(grid.transfer.length){
    const path=grid.transfer;
    for(const t of sim.transit_progress_ms){
      const p=t/15000*(path.length-1),i=Math.min(Math.floor(p),path.length-2);
      const [x,y,z]=path[i].map((a,j)=>a+.5+(path[i+1][j]-a)*(p-i));
      box(x,y+.235,z,.18,.074,.19,'#35515d');
      box(x,y+.287,z,.155,.036,.17,'#ffd16b',.52);
    }
  }
  if(reticle&&!mode){
    const [x,y,z]=reticle.pos;
    const tint='#ffcf54';
    for(let k=0;k<3;k++) for(const a of [-1,1])for(const b of [-1,1]){
      const c=[x+.5,y+.5,z+.5],w=[.015,.015,.015];
      c[(k+1)%3]+=a*.507;c[(k+2)%3]+=b*.507;w[k]=1.026;
      box(...c,...w,tint,1);
    }
  }
}
function pointerRay(x,y){
  const axes=cameraAxes(cam.yaw,cam.pitch),aspect=innerWidth/innerHeight;
  const sy=Math.min(.97,Math.max(.523,.84/aspect));
  const u=(2*x/innerWidth-1)*sy*aspect,v=(1-2*y/innerHeight)*sy;
  const dir=[0,1,2].map(i=>axes[i]*u+axes[i+3]*v+axes[i+6]);
  const o=[cam.x,cam.y,cam.z],pos=o.map(Math.floor),face=[0,0,0];
  const sign=dir.map(a=>a<0?-1:1),delta=dir.map(d=>d===0?Infinity:Math.abs(1/d));
  const dist=pos.map((a,i)=>dir[i]?(a+(sign[i]>0?1:0)-o[i])/dir[i]:Infinity);
  const reach=11/Math.hypot(...dir);
  for(let i=0;i<60;i++){
    const key=cell(...pos),type=map.get(key);
    if(type||pos[1]===-4&&inside(pos[0],-3,pos[2]))return {pos,face,key,type:type||'base'};
    const axis=dist.indexOf(Math.min(...dist));
    if(dist[axis]>reach)break;
    pos[axis]+=sign[axis];dist[axis]+=delta[axis];face.fill(0);face[axis]=-sign[axis];
  }
  return null;
}
function centerRay(){return pointerRay(innerWidth/2,innerHeight/2);}
function intersects(x,y,z){
  return Math.abs(x+.5-cam.x)<.74&&Math.abs(z+.5-cam.z)<.74&&y<cam.y+.18&&y+1>cam.y-homeHeight+.005;
}
function edit(hit,remove){
  if(!hit)return toast('靠近方块后再操作');
  const t=types[selected];
  if(remove&&hit.type==='base')return toast('已到达测试场底层');
  if(!remove&&types.slice(0,4).includes(hit.type))return showPanel('orders',hit.type);
  if(!remove&&selected<4&&grid.m[t])return toast(labels[selected]+'已放置 · 拆下后可移动');
  const pos=hit.pos.map((a,i)=>a+(remove?0:hit.face[i])),k=cell(...pos);
  if(!inside(...pos))return toast('已到达建造范围边缘');
  if(!remove&&(intersects(...pos)||map.has(k)))return toast('此处已被占用');
  if(undo.length>=128)undo.shift();
  undo.push([k,map.get(k)]);
  if(remove){
    map.delete(k);
    const i=types.indexOf(hit.type);
    if(i>=0)select(i);
    toast('已拆除'+(labels[i]||'岩石')+' · 按 Z 撤销');
  }else map.set(k,t);
  dirty=true;reconnect();
}
function undoEdit(){
  const edit=undo.at(-1);
  if(!edit)return toast('没有可撤销的建造操作');
  const [key,old]=edit;
  if(old&&intersects(...xyz(key)))return toast('请先离开待恢复的位置');
  if(old)map.set(key,old);else map.delete(key);
  undo.pop();dirty=true;reconnect();toast('已撤销上次建造操作');
}
function collides(x,y,z){
  if(x< -9.74||x>9.74||z< -7.74||z>8.74||y<homeHeight-3-.0001||y>15)return true;
  for(const a of [x-.235,x+.235])for(const c of [z-.235,z+.235]){
    for(let b=Math.floor(y-homeHeight+.001);b<=Math.floor(y+.16);b++){
      if(map.has(cell(Math.floor(a),b,Math.floor(c))))return true;
    }
  }
  return false;
}
function returnHome(){
  cam=initial();
  while(collides(cam.x,cam.y,cam.z)&&cam.y<14)cam.y++;
  vertical=0;
}
function jump(){
  if(onGround&&!flight){vertical=6.8;onGround=false;}
}
function move(dt){
  if(mode)return;
  const key=k=>Number(keys.has(k)),side=key('KeyD')-key('KeyA'),forward=key('KeyW')-key('KeyS');
  const step=(flight?6:4.25)*dt/Math.max(1,Math.hypot(side,forward));
  const a=cam.yaw,dx=(side*Math.cos(a)+forward*Math.sin(a))*step;
  const dz=(side*Math.sin(a)-forward*Math.cos(a))*step;
  if(!collides(cam.x+dx,cam.y,cam.z))cam.x+=dx;
  if(!collides(cam.x,cam.y,cam.z+dz))cam.z+=dz;
  if(flight)vertical=5*(key('Space')-Math.max(key('ShiftLeft'),key('ShiftRight')));
  else vertical=Math.max(-13,vertical-18*dt);
  const dy=vertical*dt;
  if(!collides(cam.x,cam.y+dy,cam.z)){cam.y+=dy;onGround=false;}
  else{
    if(dy<0){
      onGround=true;
      cam.y=Math.round(cam.y-homeHeight)+homeHeight;
    }
    vertical=0;
  }
}
