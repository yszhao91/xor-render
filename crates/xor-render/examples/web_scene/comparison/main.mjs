import {cases} from './cases.mjs';
import {ComparisonSession} from './session.mjs';
import {benchmark} from './benchmark.mjs';
import {byId,status,metrics,receipt} from './view.mjs';
import {attachNavigation} from '../navigation.mjs';
import {fields} from '../controls.mjs';
const canvas=byId('scene');let abort,result,busy=false;
const session=new ComparisonSession(canvas,{metrics,error:error=>status(String(error),true),progress:status,
  engine:engine=>{byId('active-engine').textContent=engine==='xor'?'Xor':'three.js r187';byId('engine').value=engine;}});
const lock=value=>{busy=value;byId('settings').disabled=value;byId('compare').disabled=value||!session.host;byId('cancel').disabled=!(value&&abort);canvas.style.pointerEvents=value?'none':'';};
const refreshExposure=()=>{byId('exposure').value=session.state.exposure;byId('exposure-value').textContent=session.state.exposure+' EV';};
async function select(id){
  lock(true);try{const item=cases.find(c=>c.id===id);if(!item)throw Error('未知比较场景');
    byId('case-title').textContent=item.title;byId('case-description').textContent=item.description;
    await session.select(id,byId('engine').value);await session.resize(byId('resolution').value);refreshExposure();
    for(const link of byId('cases').children)link.setAttribute('aria-current',link.dataset.id===id?'page':'false');
    const url=new URL(location.href);url.searchParams.set('case',id);history.replaceState(null,'',url);
    byId('extent').textContent=session.width+' × '+session.height;status('真实渲染中。可拖动相机，或运行串行公平对比。');
  }catch(error){status(String(error),true);}finally{lock(false);}
}
for(const item of cases){const link=document.createElement('a');link.href='?case='+item.id;link.dataset.id=item.id;link.textContent=item.title;
  link.addEventListener('click',event=>{event.preventDefault();if(!busy)void select(item.id);});byId('cases').append(link);}
async function switchEngine(engine){
  if(busy)throw Error('另一个操作尚未结束');lock(true);
  try{await session.engine(engine);}catch(error){status(String(error),true);throw error;}finally{lock(false);}
}
byId('engine').addEventListener('change',()=>void switchEngine(byId('engine').value).catch(()=>{}));
byId('resolution').addEventListener('change',async()=>{try{await session.resize(byId('resolution').value);byId('extent').textContent=session.width+' × '+session.height;}catch(error){status(String(error),true);}});
byId('exposure').addEventListener('input',()=>{session.update({exposure:Number(byId('exposure').value)});refreshExposure();});
byId('reset').addEventListener('click',()=>{session.reset();refreshExposure();session.loop.reset();});
attachNavigation(canvas,{limits:Object.fromEntries(fields.slice(0,3).map(f=>[f.id,{min:f.min,max:f.max}])),
  read:()=>Object.fromEntries(['yaw','pitch','distance'].map((id,i)=>[id,session.state?.inputs[i]??0])),
  write:next=>{if(busy)return;for(const [i,id]of ['yaw','pitch','distance'].entries())session.state.inputs[i]=next[id];session.dirty=true;session.loop.reset();},
  reset:()=>Object.fromEntries(['yaw','pitch','distance'].map((id,i)=>[id,session.fixture.inputs[i]])),render:()=>{}});
async function run(options={}){
  if(busy)throw Error('另一个操作尚未结束');abort=new AbortController();lock(true);
  try{result=await benchmark(session,{...options,signal:abort.signal,progress:status});receipt(result);status('本次串行对比完成；全部轮次见下表。');return result;}
  catch(error){if(error.receipt){result=error.receipt;receipt(result);}status(String(error),true);throw error;}
  finally{abort=null;refreshExposure();lock(false);}
}
byId('compare').addEventListener('click',()=>void run().catch(()=>{}));
byId('cancel').addEventListener('click',()=>abort?.abort());
byId('download').addEventListener('click',()=>{const url=URL.createObjectURL(new Blob([JSON.stringify(result,null,2)],{type:'application/json'}));
  const link=document.createElement('a');link.href=url;link.download='xor-comparison-'+session.id+'.json';link.click();setTimeout(()=>URL.revokeObjectURL(url),1000);});
window.xorComparison={run,select,switchEngine,stop:()=>session.stop(),inspect:async()=>{
  const detail=await session.inspect();return {case:session.id,engine:session.activeEngine,
    width:session.width,height:session.height,frame:session.frame,busy,state:structuredClone(session.state),
    detail:detail?JSON.parse(JSON.stringify(detail)):null};}};
const initial=new URLSearchParams(location.search).get('case')??'lighting-mixed';
await select(initial);
window.addEventListener('pagehide',()=>{abort?.abort();session.dispose();});
