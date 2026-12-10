// 浏览器宿主遥测：统计真实提交完成间隔，不代替显示器呈现/GPU时间戳。
export class FrameWindow {
  constructor(){this.reset();}
  reset(){this.previous=null;this.samples=[];}
  frame(time,hostMs){
    if(this.previous!==null&&time>this.previous){
      this.samples.push({time,ms:time-this.previous,hostMs});
      while(this.samples.length>512||(this.samples.length>1&&this.samples[0].time<time-2000))this.samples.shift();
    }
    this.previous=time;
  }
  snapshot(){
    const samples=this.samples,ms=samples.reduce((v,s)=>v+s.ms,0),n=samples.length;
    return {samples:n,window_ms:ms,fps:ms?1000*n/ms:null,mean_ms:n?ms/n:null,
      max_ms:n?Math.max(...samples.map(s=>s.ms)):null,
      over_16_67_ms:samples.filter(s=>s.ms>1000/60).length,
      over_33_33_ms:samples.filter(s=>s.ms>1000/30).length,
      host_mean_ms:n?samples.reduce((v,s)=>v+s.hostMs,0)/n:null};
  }
}

// 一个在途Promise；暂停/后台不继续调度，恢复不把停顿计为长帧。
export function createFrameLoop({frame,report,onError,now=()=>performance.now(),
  raf=fn=>requestAnimationFrame(fn),caf=id=>cancelAnimationFrame(id),hidden=()=>document.hidden}){
  const meter=new FrameWindow();let running=false,inflight=false,ticket=0,lastReport=0,epoch=0;
  const publish=state=>report({...meter.snapshot(),state});
  const observeFrame=hostMs=>{
    if(!running||hidden())return;
    const end=now();meter.frame(end,hostMs);
    if(end-lastReport>=250){lastReport=end;publish('running');}
  };
  const schedule=()=>{if(running&&!inflight&&!ticket&&!hidden())ticket=raf(tick);};
  async function tick(){
    ticket=0;if(!running||inflight||hidden())return;
    inflight=true;const version=epoch,start=now();
    try{
      const accepted=await frame();
      if(accepted&&version===epoch&&running&&!hidden()){
        observeFrame(now()-start);
      }
    }catch(error){running=false;epoch++;meter.reset();publish('error');onError(error);}
    finally{inflight=false;schedule();}
  }
  return {
    observeFrame,
    setRunning(value){running=!!value;this.reset();schedule();},
    reset(){epoch++;meter.reset();lastReport=0;if(ticket)caf(ticket);ticket=0;publish(running?(hidden()?'hidden':'sampling'):'paused');schedule();},
    get running(){return running;},
    dispose(){running=false;this.reset();},
  };
}

export function attachPerformance({frame,onError}){
  const byId=id=>document.getElementById(id),format=v=>v===null?'—':v.toFixed(1);
  const loop=createFrameLoop({frame,onError,report:data=>{
    byId('performance-toggle').textContent=data.state==='paused'||data.state==='error'?'开始连续渲染':'暂停连续渲染';
    byId('performance-toggle').setAttribute('aria-pressed',String(!['paused','error'].includes(data.state)));
    const active=data.state==='running'&&data.window_ms>=250;
    byId('frame-fps').textContent=active?format(data.fps):'—';
    byId('frame-ms').textContent=active?format(data.mean_ms)+' ms':'—';
    byId('frame-max').textContent=active?format(data.max_ms)+' ms':'—';
    byId('frame-host').textContent=active?format(data.host_mean_ms)+' ms':'—';
    byId('frame-slow').textContent=active?`${data.over_16_67_ms} / ${data.over_33_33_ms}`:'—';
    const labels={paused:'已暂停',hidden:'后台暂停',sampling:'采样中',running:'连续渲染',error:'错误停测'};
    byId('performance-state').textContent=`${labels[data.state]} · ${data.samples}个间隔 / ${(data.window_ms/1000).toFixed(2)}s`;
    byId('performance-panel').dataset.state=data.state;
    byId('performance-receipt').textContent=JSON.stringify({...data,
      viewport:{width:byId('scene').width,height:byId('scene').height,dpr:devicePixelRatio},
      scope:'浏览器提交完成间隔；不代表GPU完成或显示器呈现'},null,2);
  }});
  const toggle=()=>loop.setRunning(!loop.running),reset=()=>loop.reset();
  const visibility=()=>loop.reset();
  byId('performance-toggle').addEventListener('click',toggle);
  byId('performance-reset').addEventListener('click',reset);
  document.addEventListener('visibilitychange',visibility);
  return {start:()=>loop.setRunning(true),pause:()=>loop.setRunning(false),reset,observeFrame:loop.observeFrame,
    dispose(){loop.dispose();byId('performance-toggle').removeEventListener('click',toggle);
      byId('performance-reset').removeEventListener('click',reset);document.removeEventListener('visibilitychange',visibility);}};
}
