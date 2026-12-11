// ABBA串行，不并排争用同一GPU；取消/后台或失败轮次不发布为合格结果。
import {summarize} from './metrics.mjs';
const delay=ms=>new Promise(resolve=>setTimeout(resolve,ms));
export async function benchmark(session,{seconds=8,warmup=2,sequence=['xor','three','three','xor'],signal,progress=()=>{}}){
  if(!Number.isFinite(seconds)||!Number.isFinite(warmup)||seconds<5||seconds>30||warmup<1||warmup>10||
    sequence.length!==4||sequence.join(',')!=='xor,three,three,xor')throw Error('测试预算或ABBA序列非法');
  const result={schema:'xor-comparison-session/1',case:session.id,status:'running',width:session.width,height:session.height,
    seconds,warmup,scope:'提交完成FPS，不是显示FPS；相同输入不等于BRDF/ACES像素等价',rounds:[]};
  let disrupted=false,measuring=false;
  const visibility=()=>{if(measuring&&(document.hidden||!document.hasFocus()))disrupted=true;};
  for(const event of ['blur','visibilitychange'])addEventListener(event,visibility);
  const check=()=>{if(signal?.aborted)throw new DOMException('用户取消','AbortError');
    if(session.error)throw session.error;
    if(disrupted||document.hidden||!document.hasFocus())throw Error('测量中页面失焦或进入后台，拒收本轮');};
  try{
    for(const engine of sequence){
      check();session.reset();await session.engine(engine);progress(`正在预热 ${engine}…`);
      const start=performance.now();
      while(session.frame<60||(await session.inspect()).studio_ready===false){check();if(performance.now()-start>60000)throw Error('预热未就绪');await delay(50);}
      await delay(warmup*1000);check();
      const gpu=window.__comparisonGpu;if(gpu){gpu.frames=[];gpu.enabled=true;}
      session.raw=[];session.measuring=true;measuring=true;disrupted=false;progress(`正在测量 ${engine}：${seconds}秒`);
      await delay(seconds*1000);session.measuring=false;if(gpu)gpu.enabled=false;
      await session.stop();measuring=false;check();
      while(gpu?.pending){check();await delay(10);}
      if(gpu?.errors.length)throw Error('GPU计时失败：'+gpu.errors.join(';'));
      const detail=JSON.parse(JSON.stringify(session.host.detail()));
      if(engine==='xor'&&(detail.frame.scene_programs.frame_created_pipelines||detail.frame.uploaded_vertex_bytes||detail.frame.uploaded_index_bytes))
        throw Error('稳定帧仍准备PSO/上传几何');
      const row={engine,summary:summarize(session.raw,gpu),samples:session.raw,detail,
        adapter:gpu?.adapters?.at(-1)??null,timing:gpu?JSON.parse(JSON.stringify(gpu)):null};
      result.rounds.push(row);progress(`${engine} ${row.summary.submitted_fps.toFixed(1)} FPS`);
    }
    result.status='completed';return result;
  }catch(error){result.status=error.name==='AbortError'?'cancelled':'failed';result.error=String(error);
    result.incomplete={engine:session.activeEngine,samples:session.raw};throw Object.assign(error,{receipt:result});}
  finally{for(const event of ['blur','visibilitychange'])removeEventListener(event,visibility);
    session.measuring=false;if(window.__comparisonGpu)window.__comparisonGpu.enabled=false;await session.stop();session.loop.setRunning(true);}
}
