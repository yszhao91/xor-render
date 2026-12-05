import { fields, valuesFrom, callSnippet } from './controls.mjs';
import { initializeStudio, applySource, activeSource, showDiagnostics } from './studio.mjs';

const byId = id => document.getElementById(id);
const canvas = byId('scene'), status = byId('status'), form = byId('controls');
const settings = byId('settings'), redraw = byId('draw'), style = byId('display-style');
let renderer, binding, studio = false, busy = false, attempts = 0, submitted = 0, frames = 0;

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
  busy = value; settings.disabled = value; redraw.disabled = value;
  byId('apply-xsl').disabled = value; byId('xsl-source').disabled = value;
  form.setAttribute('aria-busy', String(value));
}
async function draw(operation = 'parameters') {
  // 单一任务持有 WASM &mut scene；异步结束后才恢复控件，不重入Renderer。
  if (busy) return;
  setBusy(true); status.dataset.state = 'busy';
  status.textContent = renderer ? '正在准备并提交…' : '正在初始化 WebGPU、HDR 与 XSL…';
  let sourceRejected = false;
  try {
    if (!navigator.gpu) throw new Error('浏览器没有 WebGPU，请使用支持它的浏览器及 HTTPS 或 localhost。');
    if (!binding) {
      const candidate = await import(`./pkg/web_scene.js?attempt=${++attempts}`);
      await candidate.default(); binding = candidate;
    }
    if (!renderer) renderer = await binding.create_scene(canvas);
    byId('capabilities').textContent = renderer.capabilities();
    if (!studio) { await initializeStudio(renderer); studio = true; }
    if (operation === 'source') {
      try { applySource(renderer); }
      catch (error) { sourceRejected = true; throw error; }
    }
    const values = valuesFrom(id => byId(id).value), mode = style.value;
    renderer.configure(values, mode);
    const start = performance.now();
    // HDR卷积可以跨实际帧完成。逻辑操作数与实际GPU提交帧数分别显示。
    let diagnostics;
    for (let warm = 0; warm < 64; warm++) {
      await renderer.render(canvas.width, canvas.height); frames++;
      diagnostics = showDiagnostics(renderer, frames);
      if (diagnostics.studio_ready) break;
      await new Promise(resolve => requestAnimationFrame(resolve));
    }
    if (!diagnostics.studio_ready) throw new Error('HDR/IBL 在64个实际提交帧内尚未就绪');
    const elapsed = performance.now() - start;
    byId('call-code').textContent = callSnippet(values, mode, activeSource());
    canvas.dataset.result = 'submitted'; canvas.dataset.submitted = String(++submitted);
    status.dataset.state = 'submitted';
    status.textContent = `操作 ${submitted} 已提交并呈现 · 累计 ${frames} 个真实帧 · 本次调用 ${elapsed.toFixed(1)} ms（CPU墙钟，非GPU帧时/FPS）。`;
  } catch (error) {
    if (!sourceRejected) console.error('Xor WebGPU demo', error);
    if (!sourceRejected) canvas.dataset.result = 'failed';
    status.dataset.state = sourceRejected ? 'rejected' : 'error';
    status.textContent = sourceRejected
      ? `XSL候选未通过，已保留上次有效程序与画面。\n${String(error)}`
      : `${String(error)}\n本次未成功提交；旧画面不代表本次输入。修正后可重试。`;
  } finally { setBusy(false); }
}
controls();
form.addEventListener('submit', event => { event.preventDefault(); void draw(); });
form.addEventListener('reset', event => {
  event.preventDefault(); if (busy) return;
  for (const field of fields) { byId(field.id).value = field.value; output(field); }
  style.value = 'shaded'; void draw();
});
style.addEventListener('change', edited);
byId('xsl-source').addEventListener('input', () => {
  status.dataset.state = 'edited'; status.textContent = 'XSL源码已修改；点击编译并应用。参数重置不覆盖你的源码。';
});
byId('apply-xsl').addEventListener('click', () => void draw('source'));
redraw.addEventListener('click', () => void draw());
await draw();
