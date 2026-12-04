// UI 元数据只描述输入；有限值/范围/模式的最终准入由 Rust SceneConfig 负责。
const degrees = radians => radians * 180 / Math.PI;
export const fields = [
  {id: 'yaw', group: '轨道相机', label: '方位角', unit: '°', min: -180, max: 180, step: 'any', value: degrees(Math.atan2(4, 6))},
  {id: 'pitch', group: '轨道相机', label: '俯仰角', unit: '°', min: 5, max: 85, step: 'any', value: degrees(Math.atan2(2.5, Math.hypot(4, 6)))},
  {id: 'distance', group: '轨道相机', label: '距离', unit: 'm', min: 3, max: 20, step: 'any', value: Math.hypot(4, 2.5, 6)},
  {id: 'cube-roughness', group: '蓝色立方体 · PBR', label: '粗糙度', unit: '', min: 0, max: 1, step: 0.01, value: 0.25},
  {id: 'cube-metallic', group: '蓝色立方体 · PBR', label: '金属度', unit: '', min: 0, max: 1, step: 0.01, value: 0.7},
  {id: 'sphere-roughness', group: '橙色球体 · PBR', label: '粗糙度', unit: '', min: 0, max: 1, step: 0.01, value: 0.65},
  {id: 'sphere-metallic', group: '橙色球体 · PBR', label: '金属度', unit: '', min: 0, max: 1, step: 0.01, value: 0},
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

export function callSnippet(values, style) {
  return `import init, { create_scene } from './pkg/web_scene.js';
await init();
const scene = await create_scene(document.querySelector('canvas'));
// yaw°, pitch°, distance(m), cube roughness/metallic,
// sphere roughness/metallic, sun lux/azimuth°/elevation°
scene.configure(new Float32Array(${JSON.stringify(Array.from(values))}), ${JSON.stringify(style)});
console.log(scene.capabilities());
await scene.render(960, 540); // 等待本帧结束再更新、绘制下一帧`;
}
