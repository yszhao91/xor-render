// 只呈现采集结果；保留每轮与异常，不从截图推断GPU能力或性能。
import {cases} from './cases.mjs';
const node=(tag,text)=>{const e=document.createElement(tag);if(text!==undefined)e.textContent=text;return e;};
const byId=id=>document.getElementById(id),format=n=>Number.isFinite(n)?n.toFixed(1):'未测';
const range=values=>{const finite=values.filter(Number.isFinite);return finite.length?format(Math.min(...finite))+'–'+format(Math.max(...finite)):'未测';};
function table(rows,app=false){
  const wrapper=node('div');wrapper.className='table-wrap';const table=node('table'),head=node('thead'),tr=node('tr');
  for(const label of ['场景','引擎','全部轮次FPS','P95帧间隔ms','GPU跨度P50 ms','超过16.67ms / 样本'])tr.append(node('th',label));
  head.append(tr);table.append(head);const body=node('tbody');
  for(const item of cases)for(const engine of app?['xor','ue']:['xor','three']){
    const runs=rows.filter(r=>r.case===item.id&&r.engine===engine);if(!runs.length)continue;
    const row=node('tr'),samples=runs.reduce((n,r)=>n+r.interval_ms.count,0),slow=runs.reduce((n,r)=>n+r.interval_ms.over_16_67ms,0);
    for(const value of [item.title,engine,range(runs.map(r=>r.fps)),range(runs.map(r=>r.interval_ms.p95)),
      range(runs.map(r=>r.gpu_span_ms?.p50)),`${slow} / ${samples}`])row.append(node('td',value));body.append(row);
  }
  table.append(body);wrapper.append(table);return wrapper;
}
function screenshots(data){
  for(const item of cases){const section=node('article');section.className='case-section';
    const heading=node('h3'),link=node('a',item.title);link.href='./?case='+item.id;heading.append(link);section.append(heading);
    const grid=node('div');grid.className='evidence-grid';
    for(const [key,label]of [['xor','Web · Xor'],['three','Web · three.js'],['app_xor','App · Xor原生'],['app_ue','App · UE']]){
      const figure=node('figure'),image=node('img');image.src='./report-data/'+data.images[item.id][key];image.alt=item.title+'，'+label;
      image.loading='lazy';image.width=1280;image.height=720;figure.append(image,node('figcaption',label+'，1280×720，0 EV'));grid.append(figure);
    }section.append(grid);byId('atlas').append(section);
  }
}
try{
  const response=await fetch('./report-data/report.json');if(!response.ok)throw Error('报告数据尚未生成');const data=await response.json();
  if(data.schema!=='xor-render-comparison-report/1'||data.cases.length!==7)throw Error('报告合同不完整');
  byId('report-state').textContent=`${data.date} · Web ${data.web.rows.length}个原始轮次，App ${data.app.rows.length}个合格轮次。范围仅为本页7组比较。`;
  for(const platform of ['web','app']){byId(platform+'-hardware').textContent=data[platform].hardware;byId(platform+'-scope').textContent=data[platform].scope;
    byId(platform+'-table').append(table(data[platform].rows,platform==='app'));}
  byId('web-extra').append(node('h3','720p复测'),table(data.web.focused),node('h3','1080p九灯'),table(data.web.high_resolution));
  byId('app-rejected').textContent=`另有${data.app.rejected.length}个环境拒收轮次，原因见结构化报告；没有计入通过成绩。`;
  screenshots(data);for(const value of data.findings)byId('findings-list').append(node('li',value));
  for(const value of data.conditions)byId('conditions').append(node('li',value));
  byId('optimization-state').textContent=data.optimization.status==='verified'?'以下优化已用相同输入复测。':
    data.optimization.status==='no_verified_gain'?'优化候选已实测，未显示稳定收益，已撤回；性能问题继续开放。':'当前为优化前诊断基线；尚未以代码改动宣称性能问题已解决。';
  for(const value of data.optimization.items)byId('optimization-details').append(node('p',value));
}catch(error){byId('report-error').textContent=String(error);}
