// 只做HTTP/传输解压；模型协议、材质、mip与GPU准备仍归原Rust Owner。
const directory = new URL('./assets/model/', import.meta.url);
const sha = async bytes => [...new Uint8Array(await crypto.subtle.digest('SHA-256', bytes))]
  .map(value => value.toString(16).padStart(2, '0')).join('');

async function fetchBytes(name, limit, expected) {
  const response = await fetch(new URL(name, directory));
  if (!response.ok || !response.body) throw new Error(`模型资源HTTP ${response.status}: ${name}`);
  const reader = response.body.getReader(), parts = []; let length = 0;
  const result = expected === undefined ? null : new Uint8Array(expected);
  try {
    while (true) {
      const {done, value} = await reader.read(); if (done) break;
      if (length + value.length > limit || result && length + value.length > result.length)
        throw new Error(`模型传输超过声明/宿主额度: ${name}`);
      if (result) result.set(value, length); else parts.push(value);
      length += value.length;
    }
  } catch (error) { await reader.cancel(); throw error; }
  if (result) {
    if (length !== result.length) throw new Error(`模型资源截断: ${name}`);
    return result;
  }
  const merged = new Uint8Array(length); let offset = 0;
  for (const part of parts) { merged.set(part, offset); offset += part.length; }
  return merged;
}

export async function loadPreparedModel(scene, progress = () => {}) {
  const limit = JSON.parse(scene.diagnostics()).model.input_limit_bytes;
  const bytes = await fetchBytes('manifest.json', 4 * 1024 * 1024);
  const manifest = JSON.parse(new TextDecoder().decode(bytes));
  if (manifest.schema !== 'xor-model-preview-payload/1' || manifest.transport.codec !== 'gzip'
      || !Number.isSafeInteger(manifest.payload_bytes) || manifest.payload_bytes <= 0 || manifest.payload_bytes > limit
      || !Number.isSafeInteger(manifest.transport.bytes) || manifest.transport.bytes <= 0 || manifest.transport.bytes > limit)
    throw new Error('模型清单与原WASM输入合同不一致');
  progress('正在下载同源准备载荷…'); const start = performance.now();
  const compressed = await fetchBytes('ToyCar.payload.gz', limit, manifest.transport.bytes);
  if (await sha(compressed) !== manifest.transport.sha256) throw new Error('模型压缩载荷摘要不符');
  if (typeof DecompressionStream === 'undefined') throw new Error('当前浏览器缺少gzip传输解压能力');
  // 按已校验长度一次分配；不先无界解压再检查，也不保留第二份完整解压副本。
  const output = new Uint8Array(manifest.payload_bytes);
  const reader = new Blob([compressed]).stream().pipeThrough(new DecompressionStream('gzip')).getReader();
  let offset = 0;
  try {
    while (true) {
      const {done, value} = await reader.read(); if (done) break;
      if (offset + value.length > output.length) throw new Error('模型解压超过原声明额度');
      output.set(value, offset); offset += value.length;
    }
  } catch (error) { await reader.cancel(); throw error; }
  if (offset !== output.length || await sha(output) !== manifest.payload_sha256)
    throw new Error('模型解压长度/摘要不符');
  const transportMs = performance.now() - start;
  progress('正在由原Owner校验并冷映射模型、作者材质和mip…');
  const decodeStart = performance.now();
  const receipt = JSON.parse(scene.load_model(output));
  if (receipt.digest !== manifest.payload_sha256) throw new Error('模型Owner收据不是本次载荷');
  return {manifest, receipt, transport_wall_ms: transportMs, decode_map_wall_ms: performance.now() - decodeStart};
}

export function showModelReport(report) {
  document.getElementById('model-receipt').textContent = JSON.stringify(report, null, 2);
  const target = document.getElementById('model-materials'); target.replaceChildren();
  for (const material of report.receipt.model.materials) {
    const row = document.createElement('li'), name = document.createElement('strong');
    name.textContent = material.label;
    const details = document.createElement('span');
    const features = [['clearcoat','涂层'],['sheen','织物光泽'],['transmission','透射'],['specular','镜面']]
      .filter(([key]) => material.surface[key]).map(([,label]) => label);
    details.textContent = `${features.join(' / ') || 'PBR'} · 金属 ${material.surface.metallic} · 粗糙 ${material.surface.roughness}`;
    row.append(name, details); target.append(row);
  }
}
