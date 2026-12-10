// 目录只组织真实入口和作者输入，不实现另一份Renderer或相机数学。
import {knownScene} from './material_panel.mjs';
import {fields,qualityPreset,exampleQuality} from './controls.mjs';
export async function loadShowcase() {
  const response=await fetch(new URL('./catalog.json',import.meta.url));
  if(!response.ok)throw new Error(`示例目录HTTP ${response.status}`);
  const data=await response.json(),ids=new Set(),groups=new Set(data.groups.map(g=>g.id));
  if(data.schema!=='xor-render-examples/1'||groups.size!==data.groups.length)throw new Error('示例目录合同错误');
  const parameters=new Map(fields.map(f=>[f.id,f]));
  for(const example of data.examples){
    if(ids.has(example.id)||!groups.has(example.group)||!knownScene(example.scene))throw new Error('重复或未知示例/分组/场景');
    ids.add(example.id);
    if(example.shader&&!['studio.xsl','checker.xsl','normals.xsl'].includes(example.shader))throw new Error('未知示例源码');
    if(example.aa)qualityPreset(example.aa);
    if(example.default_aa)qualityPreset(example.default_aa);
    if(example.aa&&example.default_aa)throw new Error('固定AA对照不能同时声明默认模式');
    for(const [name,value] of Object.entries(example.parameters??{})){
      const field=parameters.get(name);
      if(!field||!Number.isFinite(value)||value<field.min||value>field.max)throw new Error(`示例参数不合法：${name}`);
    }
  }
  const query=new URLSearchParams(location.search);
  const id=query.get('example')??(query.get('scene')==='lab'?'xsl-stripes':['material-','instances-','lighting-','post-'].some(prefix=>query.get('scene')?.startsWith(prefix))?query.get('scene'):'pbr-model');
  const selected=data.examples.find(e=>e.id===id);
  if(!selected)throw new Error(`没有示例：${id}`);
  exampleQuality(selected,query);
  const navigation=document.getElementById('example-catalog');navigation.replaceChildren();
  for(const group of data.groups){
    const details=document.createElement('details');details.className='example-group';details.open=selected.group===group.id;
    const summary=document.createElement('summary');summary.textContent=group.title;details.append(summary);
    for(const example of data.examples.filter(e=>e.group===group.id)){
      const link=document.createElement('a'),url=new URL(location.href);
      url.search='';url.searchParams.set('example',example.id);url.searchParams.set('scene',example.scene);
      if(example.aa)url.searchParams.set('aa',example.aa);
      link.href=url;link.textContent=example.title;link.dataset.example=example.id;
      if(example.id===selected.id)link.setAttribute('aria-current','page');
      details.append(link);
    }
    navigation.append(details);
  }
  document.getElementById('example-count').textContent=`${data.groups.length}组 / ${data.examples.length}例`;
  describeExample(selected);
  return selected;
}
export function describeExample(example){
  document.getElementById('example-title').textContent=example?.title??'自由组合';
  document.getElementById('example-description').textContent=example?.description??'当前参数沿同一场景和编译链执行。选择左侧示例可打开独立、可分享的案例。';
  document.getElementById('example-api').textContent=example?.api??'当前调用见下方JavaScript接入代码';
  document.getElementById('pso-panel').hidden=example?.experiment!=='pso';
  if(!example)for(const link of document.querySelectorAll('[data-example]'))link.removeAttribute('aria-current');
}
