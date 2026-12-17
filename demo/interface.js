const paths={
  bolt:'M14 2 4 14h7l-1 8 10-12h-7z',
  orders:'M9 5H5v16h14V5h-4M9 3h6v4H9zM9 12h6M9 16h4',
  save:'M4 3h12l5 5v13H3V3h1zM8 3v6h8V3M7 21v-8h10v8',
  help:'M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0M9 9a3 3 0 1 1 4 3c-1 .4-1 1-1 2M12 17h.01',
  close:'m6 6 12 12M18 6 6 18',pause:'M8 5v14M16 5v14',play:'M6 4v16l13-8z',
  gear:'m9 4 1-2h4l1 2 2 1 2-.5 2.5 3.5-1.6 2v4l1.6 2-2.5 3.5-2-.5-2 1-1 2h-4l-1-2-2-1-2 .5L2.5 16 4 14v-4L2.5 8 5 4.5 7 5zM15.5 12a3.5 3.5 0 1 1-7 0 3.5 3.5 0 0 1 7 0'
};
const glyph=name=>`<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${name==='pause'?4:1.9}" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${paths[name]}"/></svg>`;
const fmt=n=>n.toLocaleString('en-US');
function duration(ms){
  const t=Math.ceil(Math.max(0,ms)/1000);
  return Math.floor(t/60)+' 分 '+String(t%60).padStart(2,'0')+' 秒';
}
const reasons={raw_shortage:'原料不足',warehouse_missing:'缺少仓库',warehouse_full:'成品仓已满',
  press_power_off:'冲压断电',assembly_power_off:'装配断电',pipe_broken:'运输管断开',output_broken:'入库管断开'};
const statuses={queued:'排队中',running:'生产中',blocked:'阻塞',complete:'已完成',cancelled:'已取消'};
const percent=t=>100*t.delivered/t.units;
const titleOf=t=>labels[types.indexOf(t)]||'岩石';
const reason=t=>reasons[t.blocked_reason]||'等待前单';
function etaLabel(t){
  if(t.status==='cancelled')return '已停止新批次';
  if(t.status==='complete')return '已交付至仓库';
  if(t.shortage)return '还缺 '+fmt(t.shortage)+' 件原料';
  if(t.blocked_reason==='warehouse_full'&&sim.capacity-sim.stock>=100)return '交付前需取货';
  if(t.eta_ms===null)return reason(t);
  return '剩余 '+duration(t.eta_ms-sim.now_ms);
}

