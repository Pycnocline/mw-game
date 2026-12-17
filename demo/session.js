// Keep the writable factory, its memory and command history private to this session.
const {initFactory,resetWorld,serialize,restore,commit,stepClock,togglePause,exportData}=(()=>{
  const actions=['view','advance','links','order','cancel','supply','collect','save','restore','reset'];
  const decode=new TextDecoder(),encode=new TextEncoder();
  let engine,moduleCode,trace;
  async function initFactory(){
    const bytes=Uint8Array.from(atob('/*WASM*/'),c=>c.charCodeAt(0));
    moduleCode=await WebAssembly.compile(bytes);
  }
  // Memory growth can invalidate a view. Fetch pointers before looking up the buffer.
  function createEngine(save){
    const e=new WebAssembly.Instance(moduleCode).exports;
    function call(key,arg=0){
      if(!Number.isInteger(arg)||arg<0||arg>4294967295)throw Error('无效的输入数量');
      const error=e.dispatch(actions.indexOf(key),arg);
      const ptr=e.output_ptr(),length=e.output_len();
      const result=decode.decode(new Uint8Array(e.memory.buffer,ptr,length));
      if(error)throw Error(result);
      return result;
    }
    if(save!==undefined){
      if(typeof save!=='string'||save.length>e.input_limit())throw Error('存档不完整');
      const bytes=encode.encode(save);
      if(bytes.length>e.input_limit())throw Error('存档过大');
      const ptr=e.input_ptr();
      new Uint8Array(e.memory.buffer,ptr,bytes.length).set(bytes);
      call('restore',bytes.length);
    }
    return {call,view:()=>JSON.parse(call('view'))};
  }
  function resetWorld(started){
    const next=createEngine(),blocks=newIsland(started);
    next.call('links',topology(blocks,true).links);
    if(started){
      next.call('order',10000);
      next.call('advance',385000);
    }
    applyWorld(next,blocks,initial(),true,5,false);
  }
  function applyWorld(next,blocks,camera,switchOn,rate,flying){
    const net=topology(blocks,switchOn),state=next.view();
    if(state.links!==net.links)throw Error('存档中的线路与生产状态不一致');
    trace={version:1,initial:next.call('save'),steps:[]};
    engine=next;map=blocks;grid=net;sim=state;cam=camera;power=switchOn;speed=rate;
    paused=false;flight=flying;undo.length=0;vertical=0;pendingMs=0;dirty=true;
    pointer=null;hover=null;reticle=null;elapsed=0;keys.clear();
    if(collides(cam.x,cam.y,cam.z))returnHome();
  }
  function serialize(){
    return JSON.stringify({version:1,blocks:[...map],camera:cam,power,speed,flight,factory:engine.call('save')});
  }
  function restore(text){
    if(!text||text.length>1200000)throw Error('没有有效存档');
    const data=JSON.parse(text);
    const {version,blocks,camera:c,power:p,speed:s,flight:f,factory}=data;
    if(version!==1||!Array.isArray(blocks)||blocks.length>4760||typeof p!=='boolean'||
      !rates.includes(s)||typeof f!=='boolean'||typeof factory!=='string'||
      !c||!['x','y','z','yaw','pitch'].every(k=>Number.isFinite(c[k]))||
      Math.abs(c.x)>10||c.z< -8||c.z>9||c.y< -2||c.y>16||Math.abs(c.pitch)>1.56)
        throw Error('存档格式或位置无效');
    const fresh=new Map(),seen=new Set();
    for(const item of blocks){
      if(!Array.isArray(item)||item.length!==2||typeof item[0]!=='string')throw Error('方块记录无效');
      const [k,t]=item,point=xyz(k);
      if(point.length!==3||!point.every(Number.isInteger)||cell(...point)!==k||
         !inside(...point)||fresh.has(k)||(!types.includes(t)&&t!=='rock'))throw Error('方块坐标或类型无效');
      if(types.slice(0,4).includes(t)){
        if(seen.has(t))throw Error('设备记录重复');
        seen.add(t);
      }
      fresh.set(k,t);
    }
    applyWorld(createEngine(factory),fresh,c,p,s,f);
  }
  function commit(action,value=0){
    if(!['links','order','cancel','supply','collect'].includes(action))throw Error('无法记录这个操作');
    engine.call(action,value);
    sim=engine.view();
    trace.steps.push([sim.now_ms,action,value]);
    if(trace.steps.length>=20000){
      trace={version:1,initial:engine.call('save'),steps:[]};
      toast('记录已满，已从当前进度开始新记录');
    }
    updateUI();
  }
  function stepClock(dt){
    if(paused)return;
    pendingMs+=dt*speed;
    if(pendingMs>=1){
      const delta=Math.floor(pendingMs);pendingMs-=delta;
      engine.call('advance',delta);
      // Forecast only for UI snapshots. Render frequency never changes elapsed game time.
      if(now-lastView>=80){lastView=now;sim=engine.view();updateUI();}
    }
  }

  function togglePause(){
    paused=!paused;sim=engine.view();updateUI();
  }
  function exportData(record){
    sim=engine.view();
    return record?JSON.stringify({...trace,end_ms:sim.now_ms,expected:sim}):serialize();
  }
  return {initFactory,resetWorld,serialize,restore,commit,stepClock,togglePause,exportData};
})();
