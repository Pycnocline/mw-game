// A compact, hand-composed test island. Only the cell grid participates in
// physics and connectivity. Distant islands, clouds and the beacon are scenery.
const types=['generator','press','assembler','warehouse','cable','pipe','plate','grass'];
const labels=['发电机','冲压机','装配机','仓库','电缆','运输管','基板','草地'];
const dirs=[[1,0,0],[-1,0,0],[0,1,0],[0,-1,0],[0,0,1],[0,0,-1]];
const cell=(x,y,z)=>x+','+y+','+z;
const xyz=k=>k.split(',').map(Number);
const inside=(x,y,z)=>x>=-10&&x<10&&z>=-8&&z<9&&y>=-3&&y<=10;
const preset=[
  [-4,0,0,0],[-2,0,0,1],[1,0,0,2],[4,0,0,3],
  [-3,0,0,4],...[-3,-2,-1,0,1].map(x=>[x,0,-1,4]),
  ...[-1,0,2,3].map(x=>[x,0,0,5])
];
function newIsland(demo){
  const map=new Map();
  for(let x=-10;x<10;x++)for(let z=-8;z<9;z++){
    for(let y=-3;y<0;y++)
      map.set(cell(x,y,z),y===-1?(x>=-7&&x<7&&z>=-3&&z<6?'plate':'grass'):'rock');
  }
  if(demo)for(const [x,y,z,t] of preset)map.set(cell(x,y,z),types[t]);
  return map;
}
const touches=(key)=>dirs.map(d=>cell(...xyz(key).map((v,i)=>v+d[i])));
// Machines are terminals. A cable cannot relay through an adjacent machine.
// Return an ordered path too, so visual cargo follows the accepted route.
function route(map,from,to,kind){
  if(!from||!to)return [];
  const queue=[from],parent=new Map([[from,null]]);
  for(let i=0;i<queue.length;i++){
    for(const k of touches(queue[i])){
      if(k===to&&i>0){
        const path=[to];
        for(let p=queue[i];p;p=parent.get(p)) path.push(p);
        return path.reverse();
      }
      if(map.get(k)===kind&&!parent.has(k)){
        parent.set(k,queue[i]);queue.push(k);
      }
    }
  }
  return [];
}
function topology(map,power){
  const m={},devices=[];
  for(const [k,t] of map){
    const i=types.indexOf(t);
    if(i<0||i>=6)continue;
    if(i<4)m[t]=k;
    const other=t==='pipe'?['press','assembler','warehouse']:['press','assembler','generator'];
    const neighbors=touches(k).map(n=>map.get(n)===t||other.includes(map.get(n)));
    devices.push({k,t,pos:xyz(k),neighbors});
  }
  const a=route(map,m.generator,m.press,'cable');
  const b=route(map,m.generator,m.assembler,'cable');
  const transfer=route(map,m.press,m.assembler,'pipe');
  const output=route(map,m.assembler,m.warehouse,'pipe');
  const links=(power&&a.length?1:0)|(power&&b.length?2:0)|(transfer.length?4:0)|
      (output.length?8:0)|(m.warehouse?16:0);
  const live=new Set();
  if(power&&m.generator){
    live.add(m.generator);
    for(const k of live)for(const n of touches(k))if(map.get(n)==='cable')live.add(n);
  }
  return {m,devices,links,live,transfer:transfer.map(xyz),wireA:!!a.length,wireB:!!b.length};
}

