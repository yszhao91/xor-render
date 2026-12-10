import {isBench,isPost,benchDefaults,benchOptions,showBenchPanel,installBenchControls} from './bench.mjs';
import {attachPerformance} from './performance.mjs';
import {attachNavigation} from './navigation.mjs';
import {isInstances,isBoard,knownScene,boardCamera,showMaterialPanel} from './material_panel.mjs';
import { fields, valuesFrom, callSnippet, qualityPreset, exampleQuality } from './controls.mjs';
import { initializeStudio, loadSourcePreset, applySource, activeSource, showDiagnostics } from './studio.mjs';
import { loadPreparedModel, showModelReport } from './model_asset.mjs';
import { syncViewport, observeViewport } from './viewport.mjs';
import { loadShowcase, describeExample } from './showcase.mjs';
import { renderReady } from './render_ready.mjs';
import { runPsoExperiment } from './pso_experiment.mjs';

const byId = id => document.getElementById(id);
const canvas = byId('scene'), status = byId('status'), form = byId('controls');
const settings = byId('settings'), redraw = byId('draw'), style = byId('display-style');
const preset = byId('scene-preset');
const initialQuery = new URLSearchParams(location.search);
let aa = initialQuery.get('aa') ?? 'sampled-fxaa', example, catalogueReady = false;
let renderer, binding, studio = false, busy = false, attempts = 0, submitted = 0, frames = 0;
let modelReport, continuousFrame;
let lastContinuousDiagnostics=0;
const performanceSession=attachPerformance({frame:()=>draw('continuous'),onError:error=>{
  console.error('Xor continuous render',error);canvas.dataset.result='failed';
  status.dataset.state='error';status.textContent=String(error);
}});
let pendingViewport = false, pendingNavigation = false, committed;

