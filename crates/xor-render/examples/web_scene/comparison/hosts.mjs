// 外部宿主只装配已有Owner；没有第二套Xor渲染器或几何算法。
import {loadPreparedModel} from '../model_asset.mjs';
import {createThree} from './three.mjs';
let binding;
export async function wasm(){
  if(!binding)binding=(async()=>{const module=await import('../pkg/web_scene.js');await module.default();return module;})();
  return binding;
}
export async function createHost(engine,canvas,fixture,directory,progress){
  if(engine==='three')return createThree(canvas,fixture,directory,canvas.width,canvas.height);
  if(engine!=='xor')throw Error('未知比较引擎');
  const module=await wasm(),scene=await module.create_comparison_scene(canvas,fixture.quality.shadows);
  try{
    if(fixture.case==='material-normal')await loadPreparedModel(scene,progress);
    scene.configure(new Float32Array(fixture.inputs),'shaded');scene.select_scene(fixture.case);
    scene.set_environment_enabled(false);
    scene.configure_post(new Float32Array([0,1,.5,0]),'aces',false);
    if(!fixture.case.startsWith('material-')&&!fixture.case.startsWith('instances-'))
      scene.configure_lighting(new Float32Array([4000,6,30]),true,fixture.quality.shadows);
    return {draw:()=>scene.render(canvas.width,canvas.height),resize:()=>{},maxDimension:scene.max_texture_dimension_2d(),
      setCamera:()=>{},setState:state=>{scene.configure(new Float32Array(state.inputs),'shaded');
        scene.configure_post(new Float32Array([state.exposure,1,.5,0]),'aces',false);},
      idle:()=>scene.wait_for_idle(),dispose:()=>scene.free(),detail:()=>JSON.parse(scene.diagnostics())};
  }catch(error){scene.free();throw error;}
}
