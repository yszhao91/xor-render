// 显示本次真实会话，不把缺失GPU时间或取消轮次填成零。
export const byId=id=>document.getElementById(id);
const number=value=>Number.isFinite(value)?value.toFixed(2):'未测';
export function status(text,error=false){byId('status').textContent=text;byId('status').dataset.error=String(error);}
export function metrics(data){
  const active=data.state==='running'&&data.window_ms>=250;
  byId('fps').textContent=active?number(data.fps):'—';byId('ms').textContent=active?number(data.mean_ms)+' ms':'—';
  byId('max').textContent=active?number(data.max_ms)+' ms':'—';byId('state').textContent=data.state==='running'?'实时渲染':data.state==='hidden'?'后台暂停':'准备中';
}
export function receipt(data){
  byId('benchmark-receipt').textContent=JSON.stringify(data,null,2);
  byId('rounds').replaceChildren();
  for(const [index,row]of(data.rounds??[]).entries()){
    const tr=document.createElement('tr'),s=row.summary;
    for(const value of [index+1,row.engine,number(s.submitted_fps),
      [s.interval_ms.p50,s.interval_ms.p95,s.interval_ms.p99].map(number).join(' / '),number(s.gpu_pass_span_ms.p50)]){
      const td=document.createElement('td');td.textContent=value;tr.append(td);
    }byId('rounds').append(tr);
  }
  byId('download').disabled=false;
}
