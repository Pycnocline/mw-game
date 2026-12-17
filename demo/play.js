function turn(dx,dy){
  cam.yaw=(cam.yaw+dx*.004)%(Math.PI*2);
  cam.pitch=clamp(cam.pitch-dy*.004,-1.5,1.5);
}
function bindInput(){
  const locked=()=>document.pointerLockElement===canvas;
  document.addEventListener('keydown',e=>{
    if(e.code==='Escape'&&mode){hidePanel();return;}
    if(mode){
      if(e.target.tagName!=='INPUT'&&(e.code==='KeyO'&&mode==='orders'||e.code==='KeyH'&&mode==='help'))hidePanel();
      if(e.code==='Enter'&&e.target.id==='units')$('panel').querySelector('[data-action=order]').click();
      return;
    }
    if(e.metaKey||e.ctrlKey||e.altKey)return;
    if(['Space','ArrowLeft','ArrowRight','ArrowUp','ArrowDown'].includes(e.code))e.preventDefault();
    keys.add(e.code);if(e.repeat)return;
    if(/^Digit[1-8]$/.test(e.code))select(Number(e.code.slice(-1))-1);
    switch(e.code){
      case 'KeyG':togglePower();break;
      case 'KeyE':showPanel('orders',(reticle||centerRay())?.type);break;
      case 'KeyO':showPanel('orders');break;
      case 'KeyH':showPanel('help');break;
      case 'KeyP':$('pause').click();break;
      case 'KeyT':$('speed').click();break;
      case 'KeyR':returnHome();break;
      case 'KeyZ':undoEdit();break;
      case 'KeyK':writeSave();break;
      case 'KeyL':
        if(locked())document.exitPointerLock();
        else if(canvas.requestPointerLock)canvas.requestPointerLock()?.catch(()=>toast('可按住鼠标拖动环顾'));
        else toast('可按住鼠标拖动环顾');
        break;
      case 'KeyF':flight=!flight;vertical=0;updateUI();break;
      case 'Space':jump();break;
    }
  });
  document.addEventListener('keyup',e=>keys.delete(e.code));
  window.addEventListener('blur',()=>{keys.clear();pointer=null;hover=null;});
  document.addEventListener('pointerlockchange',()=>{
    pointer=null;hover=null;$('aim').hidden=!locked();
  });
  document.addEventListener('mousemove',e=>{if(locked()&&!mode)turn(e.movementX,e.movementY);});
  canvas.oncontextmenu=e=>e.preventDefault();
  canvas.onwheel=e=>{e.preventDefault();select(selected+Math.sign(e.deltaY));};
  canvas.onpointerdown=e=>{
    if(pointer||mode)return;
    e.preventDefault();canvas.focus();
    pointer={x:e.clientX,y:e.clientY,id:e.pointerId,drag:false,button:e.button};
    if(!locked())canvas.setPointerCapture(e.pointerId);
  };
  canvas.onpointermove=e=>{
    if(locked()||mode)return;
    hover=[e.clientX,e.clientY];
    if(!pointer||e.pointerId!==pointer.id)return;
    const dx=e.clientX-pointer.x,dy=e.clientY-pointer.y;
    if(pointer.drag||Math.abs(dx)+Math.abs(dy)>4){
      turn(dx,dy);pointer.x=e.clientX;pointer.y=e.clientY;pointer.drag=true;hover=null;
    }
  };
  canvas.onpointerleave=()=>{hover=null;};
  canvas.onpointercancel=()=>{pointer=null;};
  canvas.onpointerup=e=>{
    const p=pointer;if(!p||p.id!==e.pointerId)return;
    pointer=null;
    if(!mode&&!p.drag){
      const hit=locked()?centerRay():pointerRay(e.clientX,e.clientY);
      if(p.button===1)showPanel('orders',hit?.type);
      else edit(hit,p.button===2);
    }
  };
  document.addEventListener('visibilitychange',()=>{
    now=performance.now();
    if(document.hidden){keys.clear();writeSave(true);}
  });
  window.addEventListener('pagehide',()=>writeSave(true));
}
let lastTarget='',lastSave=0;
function tick(time){
  const dt=Math.max(0,time-now);now=time;
  if(document.hidden){requestAnimationFrame(tick);return;}
  try{
    stepClock(dt);
    if(!paused)elapsed+=dt*.001;
    if(!mode){
      const axis=(a,b)=>Number(keys.has(a))-Number(keys.has(b));
      turn(axis('ArrowRight','ArrowLeft')*.4*dt,axis('ArrowDown','ArrowUp')*.4*dt);
      for(let t=Math.min(.16,dt/1000);t>0;t-=1/80)move(Math.min(1/80,t));
    }
    if(dirty){renderer.build(staticScene);dirty=false;}
    const locked=document.pointerLockElement===canvas;
    reticle=mode?null:locked?centerRay():hover?pointerRay(...hover):null;
    const target=reticle?.type;
    const hint=!target?'':target==='base'?'测试场底层':
      titleOf(target)+'  ·  '+(types.slice(0,4).includes(target)?'左键检查':'左键放置'+labels[selected])+'  /  右键拆除';
    if(lastTarget!==hint){
      $('target').hidden=!hint;$('target').textContent=lastTarget=hint;
    }
    compass();
    renderer.animate(movingScene);renderer.frame(cam,elapsed);
    if(time-lastSave>=15000){lastSave=time;writeSave(true);}
    requestAnimationFrame(tick);
  }catch(e){fatal(e);}
}
function fatal(error){
  $('boot').textContent='工场已暂停 · '+error.message;$('boot').hidden=false;console.error(error);
}
async function start(){
  await initFactory();
  renderer=createRenderer(canvas);renderer.land(landscape);
  resetWorld(true);
  try{
    const text=localStorage.getItem(saveKey);
    if(text){restore(text);toast('已恢复本地工场');}
  }catch{autoSave=false;toast('无法恢复存档，已暂停自动保存。可导出存档。');}
  initInterface();bindInput();updateUI();$('boot').hidden=true;
  now=performance.now();requestAnimationFrame(tick);
}
start().catch(fatal);
