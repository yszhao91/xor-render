import { fields, valuesFrom, callSnippet } from './controls.mjs';

const byId = id => document.getElementById(id);
const canvas = byId('scene'), status = byId('status'), form = byId('controls');
const settings = byId('settings'), redraw = byId('draw'), style = byId('display-style');
let renderer, binding, busy = false, attempts = 0, submitted = 0;

function output(field) {
  const value = Number(byId(field.id).value);
  byId(`${field.id}-value`).textContent = `${value.toLocaleString('zh-CN', {maximumFractionDigits: 2})}${field.unit ? ` ${field.unit}` : ''}`;
}

function controls() {
  let group, current;
  for (const field of fields) {
    if (current !== field.group) {
      group = document.createElement('fieldset');
      group.className = 'group';
      const legend = document.createElement('legend');
      legend.textContent = current = field.group;
      group.append(legend);
      byId('parameter-groups').append(group);
    }
    const row = document.createElement('div');
    row.className = 'control';
    const label = document.createElement('label');
    label.htmlFor = field.id;
    label.textContent = field.label;
    const value = document.createElement('output');
    value.id = `${field.id}-value`;
    value.htmlFor = field.id;
    label.append(value);
    const input = document.createElement('input');
    Object.assign(input, {id: field.id, type: 'range', min: field.min, max: field.max, step: field.step, value: field.value});
    input.setAttribute('aria-label', `${field.group} ${field.label}${field.unit ? `（${field.unit}）` : ''}`);
    row.append(label, input);
    group.append(row);
    output(field);
    input.addEventListener('input', () => { output(field); edited(); });
  }
}

function edited() {
  if (busy) return;
  status.textContent = '参数已修改；点击“应用参数”更新画面。当前画面仍为上次提交结果。';
  status.dataset.state = 'edited';
}

function setBusy(value) {
  busy = value;
  settings.disabled = value;
  redraw.disabled = value;
  form.setAttribute('aria-busy', String(value));
}

async function draw() {
  // 一个任务持有 WASM &mut scene，完成全部 await 后才恢复控件；禁止渲染重入。
  if (busy) return;
  setBusy(true);
  status.dataset.state = 'busy';
  status.textContent = renderer ? '正在应用并提交这一帧…' : '正在初始化 WebGPU…';
  try {
    if (!navigator.gpu) throw new Error('浏览器没有 WebGPU。请使用支持 WebGPU 的浏览器，并通过 HTTPS 或 localhost 打开。');
    if (!binding) {
      const candidate = await import(`./pkg/web_scene.js?attempt=${++attempts}`);
      await candidate.default();
      binding = candidate;
    }
    if (!renderer) renderer = await binding.create_scene(canvas);
    byId('capabilities').textContent = renderer.capabilities();
    const values = valuesFrom(id => byId(id).value);
    const mode = style.value;
    renderer.configure(values, mode);
    const start = performance.now();
    await renderer.render(canvas.width, canvas.height);
    const elapsed = performance.now() - start;
    byId('call-code').textContent = callSnippet(values, mode);
    canvas.dataset.result = 'submitted';
    canvas.dataset.submitted = String(++submitted);
    status.dataset.state = 'submitted';
    status.textContent = `第 ${submitted} 帧已编码、提交并呈现 · ${elapsed.toFixed(1)} ms 调用耗时（包含异步准备，不是 GPU 帧时或 FPS）。`;
  } catch (error) {
    console.error('Xor WebGPU demo', error);
    canvas.dataset.result = 'failed';
    status.dataset.state = 'error';
    status.textContent = `${String(error)}\n本次未成功提交；若仍可见旧画面，它不代表本次参数。可修改参数或点击“重新绘制 / 重试”。`;
  } finally {
    setBusy(false);
  }
}

controls();
form.addEventListener('submit', event => { event.preventDefault(); void draw(); });
form.addEventListener('reset', event => {
  event.preventDefault();
  if (busy) return;
  for (const field of fields) { byId(field.id).value = field.value; output(field); }
  style.value = 'shaded';
  void draw();
});
style.addEventListener('change', edited);
redraw.addEventListener('click', () => void draw());
await draw();
