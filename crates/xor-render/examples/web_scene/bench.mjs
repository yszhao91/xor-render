// 示例输入和原Owner收据；不在JS计算光照、后处理或相机位姿。
export const benchScenes=['lighting-directional','lighting-point','lighting-spot','lighting-point-shadow','lighting-spot-shadow','lighting-mixed','post-bloom','post-tonemap','post-exposure'];
export const isBench=scene=>benchScenes.includes(scene);
export const isPost=scene=>scene.startsWith('post-')&&isBench(scene);
const byId=id=>document.getElementById(id);
const fieldIds=['light-power','light-range','light-cone','post-exposure','post-threshold','post-knee','post-intensity'];
export function benchDefaults(scene){
  for(const [id,value] of Object.entries({'light-power':4000,'light-range':6,'light-cone':30,
    'post-exposure':0,'post-threshold':1,'post-knee':0.5,'post-intensity':0.6}))byId(id).value=value;
  for(const id of ['light-enabled','light-shadows','post-enabled'])byId(id).checked=true;
  byId('post-operator').value='aces';
  for(const id of fieldIds)byId(id+'-value').textContent=byId(id).value;
  byId('light-controls').hidden=!isBench(scene)||isPost(scene);
  byId('local-light-controls').hidden=scene==='lighting-directional';
  byId('spot-control').hidden=!scene.includes('spot');
  byId('shadow-control').hidden=!scene.endsWith('-shadow');
  byId('post-controls').hidden=!isPost(scene);
}
function values(ids){return ids.map(id=>{const text=byId(id).value;if(!text.trim()||!Number.isFinite(Number(text)))throw Error('参数必须有限：'+id);return Number(text);});}
export function benchOptions(scene){
  return {light:{values:values(['light-power','light-range','light-cone']),enabled:byId('light-enabled').checked,shadows:byId('light-shadows').checked},
    post:isPost(scene)?{values:values(['post-exposure','post-threshold','post-knee','post-intensity']),operator:byId('post-operator').value,enabled:byId('post-enabled').checked}
    :{values:[0,1,0.5,0.1],operator:'aces',enabled:true}};
}
export function showBenchPanel(renderer,scene){
  byId('bench-panel').hidden=!isBench(scene);if(!isBench(scene))return;
  byId('bench-receipt').textContent=JSON.stringify(JSON.parse(renderer.lighting_report()),null,2);
}
export function installBenchControls(edited,apply){
  for(const id of fieldIds)byId(id).addEventListener('input',()=>{byId(id+'-value').textContent=byId(id).value;edited();});
  for(const id of ['light-enabled','light-shadows','post-enabled','post-operator'])byId(id).addEventListener('change',edited);
  byId('apply-bench').addEventListener('click',apply);
}
