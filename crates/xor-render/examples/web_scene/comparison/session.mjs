// 单一在途帧；切引擎先停止、等待已提交工作，再释放旧资源。
import {createFrameLoop} from '../performance.mjs';
import {physicalViewport} from '../viewport.mjs';
import {fixtureFor} from './assets.mjs';
import {createHost,wasm} from './hosts.mjs';
export class ComparisonSession{
  constructor(canvas,events){
    this.canvas=canvas;this.events=events;this.frame=0;this.raw=[];this.measuring=false;
    this.width=1280;this.height=720;canvas.width=this.width;canvas.height=this.height;
    this.loop=createFrameLoop({frame:()=>this.draw(),report:events.metrics,onError:error=>{this.error=error;events.error(error);}});
    this.visibility=()=>this.loop.reset();document.addEventListener('visibilitychange',this.visibility);
  }
  dispose(){document.removeEventListener('visibilitychange',this.visibility);this.loop.dispose();}
  async stop(){this.loop.setRunning(false);if(this.inflight)await this.inflight;if(this.host)await this.host.idle();}
  async release(){await this.stop();this.host?.dispose();this.host=null;}
  async select(id,engine='xor'){
    await this.release();Object.assign(this,await fixtureFor(id));this.id=id;this.reset();
    await this.engine(engine);
  }
  reset(){this.state={inputs:[...this.fixture.inputs],exposure:0};this.dirty=true;}
  async engine(engine){
    await this.release();this.activeEngine=engine;this.frame=0;
    this.error=null;
    this.host=await createHost(engine,this.canvas,this.fixture,this.directory,this.events.progress);
    this.dirty=true;this.events.engine(engine);this.loop.setRunning(true);
  }
  async inspect(){if(this.inflight)await this.inflight;return this.host?.detail();}
  async resize(mode){
    await this.stop();
    if(mode==='native'){
      const bounds=this.canvas.getBoundingClientRect();
      const size=physicalViewport(bounds.width,bounds.height,devicePixelRatio,this.host?.maxDimension??8192);
      if(!size)return;this.width=size.width;this.height=size.height;
    }else{[this.width,this.height]=mode==='1080p'?[1920,1080]:[1280,720];}
    if(this.canvas.width!==this.width||this.canvas.height!==this.height){
      this.canvas.width=this.width;this.canvas.height=this.height;this.host?.resize(this.width,this.height);
    }
    this.dirty=true;this.loop.setRunning(true);
  }
  update(values){Object.assign(this.state,values);this.dirty=true;this.loop.reset();}
  draw(){
    if(!this.host)return false;
    const task=(async()=>{
      if(this.dirty){
        const module=await wasm(),target=this.fixture.camera.target[1];
        const camera=JSON.parse(module.comparison_camera(new Float32Array(this.state.inputs),this.width,this.height,target));
        this.host.setState?.(this.state);this.host.setCamera(camera);this.host.setExposure?.(this.state.exposure);
        this.dirty=false;
      }
      window.__comparisonFrame=(window.__comparisonFrame??0)+1;
      const start=performance.now();await this.host.draw();const end=performance.now();this.frame++;
      if(this.measuring)this.raw.push({completed_ms:end,host_ms:end-start});return true;
    })();
    this.inflight=task;return task.finally(()=>{if(this.inflight===task)this.inflight=null;});
  }
}
