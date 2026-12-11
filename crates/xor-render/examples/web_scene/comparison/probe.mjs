// 同时用于两引擎的标准WebGPU查询；只旁观并附加计时，不替换Shader或修改采样质量。
export function installGpuProbe() {
  const data=window.__comparisonGpu={enabled:false,supported:false,frames:[],errors:[],modules:[],samplers:[],textures:[],pipelines:[],adapters:[],pending:0};
  const encoders=new WeakMap(),commands=new WeakMap(),metadata=new WeakMap();
  const deviceRequest=GPUAdapter.prototype.requestDevice,encoderCreate=GPUDevice.prototype.createCommandEncoder;
  const beginRender=GPUCommandEncoder.prototype.beginRenderPass,beginCompute=GPUCommandEncoder.prototype.beginComputePass;
  const finish=GPUCommandEncoder.prototype.finish,submit=GPUQueue.prototype.submit;
  const createModule=GPUDevice.prototype.createShaderModule,createSampler=GPUDevice.prototype.createSampler;
  const createTexture=GPUDevice.prototype.createTexture,createPipeline=GPUDevice.prototype.createRenderPipeline;
  GPUDevice.prototype.createTexture=function(descriptor){data.textures.push({label:descriptor.label,format:descriptor.format,size:descriptor.size,samples:descriptor.sampleCount??1,mips:descriptor.mipLevelCount??1});return createTexture.call(this,descriptor);};
  GPUDevice.prototype.createRenderPipeline=function(descriptor){data.pipelines.push({label:descriptor.label,samples:descriptor.multisample?.count??1,formats:descriptor.fragment?.targets?.map(t=>t?.format)});return createPipeline.call(this,descriptor);};
  GPUAdapter.prototype.requestDevice=function(descriptor){
    data.supported=this.features.has('timestamp-query');
    const info=this.info;
    data.adapters.push({vendor:info?.vendor,architecture:info?.architecture,device:info?.device,description:info?.description,
      isFallbackAdapter:info?.isFallbackAdapter??this.isFallbackAdapter??null});
    return deviceRequest.call(this,{...descriptor,requiredFeatures:[...new Set([...(descriptor?.requiredFeatures??[]),
      ...(data.supported?['timestamp-query']:[])])]});
  };
  GPUDevice.prototype.createShaderModule=function(descriptor){
    data.modules.push({label:descriptor.label,bytes:descriptor.code.length,
      sample_qualifiers:(descriptor.code.match(/@interpolate\([^)]*sample\)/g)??[]).length,f16_tokens:(descriptor.code.match(/\bf16\b/g)??[]).length});
    return createModule.call(this,descriptor);
  };
  GPUDevice.prototype.createSampler=function(descriptor){data.samplers.push(descriptor??{});return createSampler.call(this,descriptor);};
  GPUDevice.prototype.createCommandEncoder=function(descriptor){
    const encoder=encoderCreate.call(this,descriptor);metadata.set(encoder,{device:this,frame:window.__comparisonFrame});return encoder;
  };
  function begin(encoder,descriptor,original){
    if(descriptor.timestampWrites)return original.call(encoder,descriptor);
    const meta=metadata.get(encoder);
    if(meta&&data.enabled&&data.supported&&!encoders.has(encoder)&&meta.frame%15===0&&data.pending<12){
      const device=meta.device;
      const span={frame:meta.frame,labels:[],query:device.createQuerySet({type:'timestamp',count:128}),
        resolve:device.createBuffer({size:1024,usage:GPUBufferUsage.QUERY_RESOLVE|GPUBufferUsage.COPY_SRC}),
        read:device.createBuffer({size:1024,usage:GPUBufferUsage.COPY_DST|GPUBufferUsage.MAP_READ})};
      encoders.set(encoder,span);data.pending++;
    }
    const span=encoders.get(encoder);
    if(!span||descriptor.timestampWrites)return original.call(encoder,descriptor);
    if(span.labels.length>=64)throw Error('计时探针超过64个Pass预算');
    const index=span.labels.length*2;span.labels.push(descriptor.label??'unnamed');
    return original.call(encoder,{...descriptor,timestampWrites:{querySet:span.query,beginningOfPassWriteIndex:index,endOfPassWriteIndex:index+1}});
  }
  GPUCommandEncoder.prototype.beginRenderPass=function(descriptor){return begin(this,descriptor,beginRender);};
  GPUCommandEncoder.prototype.beginComputePass=function(descriptor){return begin(this,descriptor??{},beginCompute);};
  GPUCommandEncoder.prototype.finish=function(descriptor){
    const span=encoders.get(this);
    if(span){this.resolveQuerySet(span.query,0,span.labels.length*2,span.resolve,0);
      this.copyBufferToBuffer(span.resolve,0,span.read,0,span.labels.length*16);}
    const result=finish.call(this,descriptor);if(span)commands.set(result,span);return result;
  };
  GPUQueue.prototype.submit=function(values){
    const list=Array.from(values),result=submit.call(this,list);
    for(const command of list){const span=commands.get(command);if(!span)continue;commands.delete(command);
      span.read.mapAsync(GPUMapMode.READ).then(()=>{
        const ticks=new BigUint64Array(span.read.getMappedRange());
        const passes=span.labels.map((label,i)=>({label,begin_ns:Number(ticks[i*2]),end_ns:Number(ticks[i*2+1]),ms:Number(ticks[i*2+1]-ticks[i*2])/1e6}));
        data.frames.push({frame:span.frame,passes});span.read.unmap();
      }).catch(error=>data.errors.push(String(error))).finally(()=>{
        span.read.destroy();span.resolve.destroy();span.query.destroy();data.pending--;
      });
    }
    return result;
  };
}
