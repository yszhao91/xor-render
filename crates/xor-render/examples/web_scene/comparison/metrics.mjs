// 报告统一使用最近秩分位数；保留全部长帧，不丢慢轮次。
export function quantiles(values){
  const v=values.toSorted((a,b)=>a-b),n=v.length;if(!n)throw Error('无有效计时样本');
  const q=p=>v[Math.min(n-1,Math.max(0,Math.ceil(n*p)-1))];
  return {count:n,mean:v.reduce((a,b)=>a+b)/n,p50:q(.5),p95:q(.95),p99:q(.99),max:v.at(-1),
    over_16_67ms:v.filter(x=>x>1000/60).length,over_33_33ms:v.filter(x=>x>1000/30).length};
}

export function summarize(samples,timing){
  const interval=quantiles(samples.slice(1).map((s,i)=>s.completed_ms-samples[i].completed_ms));
  const groups=new Map();
  for(const frame of timing?.frames??[]){const list=groups.get(frame.frame)??[];list.push(...frame.passes);groups.set(frame.frame,list);}
  const spans=[...groups.values()].map(p=>(Math.max(...p.map(s=>s.end_ns))-Math.min(...p.map(s=>s.begin_ns)))/1e6);
  return {interval_ms:interval,host_ms:quantiles(samples.slice(1).map(s=>s.host_ms)),submitted_fps:1000/interval.mean,
    gpu_pass_span_ms:spans.length?quantiles(spans):{status:'unavailable',count:0}};
}
