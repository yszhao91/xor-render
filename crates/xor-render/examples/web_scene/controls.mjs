// UI 元数据只描述输入；有限值/范围/模式的最终准入由 Rust SceneConfig 负责。
const degrees = radians => radians * 180 / Math.PI;
// 标签只描述生产配置；PBR/FXAA实现与设备能力检查仍在Rust。
export function qualityPreset(name = 'sampled-fxaa') {
  const modes = {
    coverage: {fxaa:false,sampled:false,label:'标准4×MSAA（无FXAA）'},
    fxaa: {fxaa:true,sampled:false,label:'标准4×MSAA + FXAA'},
    'sampled-fxaa': {fxaa:true,sampled:true,label:'高质量4×完整逐样本着色 + FXAA'},
  };
  if (!Object.hasOwn(modes,name)) throw new Error('aa只能为coverage、fxaa或sampled-fxaa');
  return modes[name];
}
// URL显式选择优先；固定AA对照不能换模式。场景默认值与完整逐样本模式不是同一成本。
export function exampleQuality(example, query = new URLSearchParams()) {
  const requested=query.get('aa');
  if(example.aa&&requested!==null&&requested!==example.aa)throw new Error('example与aa参数冲突');
  const name=requested??example.aa??example.default_aa??'sampled-fxaa';
  qualityPreset(name);return name;
}
export const fields = [
  {id: 'yaw', group: '轨道相机', label: '方位角', unit: '°', min: -180, max: 180, step: 'any', value: degrees(Math.atan2(4, 6))},
  {id: 'pitch', group: '轨道相机', label: '俯仰角', unit: '°', min: 5, max: 85, step: 'any', value: degrees(Math.atan2(2.5, Math.hypot(4, 6)))},
  {id: 'distance', group: '轨道相机', label: '距离', unit: 'm', min: 0.2, max: 80, step: 'any', value: Math.hypot(4, 2.5, 6)},
  {id: 'cube-roughness', group: '立方体 · PBR', label: '粗糙度', unit: '', min: 0, max: 1, step: 0.01, value: 0.25},
  {id: 'cube-metallic', group: '立方体 · PBR', label: '金属度', unit: '', min: 0, max: 1, step: 0.01, value: 0.7},
  {id: 'sphere-roughness', group: '球体 · PBR', label: '粗糙度', unit: '', min: 0, max: 1, step: 0.01, value: 0.65},
  {id: 'sphere-metallic', group: '球体 · PBR', label: '金属度', unit: '', min: 0, max: 1, step: 0.01, value: 0},
  {id: 'sun-lux', group: '太阳 · 方向光', label: '照度', unit: 'lx', min: 0, max: 120000, step: 100, value: 1500},
  {id: 'sun-azimuth', group: '太阳 · 方向光', label: '方位角', unit: '°', min: -180, max: 180, step: 'any', value: degrees(Math.atan2(0.45, 0.48))},
  {id: 'sun-elevation', group: '太阳 · 方向光', label: '高度角', unit: '°', min: 5, max: 90, step: 'any', value: degrees(Math.atan2(0.75, Math.hypot(0.45, 0.48)))},
];

export function valuesFrom(read) {
  // 不把缺失/空白输入偷偷转为零；Rust 仍再次检查 NaN、范围与数量。
  return new Float32Array(fields.map(field => {
    const text = read(field.id);
    if (typeof text !== 'string' || text.trim() === '' || !Number.isFinite(Number(text))) {
      throw new Error(`${field.label} 必须为有限数值`);
    }
    return Number(text);
  }));
}

export function callSnippet(values, style, xsl, preset = 'lab', helpers = [false, false], aa = 'sampled-fxaa', comparison = true, bench = null) {
  const quality = qualityPreset(aa);
  const board = preset.startsWith('material-') || preset.startsWith('instances-') || !!bench, needsModel = preset === 'model' || preset === 'material-normal';
  const modelImport = needsModel ? "import { loadPreparedModel } from './model_asset.mjs';\n" : '';
  const source = needsModel ? 'await loadPreparedModel(scene); // 校验/传输解压后交原模型Owner，保作者材质'
    : board ? '// 材质测试场直接消费原材质/BSDF，无XSL覆盖。' : `scene.apply_xsl(${JSON.stringify(xsl)}); // 此次成功提交的源码，非未应用的编辑文本`;
  return `import init, { create_scene_with_aa } from './pkg/web_scene.js';
import { syncViewport } from './viewport.mjs';
${modelImport}await init();
const canvas = document.querySelector('canvas');
if (!(canvas instanceof HTMLCanvasElement)) throw new Error('需要一个Canvas宿主');
// 示例宿主明确CSS布局；避免没有样式时修改附件反过来放大Canvas的CSS尺寸。
canvas.style.width = 'min(100%, 960px)'; canvas.style.height = 'auto'; canvas.style.aspectRatio = '16/9';
const scene = await create_scene_with_aa(canvas, ${quality.fxaa}, false, ${quality.sampled});
// 初始化一次：Fetch只取原字节，HDR解码/IBL与XSL编译仍归原Rust Owner。
const response = await fetch('./assets/studio_small_09_1k.hdr');
if (!response.ok) throw new Error('HDR HTTP ' + response.status);
scene.load_environment(new Uint8Array(await response.arrayBuffer()));
${source}
scene.select_scene(${JSON.stringify(preset)});
// yaw°, pitch°, distance(m), cube roughness/metallic,
// sphere roughness/metallic, sun lux/azimuth°/elevation°
scene.configure(new Float32Array(${JSON.stringify(Array.from(values))}), ${JSON.stringify(style)});
${preset.startsWith('material-') ? `scene.set_material_comparison(${!!comparison});` : ''}
${bench ? `scene.configure_lighting(new Float32Array(${JSON.stringify(bench.light.values)}),${bench.light.enabled},${bench.light.shadows});
scene.configure_post(new Float32Array(${JSON.stringify(bench.post.values)}),${JSON.stringify(bench.post.operator)},${bench.post.enabled});` : ''}
scene.set_helpers(${helpers.map(Boolean).join(', ')});
syncViewport(canvas, scene.max_texture_dimension_2d());
console.log(scene.capabilities());
for (let warm = 0; warm < 64; warm++) {
  await scene.render(canvas.width, canvas.height); // 物理像素；串行复用同一设备和Renderer
  if (JSON.parse(scene.diagnostics()).studio_ready) break;
  // 提交不等于GPU完成。让出真实动画帧，使完成回调和原上传槽退休得以推进。
  await new Promise(resolve => requestAnimationFrame(resolve));
}
const diagnostics = JSON.parse(scene.diagnostics());
if (!diagnostics.studio_ready) throw new Error('HDR/IBL尚未就绪');
console.log(diagnostics); // 读取真实Ready和PSO计数`;
}