function randomSource(seed){
  return ()=>{seed=(Math.imul(1664525,seed)+1013904223)>>>0;return seed/4294967296;};
}
function landscape(box){
  const rand=randomSource(82939);
  const pick=a=>a[Math.floor(rand()*a.length)];
  const rock=['#6e8089','#82939a','#879698','#657583','#979d96'];
  const meadow=['#88b659','#78ab57','#9ec660','#74a657'];
  function tree(x,y,z,scale,autumn=false){
    const colors=autumn?['#c35127','#ee8134','#ffb73e','#ffd05c']:
      pick([['#155951','#1d7260','#2d8b68','#5da657'],
            ['#244f45','#386c4a','#528647','#8eb84d'],
            ['#184c4d','#23635b','#3b8067','#62a879']]);
    box(x,y+scale*.74,z,scale*.28,scale*1.6,scale*.28,'#76523c');
    for(let i=0;i<4;i++) {
      const r=(1.65-i*.38)*scale;
      box(x,y+(1.29+i*.54)*scale,z,r,scale*.71,r,colors[i]);
    }
  }
  for(const [x,z,w,d] of [[0,-57,210,98],[0,58,210,98],[-56,.5,92,17],[56,.5,92,17]])
    box(x,-1.12,z,w,.15,d,'#2a98b2',2);
  // Rocky headlands and stepped distant ridges
  for(let iz=-20;iz<=20;iz++) for(let ix=-20;ix<=20;ix++){
    const x=ix*2.65,z=iz*2.65,r=Math.hypot(x,z);
    if(r<16||r>54)continue;
    const peaks=[[-31,-22,18,15],[9,-45,21,21],[30,-25,13,13],[-13,-43,13,13],[-31,20,18,21],[23,30,20,15],[37,5,13,20]];
    const height=Math.max(...peaks.map(([a,b,high,size])=>high-Math.hypot(x-a,z-b)*high/size));
    const h=Math.floor(height*.67+rand()*2.5+Math.sin(ix*.94+iz)*1.3)-4;
    if(h< -1)continue;
    const snow=h>6+rand()*2;
    box(x,(h-5)*.5,z,2.66,h+5,2.66,pick(rock));
    box(x,h+.06,z,2.67,snow?1.48:.37,2.67,snow?'#ecf4ee':h>8?pick(rock):pick(meadow));
    if(!snow&&h<=5&&rand()>.23&&r<43)tree(x+rand()-.5,h+.15,z+rand()-.5,.64+rand()*.92);
  }
  for(const [x,z,height] of [[-10,-21,1],[15,-16,-1],[21,-4,0],[-22,6,1],[0,18,1]]){
    for(let a=-4;a<=4;a++) for(let b=-4;b<=4;b++){
      const d=Math.hypot(a,b);
      if(d>3+rand())continue;
      const y=height-Math.floor(d*.78)+Math.floor(rand()*1.5);
      box(x+a,(y-5)/2,z+b,1.01,y+5,1.01,pick(rock));
      box(x+a,y+.02,z+b,1.02,.23,1.02,pick(meadow));
      if(rand()>.84&&d>1.5)tree(x+a,y,z+b,.52+rand()*.72);
    }
  }
  const cream='#fff3d7',red='#e45739',navy='#2f4653';
  for(const [i,w] of [2.24,2.06,1.87,1.68,1.51,1.4].entries())
    box(-10,1.4+i*.9,-21,w,.92,w,i===2||i===3?red:cream);
  box(-10,6.8,-21,2.24,.26,2.24,navy);
  box(-10,7.33,-21,1.32,.86,1.32,'#ffd773',.7);
  box(-10,7.93,-21,1.88,.39,1.88,red);
  box(-10,8.55,-21,.12,.92,.12,navy);
  for(let i=0;i<39;i++){
    const x=rand()*144-72,z=rand()*144-72;
    const y=10+rand()*11;
    for(let j=0;j<4;j++)
      box(x+j*2,y+rand()*1.16,z+rand(),rand()*6+3,.64+rand(),rand()*4+2,'#fffaf0',.74);
  }
  // Edge outside the editable test bed.
  for(let x=-15;x<15;x++) for(let z=-13;z<14;z++){
    if(inside(x,0,z))continue;
    const d=Math.hypot(Math.max(0,Math.abs(x+.5)-9.5),Math.max(0,Math.abs(z)-8));
    if(d>3+rand()*1.6||z< -8&&Math.abs(x)<9) continue;
    const h=Math.floor(1.08-d*1.14+rand()*.7);
    box(x+.5,(h-5)/2,z+.5,1,h+5,1,pick(rock));
    box(x+.5,h-.08,z+.5,1,.22,1,pick(meadow));
    if(rand()>.63&&d>1.3&&(Math.abs(x)>10||z>8))tree(x+.5,h,z+.5,.85+rand()*1.36,rand()>.82);
  }
  box(0,-4,.5,20,2,17,'#72808a');
  // Small safety barriers deliberately leave gaps facing the bay.
  for(const z of [-4.35,7.35])for(const x of [-6.75,4.75]){
    for(let i=0;i<=2;i++){
      box(x+i,.36,z,.085,.72,.085,navy);
      box(x+i,.75,z,.12,.09,.12,'#fee891');
    }
    box(x+1,.65,z,2.04,.075,.08,'#ffc445');
    box(x+1,.32,z,2.04,.045,.055,'#f3c15c');
  }
}

function plate(box,x,y,z,style){
  const seam='#586872';
  const plates=['#97a9b0','#a4b4b9','#a0b1b6','#99adb4'];
  const r=Math.abs(x*917+z*349)%4;
  box(x+.5,y+.466,z+.5,1,.932,1,seam);
  box(x+.5,y+.965,z+.5,.986,.07,.986,plates[r]);
  if(style) {
    const edge=x===-7||x===6||z===-3||z===5;
    if(edge||z===1||z===-2){
      const along=x===-7||x===6;
      box(x+.5,y+1.003,z+(z===1?.12:z===-2?.88:.5),
        along?.078:edge?1:.72,.006,along?1:edge?.078:.055,edge?'#ffb837':'#f3e5b8');
    }
    if(z===0||z===-1) {
      box(x+.5,y+1,z+.5,.98,.012,.98,'#647785');
      for(const a of [.07,.93])box(x+.5,y+1.01,z+a,.82,.012,.026,'#a5b2b6');
    }
  }
}
function ground(box,map){
  const r=randomSource(342);
  for(const [k,t] of map){
    const [x,y,z]=xyz(k);
    if(t==='plate'){plate(box,x,y,z,y===-1);continue;}
    if(t==='rock'){
      if(dirs.some(([a,b,c])=>!map.has(cell(x+a,y+b,z+c))))
        box(x+.5,y+.5,z+.5,1,1,1,['#6e7c84','#827f79','#697783'][Math.abs(x+z+y)%3]);
    } else if(t==='grass'){
      const green=['#8eb857','#9aba50','#acc951','#97bf5b','#8ebb55'];
      box(x+.5,y+.405,z+.5,1,.81,1,'#886445');
      box(x+.5,y+.9,z+.5,1,.2,1,green[Math.floor(r()*5)]);
      if(y===-1&&r()>.57&&!map.has(cell(x,0,z))){
        const dx=x+.24+r()*.45,dz=z+.16+r()*.65;
        for(let j=0;j<3;j++) box(dx+j*.065,.057,dz+(j%2)*.065,.054,.115+r()*.12,.055,j===1?'#628e38':'#cee965');
        if(r()>.66)box(dx+.03,.215,dz+.03,.11,.13,.11,r()>.5?'#fff4d1':'#ff9836');
      }
    }
  }
}