// Project the real model into the build palette. A depth sort is sufficient
// for these small icons; game geometry is rendered separately with a depth buffer.
function iconFor(canvas,t){
  canvas.width=136;canvas.height=136;
  const ctx=canvas.getContext('2d'),faces=[];
  const project=([x,y,z])=>[68+75*(x-z*.59-.205),69+82*(.29*x+.43*z-y+.14)];
  function box(x,y,z,w,h,d,hex){
    const point=i=>[x+(i&1?.5:-.5)*w,y+(i&2?.5:-.5)*h,z+(i&4?.5:-.5)*d];
    for(const [indices,br] of [[[1,3,7,5],.72],[[4,5,7,6],.97],[[2,3,7,6],1.27]]){
      const p=indices.map(point);
      const color=rgb(hex).map(u=>Math.round(255*Math.min(1,u*br)));
      faces.push([p.reduce((a,[x,y,z])=>a+x*.59+z+y*.67,0),p.map(project),'rgb('+color.join(',')+')']);
    }
  }
  if(t==='plate')plate(box,0,0,0,false);
  else if(t==='grass'){
    box(.5,.38,.5,1,.76,1,'#a46f43');box(.5,.88,.5,1,.24,1,'#90bf52');
  }else for(const a of [false,true])drawMachine(box,t,0,0,0,[true,true,false,false,false,false],{powered:true,active:true},a);
  for(const [,p,color] of faces.sort((a,b)=>a[0]-b[0])){
    ctx.beginPath();p.forEach(([x,y])=>ctx.lineTo(x,y));ctx.closePath();
    ctx.strokeStyle=color;ctx.fillStyle=color;ctx.lineWidth=.9;ctx.fill();ctx.stroke();
  }
}
function initInterface(){
  for(const el of document.querySelectorAll('[data-icon]'))el.innerHTML=glyph(el.dataset.icon);
  for(const [i,t] of types.entries()){
    const btn=document.createElement('button');
    btn.dataset.slot=i;btn.className='slot';btn.title=labels[i]+'  ['+(i+1)+']';
    btn.innerHTML=`<em>${i+1}</em><canvas></canvas>${labels[i]}`;
    iconFor(btn.querySelector('canvas'),t);
    btn.onclick=()=>select(i);
    $('toolbar').append(btn);
  }
  select(5);
  $('pause').onclick=togglePause;
  $('speed').onclick=()=>{speed=rates[(rates.indexOf(speed)+1)%rates.length];updateUI();};
  $('power').onclick=togglePower;
  for(const b of document.querySelectorAll('[data-panel]'))b.onclick=()=>showPanel(b.dataset.panel);
  $('close').onclick=hidePanel;
  $('veil').onclick=e=>{if(e.target===$('veil'))hidePanel();};
  $('panel').onclick=panelClick;
  $('read').onchange=async()=>{
    const file=$('read').files[0];if(!file)return;
    try{
      if(file.size>1500000)throw Error('文件过大');
      restore(await file.text());hidePanel();toast('已导入工场');
    }catch(e){notice('无法读取该存档 · '+e.message);}
    $('read').value='';
  };
}
function updateUI(){
  const t=sim.orders.find(o=>!['complete','cancelled'].includes(o.status))||sim.orders.at(-1);
  const pending=t&&t.status!=='complete'&&t.status!=='cancelled';
  $('power').innerHTML=glyph('bolt')+(!grid.m.generator?'无电源':power?'已通电':'已断电');
  $('power').classList.toggle('off',!power||!grid.m.generator);
  $('pause').innerHTML=glyph(paused?'play':'pause');$('speed').textContent=speed+'×';
  $('running').classList.toggle('idle',!!t?.blocked_reason||paused||!t);
  $('running').textContent=paused?'已暂停':t?statuses[t.status]:'待下单';
  $('quantity').innerHTML=t?fmt(t.delivered)+' <small>/ '+fmt(t.units)+' 件</small>':'<small>新建生产订单 →</small>';
  $('ratio').style.width=(t?percent(t):0)+'%';
  $('eta').textContent=t?etaLabel(t):'每批 100 件';
  $('moving').textContent=pending?'在途 '+fmt(sim.in_transit):'库存 '+fmt(sim.stock);
  $('flight').hidden=!flight;$('flight').textContent='飞行中 · 空格上升 / Shift 下降';
  if(mode==='orders')refreshOrders();
  if(mode==='world')$('worldTime').textContent=duration(sim.now_ms);
}
let bearing;
function compass(){
  const angle=Math.round(cam.yaw*180/Math.PI);
  if(bearing===angle)return;
  bearing=angle;
  let ticks='';
  for(let i=Math.floor(angle/5)-9;i<=Math.floor(angle/5)+9;i++){
    const x=123+(i*5-angle)*2.6;
    if(i%9===0)ticks+=`<span style="left:${x}px">${['北','东北','东','东南','南','西南','西','西北'][((i/9)%8+8)%8]}</span>`;
    ticks+=`<i style="left:${x}px;height:${i%3?4:8}px"></i>`;
  }
  $('ticks').innerHTML=ticks;
}
function hidePanel(){
  mode='';$('veil').hidden=true;keys.clear();hover=null;updateUI();canvas.focus();
}
function showPanel(name,inspect){
  if(document.pointerLockElement)document.exitPointerLock();
  keys.clear();mode=name;pointer=null;hover=null;$('veil').hidden=false;
  $('heading').textContent=({orders:'生产订单',help:'操作说明',world:'工场与存档',restart:'更换工场'})[name];
  const panel=$('panel');
  if(mode==='orders'){
    panel.innerHTML=`<h2>精密齿轮</h2>
      <div class="row"><input id="units" type="number" min="100" max="30000" step="100" value="10000" aria-label="生产件数"><button data-action="order" class="primary">下达订单</button></div>
      <div class="note">每批 100 件 · 整单预留 · 剩余时间按游戏时钟计算</div>
      <div id="message" role="status"></div>
      <div class="row spread"><h2>仓库</h2><small id="stockText"></small></div>
      <div class="info" id="stock"></div>
      <div class="row even"><button data-action="supply">补料 +10,000</button><button data-action="collect">领取全部成品</button></div>
      <div class="row spread"><h2>设备与物流</h2><small id="pathStatus"></small></div>
      <div id="equipment" class="info"></div><div id="repair" class="note"></div>
      <div class="row spread"><h2>订单记录</h2><small id="clock"></small></div>
      <div id="tickets"></div>`;
    if(inspect)notice('正在检查 · '+titleOf(inspect));
  }else if(mode==='world'){
    panel.innerHTML=`<h2>海岬工场 · 本地单人</h2><p>世界已运行 <b id="worldTime"></b>。退出或切换到后台时暂停。保存后在同一浏览器和路径打开可继续。</p>
      <div class="row even"><button data-action="save" class="primary">保存进度</button><button data-action="load">读取存档</button></div>
      <h2>携带存档</h2><p>本地文件的浏览器存储可能受限。更换设备或移动试玩文件前，请导出存档。</p>
      <div class="row even"><button data-action="export">导出存档</button><button data-action="import">导入存档</button></div>
      <h2>复核生产</h2><p>从本次载入开始记录连通状态与生产操作，可在无画面回放器中复核。</p>
      <button data-action="trace">导出生产记录</button>
      <h2>试验场</h2><p>示范产线从第 385 秒开始。空白工场只保留地形与原料，供你从头搭建。</p>
      <div class="row even"><button data-action="demo">重开示范产线</button><button data-action="empty">新建空白工场</button></div>
      <div class="row even" style="margin-top:10px"><button data-action="home">回到初始视角</button><button data-action="undo">撤销上次建造</button></div>
      <div class="note" id="message" role="status"></div>`;
  }else if(mode==='help'){
    panel.innerHTML=`<h2>亲手试一条产线</h2>
      <p>按 G 断电，查看订单进度，再复电。右键拆下银色运输管，然后对准空位下方的地板左键装回。按 O 检查交期，成品入库后可领取。</p>
      <div class="help"><b>W A S D · 空格</b><span>移动与跳跃</span><b>拖动 · 方向键</b><span>转动视角</span><b>左键 · 右键</b><span>放置或查看设备 · 拆除方块</span><b>1–8 · 滚轮</b><span>选择建造栏物品</span><b>Z · R</b><span>撤销建造 · 返回起点</span><b>F · 空格 / Shift</b><span>切换飞行 · 上升 / 下降</span><b>E · O · G</b><span>检查设备 · 订单台 · 总电源</span><b>P · T · K</b><span>暂停 · 倍率 · 本地保存</span><b>L · Esc</b><span>锁定鼠标 · 释放鼠标或关闭面板</span></div>
      <h2>从空地建厂</h2><p>在存档菜单新建空白工场。每种主设备各一台。用橙色电缆从发电机分别接到冲压机和装配机。再用银管依次连通冲压机、装配机、仓库。相邻才相连，每段至少一根管或线，设备不能充当中继。</p>
      <p>地表可向下开挖三层，边界外为远景。</p>`;
  }
  panel.scrollTop=0;updateUI();$('close').focus();
}
function notice(s){
  if($('message')&&mode)$('message').textContent=s;else toast(s);
}
function info(entries){
  return entries.map(([label,v])=>`<div><small>${label}</small><b>${typeof v==='number'?fmt(v):v}</b></div>`).join('');
}
function refreshOrders(){
  $('clock').textContent='游戏时间 '+duration(sim.now_ms);
  $('stockText').textContent='成品 '+fmt(sim.stock)+' / 10,000';
  $('stock').innerHTML=info([['实存原料',sim.raw],['已预留',sim.reserved],['可用原料',sim.available],['成品',sim.stock],['已领取',sim.collected],['在途',sim.in_transit]]);
  const btn=$('panel').querySelector('[data-action=supply]');
  const room=Math.min(10000,sim.raw_capacity-sim.raw);
  btn.disabled=room===0||!grid.m.warehouse;btn.textContent='补料 +'+fmt(room);
  $('panel').querySelector('[data-action=collect]').disabled=!sim.stock||!grid.m.warehouse;
  $('equipment').innerHTML=info([
    ['冲压 '+sim.pressing+' 件',Math.floor(sim.press_progress_ms/100)+'%'],
    ['等待装配',sim.waiting],['装配 '+sim.assembling+' 件',Math.floor(sim.assembly_progress_ms/120)+'%']]);
  const missing=types.slice(0,4).filter(t=>!grid.m[t]).map(titleOf);
  const fix=missing.length?'请放置'+missing.join('、'):!power?'请接通总电源':
    !grid.wireA?'用电缆连接发电机与冲压机':!grid.wireB?'用电缆连接发电机与装配机':
    !(grid.links&4)?'修复冲压机到装配机的运输管':!(grid.links&8)?'修复装配机到仓库的运输管':
    sim.stock>=sim.capacity?'成品仓已满，请领取成品':sim.blocked_reason==='raw_shortage'?'请补充原料':'';
  $('pathStatus').textContent=grid.links===31?'供电正常 · 管线连通':'线路待检查';
  $('repair').textContent=fix;
  // Keep buttons in the DOM while the clock advances, including during a click.
  const tickets=$('tickets');
  if(!sim.orders.length){tickets.innerHTML='<p>还没有订单。输入件数即可排产。</p>';return;}
  if(!tickets.childElementCount||tickets.firstElementChild.tagName==='P')tickets.replaceChildren();
  for(const t of sim.orders){
    let ticket=$('job'+t.id);
    if(!ticket){
      ticket=document.createElement('div');ticket.className='ticket';ticket.id='job'+t.id;
      ticket.innerHTML=`<div class="row"><strong>#${t.id} · 精密齿轮</strong><span class="tag"></span><button data-action="cancel" data-id="${t.id}">取消订单</button></div><div class="bar"><div></div></div><div class="row spread"><small></small><small></small></div>`;
      tickets.prepend(ticket);
    }
    const tag=ticket.querySelector('.tag');tag.textContent=statuses[t.status];tag.classList.toggle('idle',!!t.blocked_reason);
    ticket.querySelector('button').hidden=['complete','cancelled'].includes(t.status);
    ticket.querySelector('.bar>div').style.width=percent(t)+'%';
    ticket.querySelector('small').textContent=fmt(t.delivered)+' / '+fmt(t.units)+' 件';
    ticket.querySelector('small:last-child').textContent=etaLabel(t);
  }
}
function panelClick(e){
  const b=e.target.closest('[data-action]');if(!b)return;
  const action=b.dataset.action;
  try{
    switch(action){
      case 'order':commit('order',Number($('units').value));notice('已提交订单 #'+sim.orders.length);break;
      case 'cancel':commit('cancel',Number(b.dataset.id));notice('已取消未开工部分，已开工批次完成后入仓。');break;
      case 'collect':{const n=sim.stock;commit('collect',0);notice('已领取 '+fmt(n)+' 件齿轮');break;}
      case 'supply':commit('supply',Math.min(10000,sim.raw_capacity-sim.raw));notice('原料已入仓');break;
      case 'load':restore(localStorage.getItem(saveKey));hidePanel();toast('已恢复上次保存的进度');break;
      case 'save':if(writeSave())notice('已保存至本机');else notice('本地存储不可用，请导出存档');break;
      case 'trace':case 'export':{
        const record=action==='trace';
        const body=exportData(record);
        const a=document.createElement('a');
        a.href=URL.createObjectURL(new Blob([body],{type:'application/json'}));
        a.download=(record?'mw-trace-':'mw-island-')+sim.now_ms+'.json';a.click();setTimeout(()=>URL.revokeObjectURL(a.href),5000);break;
      }
      case 'import':$('read').click();break;
      case 'undo':hidePanel();undoEdit();break;
      case 'home':hidePanel();returnHome();break;
      case 'empty':case 'demo':
        if(window.confirm('重新开始会替换本地进度。请先导出想保留的存档。继续吗？')){
          resetWorld(action==='demo');hidePanel();autoSave=true;writeSave(true);
        }break;
    }
  }catch(e){notice(e.message);}
}