function output(field) {
  const value = Number(byId(field.id).value);
  byId(`${field.id}-value`).textContent = `${value.toLocaleString('zh-CN', {maximumFractionDigits: 2})}${field.unit ? ` ${field.unit}` : ''}`;
}
function controls() {
  let group, current;
  for (const field of fields) {
    if (current !== field.group) {
      group = document.createElement('fieldset'); group.className = 'group';
      const legend = document.createElement('legend'); legend.textContent = current = field.group;
      group.append(legend); byId('parameter-groups').append(group);
      if(field.id==='sun-lux')group.dataset.light='sun';
      if (field.id.startsWith('cube-') || field.id.startsWith('sphere-')) group.dataset.material = 'lab';
    }
    const row = document.createElement('div'); row.className = 'control';
    const label = document.createElement('label'); label.htmlFor = field.id; label.textContent = field.label;
    const value = document.createElement('output'); value.id = `${field.id}-value`; value.htmlFor = field.id; label.append(value);
    const input = document.createElement('input');
    Object.assign(input, {id: field.id, type: 'range', min: field.min, max: field.max, step: field.step, value: field.value});
    input.setAttribute('aria-label', `${field.group} ${field.label}${field.unit ? `（${field.unit}）` : ''}`);
    row.append(label, input); group.append(row); output(field);
    input.addEventListener('input', () => { output(field); edited(); });
  }
}
function edited() {
  if (busy) return;
  status.textContent = '参数已修改；应用后更新画面。当前画面仍是上次成功提交结果。';
  status.dataset.state = 'edited';
}
function setBusy(value) {
  busy = value; byId('bench-settings').disabled=value; settings.disabled = value; redraw.disabled = value;
  byId('apply-xsl').disabled = value || preset.value !== 'lab';
  byId('xsl-source').disabled = value || preset.value !== 'lab';
  byId('run-pso').disabled = value; byId('comparison-enabled').disabled = value;
  form.setAttribute('aria-busy', String(value));
}
function defaults() {
  const camera = preset.value === 'model' ? {yaw:35,pitch:15,distance:3.8} : isBench(preset.value) ? {yaw:35,pitch:22,distance:8} : isInstances(preset.value) ? {yaw:35,pitch:40,distance:preset.value==='instances-64'?18:65} : isBoard(preset.value) ? boardCamera(preset.value) : {};
  for (const field of fields) { byId(field.id).value = example?.parameters?.[field.id] ?? camera[field.id] ?? field.value; output(field); }
  benchDefaults(preset.value);
  byId('comparison-enabled').checked = true;
  style.value = example?.style ?? 'shaded';
  byId('helper-grid').checked = example?.helpers?.[0] ?? false;
  byId('helper-axes').checked = example?.helpers?.[1] ?? false;
}
function panels() {
  const model = preset.value === 'model';
  byId('bench-panel').hidden=!isBench(preset.value);
  for(const group of document.querySelectorAll('[data-light="sun"]'))group.hidden=isBench(preset.value)&&preset.value!=='lighting-directional';
  byId('model-panel').hidden = !model; byId('xsl-panel').hidden = preset.value !== 'lab';
  byId('material-panel').hidden = !isBoard(preset.value)&&!isInstances(preset.value);
  for (const group of document.querySelectorAll('[data-material="lab"]')) group.hidden = preset.value !== 'lab';
}
async function draw(operation = 'parameters') {
  if(operation==='continuous'){
    if(busy||continuousFrame||!renderer||!committed||status.dataset.state==='error')return false;
    continuousFrame=(async()=>{
      await renderer.render(canvas.width,canvas.height);frames++;
      if(performance.now()-lastContinuousDiagnostics>=250){
        showDiagnostics(renderer,frames);lastContinuousDiagnostics=performance.now();
      }
    })();
    try{await continuousFrame;return true;}finally{continuousFrame=undefined;}
  }
  // 用户操作等当前帧释放WASM借用，不丢应用/切场景请求，也不重入同一Renderer。
  if(continuousFrame){try{await continuousFrame;}catch{return;}}
  if(!['navigation'].includes(operation))performanceSession.reset();
  if (operation === 'navigation' && busy) {pendingNavigation = true; return;}
  if (operation === 'viewport' && busy) {pendingViewport = true; return;}
  // 单一任务持有 WASM &mut scene；异步结束后才恢复控件，不重入Renderer。
  if (busy) return;
  setBusy(true); status.dataset.state = 'busy';
  status.textContent = renderer ? '正在准备并提交…' : '正在初始化 WebGPU、HDR 与 XSL…';
  let sourceRejected = false;
  try {
    if (!catalogueReady) {
      example = await loadShowcase();
      if (initialQuery.has('example')) preset.value = example.scene;
      aa = exampleQuality(example,initialQuery);
      defaults(); panels(); catalogueReady = true;
    }
    if (!knownScene(preset.value)) throw new Error('未知展示场景');
    if (!navigator.gpu) throw new Error('浏览器没有 WebGPU，请使用支持它的浏览器及 HTTPS 或 localhost。');
    if (!binding) {
      const candidate = await import(`./pkg/web_scene.js?attempt=${++attempts}`);
      await candidate.default(); binding = candidate;
    }
    const quality = qualityPreset(aa);
    if (!renderer) renderer = await binding.create_scene_with_aa(canvas, quality.fxaa, false, quality.sampled);
    byId('capabilities').textContent = renderer.capabilities();
    if (!studio) {
      await initializeStudio(renderer);
      if (example?.shader && example.shader !== 'studio.xsl') await loadSourcePreset(renderer, example.shader);
      studio = true;
    }
    if (['model','material-normal'].includes(preset.value) && !modelReport) {
      modelReport = await loadPreparedModel(renderer, text => {status.textContent = text;});
      showModelReport(modelReport);
    }
    renderer.select_scene(preset.value);
    if (operation === 'source') {
      try { applySource(renderer); }
      catch (error) { sourceRejected = true; throw error; }
    }
    const values = operation === 'viewport' && committed ? committed.values : valuesFrom(id => byId(id).value);
    if(operation==='navigation' && committed) { for(let i=3;i<values.length;i++)values[i]=committed.values[i]; }
    const mode = ['viewport','navigation'].includes(operation) && committed ? committed.mode : style.value;
    if (operation !== 'viewport' || !committed) renderer.configure(values, mode);
    const helpers = ['viewport','navigation'].includes(operation) && committed ? committed.helpers
      : [byId('helper-grid').checked, byId('helper-axes').checked];
    if(isBoard(preset.value)) renderer.set_material_comparison(byId('comparison-enabled').checked);
    const bench=['viewport','navigation'].includes(operation)&&committed?committed.bench:benchOptions(preset.value);
    if(isBench(preset.value))renderer.configure_lighting(new Float32Array(bench.light.values),bench.light.enabled,bench.light.shadows);
    renderer.configure_post(new Float32Array(bench.post.values),bench.post.operator,bench.post.enabled);
    renderer.set_helpers(...helpers);
    syncViewport(canvas, renderer.max_texture_dimension_2d());
    const start = performance.now();
    // HDR卷积可以跨实际帧完成。逻辑操作数与实际GPU提交帧数分别显示。
    const render = () => {
      let started=performance.now();
      return renderReady(renderer, canvas, data => {
        showDiagnostics(renderer, ++frames, data);
        if(data.studio_ready)performanceSession.observeFrame(performance.now()-started);
        started=performance.now();
      });
    };
    if (operation === 'pso' && preset.value !== 'lab') throw new Error('PSO表面程序实验需要lab场景');
    const diagnostics = operation === 'pso'
      ? await runPsoExperiment(renderer, values, mode, activeSource(), render) : await render();
    const elapsed = performance.now() - start;
    showMaterialPanel(renderer,preset.value);showBenchPanel(renderer,preset.value);
    byId('call-code').textContent = callSnippet(values, mode, activeSource(), preset.value, helpers, aa, byId('comparison-enabled').checked,isBench(preset.value)?bench:null);
    byId('scene-description').textContent = preset.value === 'model'
      ? `ToyCar · 原GLB材质/纹理 · ${modelReport.receipt.model.triangles.toLocaleString('zh-CN')}三角`
      : isBench(preset.value) ? (isPost(preset.value)?'HDR后处理实验':'独立灯光实验') : isInstances(preset.value) ? '共享网格 · 64 / 1024实例' : isBoard(preset.value) ? byId('example-title').textContent : 'XSL · 程序立方体与球体';
    byId('pipeline-trace').textContent = preset.value === 'model'
      ? '原ModelImporter离线载荷 → 原资产/作者材质 → 按需PSO → HDR / IBL → GPU呈现'
      : isBench(preset.value) ? '原Light / PBR → HDR → Bloom / Tone / FXAA → GPU呈现' : isInstances(preset.value) ? '唯一网格 / 共享材质 → 原实例表 / 可见性 → 原绘制 / HDR / IBL → GPU呈现' : isBoard(preset.value) ? '同尺度对照网格 → 原材质/纹理 → 原BSDF / PSO → HDR / IBL → GPU呈现' : 'Python XSL → Naga / IR → 材质资产 → 按需PSO → HDR / IBL → GPU呈现';
    byId('environment-caption').textContent=isBench(preset.value)?'隔离光源 · HDR环境关闭':'Poly Haven Studio Small 09';
    byId('tone-caption').textContent=bench.post.operator==='aces'?'ACES':'Reinhard';
    canvas.dataset.scene = preset.value;
    byId('camera-center-description').textContent = preset.value === 'model' ? '相机看向[0,0,0] m。' : isBoard(preset.value) ? `相机看向测试场中心[0,${preset.value==='material-matrix'?4.175:2.25},0] m。` : '相机看向[0,0.5,0] m。';
    const query = new URLSearchParams(location.search); query.set('scene', preset.value);
    if (!example) query.delete('example');
    history.replaceState(null, '', `?${query}`);
    canvas.dataset.result = 'submitted'; canvas.dataset.submitted = String(++submitted);
    committed = {values, mode, helpers,bench};
    byId('viewport-quality').textContent = `${canvas.width} × ${canvas.height}物理像素 · ${quality.label}`;
    byId('sampling-cost').textContent=quality.sampled
      ? '完整逐样本模式：覆盖4个样本时，每个样本执行完整材质和多灯着色，成本明显高于标准MSAA。用于纹理与高光的高质量对照。'
      : '标准MSAA：几何覆盖仍为4×，表面按像素着色；光源、材质、阴影和后处理保持原场景。细小纹理/高光的抗锯齿质量与完整逐样本模式不同。';
    status.dataset.state = 'submitted';
    status.textContent = `操作 ${submitted} 已提交并呈现 · 累计 ${frames} 个真实帧 · 本次调用 ${elapsed.toFixed(1)} ms（CPU墙钟，非GPU帧时/FPS）。`;
    if (operation === 'viewport') status.textContent += ' 仅更新视口；未应用的面板编辑仍需点击应用。';
    if (operation === 'navigation') status.textContent += ' 仅更新相机；未应用的面板编辑仍需点击应用。';
  } catch (error) {
    if (!sourceRejected) performanceSession.pause();
    if (!sourceRejected) console.error('Xor WebGPU demo', error);
    if (!sourceRejected) canvas.dataset.result = 'failed';
    status.dataset.state = sourceRejected ? 'rejected' : 'error';
    status.textContent = sourceRejected
      ? `XSL候选未通过，已保留上次有效程序与画面。\n${String(error)}`
      : `${String(error)}\n本次未成功提交；旧画面不代表本次输入。修正后可重试。`;
  } finally {
    setBusy(false);
    if (pendingNavigation) {pendingNavigation=false;requestAnimationFrame(()=>void draw('navigation'));}
    else if (pendingViewport) {pendingViewport = false; requestAnimationFrame(() => void draw('viewport'));}
  }
}
controls();
installBenchControls(edited,()=>void draw('bench'));
preset.value = new URLSearchParams(location.search).get('scene') ?? 'model';
defaults(); panels();
form.addEventListener('submit', event => { event.preventDefault(); void draw(); });
form.addEventListener('reset', event => {
  event.preventDefault(); if (busy) return;
  defaults(); void draw();
});
preset.addEventListener('change', () => {if (busy) return; example = undefined; describeExample(); defaults(); panels(); void draw();});
style.addEventListener('change', edited);
for (const id of ['helper-grid', 'helper-axes']) byId(id).addEventListener('change', edited);
byId('xsl-source').addEventListener('input', () => {
  status.dataset.state = 'edited'; status.textContent = 'XSL源码已修改；点击编译并应用。参数重置不覆盖你的源码。';
});
byId('comparison-enabled').addEventListener('change',()=>void draw());
byId('apply-xsl').addEventListener('click', () => void draw('source'));
byId('run-pso').addEventListener('click', () => void draw('pso'));
redraw.addEventListener('click', () => void draw());
const releaseNavigation=attachNavigation(canvas,{
  limits:Object.fromEntries(fields.slice(0,3).map(f=>[f.id,{min:f.min,max:f.max}])),
  read:()=>Object.fromEntries(['yaw','pitch','distance'].map(id=>[id,Number(byId(id).value)])),
  write:values=>{for(const id of ['yaw','pitch','distance']){byId(id).value=values[id];output(fields.find(f=>f.id===id));}},
  reset:()=>preset.value==='model'?{yaw:35,pitch:15,distance:3.8}:isBench(preset.value)?{yaw:35,pitch:22,distance:8}:isInstances(preset.value)?{yaw:35,pitch:40,distance:preset.value==='instances-64'?18:65}:isBoard(preset.value)?boardCamera(preset.value):Object.fromEntries(fields.slice(0,3).map(f=>[f.id,f.value])),
  render:()=>void draw('navigation'),
});
window.addEventListener('pagehide',event=>{if(!event.persisted)releaseNavigation();});
await draw();
performanceSession.start();
window.addEventListener('pagehide',event=>{if(!event.persisted)performanceSession.dispose();});
observeViewport(canvas, () => {
  if (busy) {pendingViewport = true; return;}
  if (renderer && syncViewport(canvas, renderer.max_texture_dimension_2d())) void draw('viewport');
});
