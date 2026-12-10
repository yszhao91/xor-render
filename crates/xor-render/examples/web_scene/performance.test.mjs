import {test} from 'node:test';
import {strict as assert} from 'node:assert';
import {FrameWindow,createFrameLoop} from './performance.mjs';
import {exampleQuality,qualityPreset} from './controls.mjs';
import {readFileSync} from 'node:fs';

test('用实际间隔计帧率，保留长帧而非把刷新回调数当FPS',()=>{
  const window=new FrameWindow();
  for(const time of [0,10,20,120])window.frame(time,2);
  const result=window.snapshot();
  assert.equal(result.fps,25);assert.equal(result.mean_ms,40);
  assert.equal(result.max_ms,100);assert.equal(result.over_33_33_ms,1);
  assert.equal(result.host_mean_ms,2);
  window.reset();window.frame(5000,1);assert.equal(window.snapshot().fps,null);
  for(let i=1;i<2000;i++)window.frame(5000+i,1);
  assert.equal(window.snapshot().samples,512);
});

function fixture(frame){
  let id=0,time=0,hidden=false;const queue=new Map(),reports=[],errors=[];
  const loop=createFrameLoop({frame,report:d=>reports.push(d),onError:e=>errors.push(e),
    raf:fn=>{queue.set(++id,fn);return id;},caf:id=>queue.delete(id),now:()=>time,hidden:()=>hidden});
  return {loop,queue,reports,errors,setHidden:v=>hidden=v,setTime:v=>time=v,
    async step(t){time=t;const [id,fn]=queue.entries().next().value;queue.delete(id);await fn();}};
}

test('交互提交与连续提交共用时间线，不漏计或重复计帧',async()=>{
  const f=fixture(async()=>true);f.loop.setRunning(true);
  await f.step(0);await f.step(10);await f.step(300);
  f.setTime(310);f.loop.observeFrame(3);await f.step(600);
  assert.equal(f.reports.at(-1).samples,4);
  assert.equal(f.reports.at(-1).window_ms,600);
  f.loop.dispose();
});

test('只保留一个在途提交；暂停恢复及后台切换重置时间窗口',async()=>{
  let resolve;const f=fixture(()=>new Promise(done=>resolve=done));
  f.loop.setRunning(true);const pending=f.step(10);
  assert.equal(f.queue.size,0);f.loop.setRunning(false);f.loop.setRunning(true);
  assert.equal(f.queue.size,0);resolve(true);await pending;assert.equal(f.queue.size,1);
  f.setHidden(true);f.loop.reset();assert.equal(f.queue.size,0);
  assert.equal(f.reports.at(-1).state,'hidden');
  f.setHidden(false);f.loop.reset();assert.equal(f.queue.size,1);
  f.loop.dispose();assert.equal(f.queue.size,0);
});

test('正常忙帧不计为成功提交；真实渲染错误停止调度并保留错误',async()=>{
  let fail=false;const f=fixture(async()=>{if(fail)throw Error('device failure');return false;});
  f.loop.setRunning(true);await f.step(1000);assert.equal(f.reports.at(-1).samples,0);
  fail=true;await f.step(1010);assert.equal(f.errors[0].message,'device failure');
  assert.equal(f.queue.size,0);assert.equal(f.reports.at(-1).state,'error');
});

test('低于45FPS也能在时间窗口内得到有效统计',()=>{
  const window=new FrameWindow();for(let i=0;i<=20;i++)window.frame(i*100,1);
  const r=window.snapshot();assert.equal(r.fps,10);assert.equal(r.samples,20);assert.equal(r.window_ms,2000);
});

test('灯光性能示例默认标准MSAA，显式高质量请求优先且两者都保留FXAA',()=>{
  const data=JSON.parse(readFileSync(new URL('./catalog.json',import.meta.url),'utf8'));
  const mixed=data.examples.find(e=>e.id==='lighting-mixed');
  assert.equal(exampleQuality(mixed),'fxaa');
  assert.equal(exampleQuality(mixed,new URLSearchParams('aa=sampled-fxaa')),'sampled-fxaa');
  for(const model of data.examples.filter(e=>e.scene==='model'&&!e.aa))assert.equal(exampleQuality(model),'sampled-fxaa');
  assert.deepEqual([qualityPreset('fxaa').fxaa,qualityPreset('fxaa').sampled],[true,false]);
  assert.deepEqual([qualityPreset('sampled-fxaa').fxaa,qualityPreset('sampled-fxaa').sampled],[true,true]);
});

test('固定AA对照拒绝冲突，未知策略不能偷偷回退；默认材质模型保留原高质量',()=>{
  assert.throws(()=>exampleQuality({aa:'sampled-fxaa'},new URLSearchParams('aa=fxaa')),/冲突/);
  assert.throws(()=>exampleQuality({},new URLSearchParams('aa=unknown')),/aa只能/);
  assert.equal(exampleQuality({scene:'model'}),'sampled-fxaa');
});
