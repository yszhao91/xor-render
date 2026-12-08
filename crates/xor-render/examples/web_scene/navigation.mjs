// 浏览器输入适配：只更新现有相机参数；位姿/投影继续由原Rust SceneConfig计算。
export function attachNavigation(canvas,{read,write,reset,render,limits}) {
  const pointers=new Map();let scheduled=0;
  const enqueue=()=>{if(!scheduled)scheduled=requestAnimationFrame(()=>{scheduled=0;render();});};
  const update=change=>{
    const next={...read()};change(next);
    // 页面输入范围由原fields和Rust checked共同准入；这里只约束用户手势。
    next.yaw=((next.yaw+180)%360+360)%360-180;
    next.pitch=Math.max(limits.pitch.min,Math.min(limits.pitch.max,next.pitch));
    next.distance=Math.max(limits.distance.min,Math.min(limits.distance.max,next.distance));
    write(next);enqueue();
  };
  const distance=()=>{const [a,b]=[...pointers.values()];return a&&b?Math.hypot(a.x-b.x,a.y-b.y):0;};
  const clear=()=>{
    for(const id of pointers.keys())if(canvas.hasPointerCapture(id))canvas.releasePointerCapture(id);
    pointers.clear();canvas.classList.remove('navigating');
  };
  const down=e=>{
    if(e.pointerType==='mouse'&&e.button!==0)return;
    canvas.focus({preventScroll:true});pointers.set(e.pointerId,{x:e.clientX,y:e.clientY});
    canvas.setPointerCapture(e.pointerId);canvas.classList.add('navigating');e.preventDefault();
  };
  const move=e=>{
    const old=pointers.get(e.pointerId);if(!old)return;
    const before=distance();pointers.set(e.pointerId,{x:e.clientX,y:e.clientY});
    if(pointers.size===1)update(v=>{v.yaw-=(e.clientX-old.x)*0.25;v.pitch+=(e.clientY-old.y)*0.2;});
    else {const after=distance();if(before>1&&after>1)update(v=>{v.distance*=before/after;});}
    e.preventDefault();
  };
  const up=e=>{pointers.delete(e.pointerId);if(!pointers.size)canvas.classList.remove('navigating');};
  const wheel=e=>{
    if(e.ctrlKey)return; // 保留系统/浏览器缩放。
    const scale=e.deltaMode===1?16:e.deltaMode===2?canvas.clientHeight:1;
    update(v=>{v.distance*=Math.exp(Math.max(-2,Math.min(2,e.deltaY*scale*0.0015)));});e.preventDefault();
  };
  const home=()=>{clear();write(reset());enqueue();};
  const key=e=>{
    if(e.ctrlKey||e.metaKey||e.altKey)return;
    if(e.key==='Escape'){clear();return;}
    const actions={ArrowLeft:v=>v.yaw+=3,ArrowRight:v=>v.yaw-=3,
      ArrowUp:v=>v.pitch+=3,ArrowDown:v=>v.pitch-=3,
      '+':v=>v.distance/=1.1,'=':v=>v.distance/=1.1,'-':v=>v.distance*=1.1};
    if(e.key==='Home'){home();e.preventDefault();}
    else if(actions[e.key]){update(actions[e.key]);e.preventDefault();}
  };
  const hidden=()=>{if(document.hidden)clear();};
  const bindings=[['pointerdown',down],['pointermove',move],['pointerup',up],['pointercancel',up],
    ['lostpointercapture',up],['wheel',wheel],['dblclick',home],['keydown',key]];
  for(const [name,fn]of bindings)canvas.addEventListener(name,fn,{passive:false});
  window.addEventListener('blur',clear);document.addEventListener('visibilitychange',hidden);
  return ()=>{clear();cancelAnimationFrame(scheduled);for(const [name,fn]of bindings)canvas.removeEventListener(name,fn);
    window.removeEventListener('blur',clear);document.removeEventListener('visibilitychange',hidden);};
}
