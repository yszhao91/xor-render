import {isBench} from './bench.mjs';
// 材质测试场的标尺/实际作者输入投影，不实现着色或材料求值。
export const isInstances = scene => ['instances-64','instances-1024'].includes(scene);
export const isBoard = scene => scene.startsWith('material-');
export const knownScene = scene => isBench(scene) || isInstances(scene) || ['model','lab','material-matrix','material-normal','material-coat','material-transmission'].includes(scene);
export function boardCamera(scene) {
  return {yaw:0,pitch:8,distance:scene==='material-matrix'?13:9};
}
export function showMaterialPanel(renderer,scene) {
  const panel=document.getElementById('material-panel');panel.hidden=!isBoard(scene)&&!isInstances(scene);
  if(panel.hidden)return;
  const data=JSON.parse(renderer.material_report());
  if(isInstances(scene)){
    document.getElementById('comparison-toggle').hidden=true;
    document.getElementById('material-scale').textContent=data.instances+'个1m方块，中心间距'+data.spacing_m+'m，占地'+data.width_m+' × '+data.width_m+'m。';
    document.getElementById('material-note').textContent='同一网格、同一PBR材质、独立对象身份；拖动或缩放观察。这里是作者数据，实际GPU绘制见生产诊断；HISM收益仍需另验。';
    document.getElementById('material-values').replaceChildren();
    document.getElementById('material-receipt').textContent=JSON.stringify(data,null,2);
    return;
  }
  document.getElementById('comparison-toggle').hidden=scene==='material-matrix';
  document.getElementById('material-scale').textContent=scene==='material-matrix'
    ? '36个球：半径0.5m，中心间距1.35m。横向粗糙度0→1，纵向金属度0→1（从上至下）。'
    : `同一96×64细分球，半径${data.sphere_radius_m}m。上排基准，下排被比较材质；三列保持各自粗糙度。`;
  document.getElementById('material-note').textContent=scene==='material-normal'
    ? '法线图来自ToyCar原法线槽，保留原mip、UV和采样合同；基准强度0，下排0.5 / 1 / 2。'
    : scene==='material-transmission'
    ? '同一背景几何、Alpha=1、IOR=1.5；对照光学透射0 / 1。当前是薄表面透射，不代表完整玻璃体积与焦散。'
    : scene==='material-coat'?'同一基底，涂层因子0 / 1；涂层粗糙度0.08，三列基底粗糙度0.15 / 0.45 / 0.8。'
    : '固定颜色与照明，比较金属度和粗糙度共同变化；默认不套XSL程序。';
  const target=document.getElementById('material-values');target.replaceChildren();
  for(const material of data.materials){
    const cell=document.createElement('div');cell.textContent=material.label;target.append(cell);
  }
  target.style.gridTemplateColumns=`repeat(${scene==='material-matrix'?6:3},minmax(0,1fr))`;
  document.getElementById('material-receipt').textContent=JSON.stringify(data,null,2);
}
