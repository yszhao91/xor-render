// 只组织示例输入与显示生产诊断；HDR解码、XSL编译和PSO都由原Rust Owner处理。
const byId = id => document.getElementById(id);
let authoredSource = '';
export const activeSource = () => authoredSource;

async function asset(path, binary = false) {
  const response = await fetch(new URL(path, import.meta.url));
  if (!response.ok) throw new Error(`示例资源加载失败 ${path}: HTTP ${response.status}`);
  return binary ? new Uint8Array(await response.arrayBuffer()) : response.text();
}

export async function initializeStudio(renderer) {
  const [hdr, source] = await Promise.all([
    asset('./assets/studio_small_09_1k.hdr', true), asset('./assets/studio.xsl'),
  ]);
  renderer.load_environment(hdr);
  byId('xsl-source').value = source;
  return applySource(renderer);
}

export async function loadSourcePreset(renderer, name) {
  byId('xsl-source').value = await asset(`./assets/${name}`);
  byId('source-label').textContent = `当前XSL（载入${name}）`;
  return applySource(renderer);
}

export function applySource(renderer) {
  const source = byId('xsl-source').value;
  const receipt = JSON.parse(renderer.apply_xsl(source));
  authoredSource = source; // 只记最近成功的IR输入收据，不把未应用的文本当当前程序。
  byId('program-receipt').textContent = JSON.stringify(receipt, null, 2);
  return receipt;
}

export function showDiagnostics(renderer, frames, data = JSON.parse(renderer.diagnostics())) {
  const pso = data.frame.scene_programs, env = data.frame.environment;
  byId('production-diagnostics').textContent = JSON.stringify(data, null, 2);
  byId('pso-retained').textContent = pso.recorded ? `${pso.prepared_pipelines} / ${pso.pipeline_limit}` : '未记录';
  byId('pso-created').textContent = pso.recorded ? String(pso.frame_created_pipelines) : '未记录';
  byId('pso-required').textContent = `${pso.required_visible_prepared_pipelines} / ${pso.required_direct_prepared_pipelines}`;
  byId('ibl-state').textContent = env.recorded ? (data.studio_ready ? 'HDR / IBL 已就绪' : '正在准备材质所需环境') : '未记录';
  byId('gpu-frames').textContent = String(frames);
  return data;
}
