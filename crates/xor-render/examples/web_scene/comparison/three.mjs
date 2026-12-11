// 只映射同源作者数组；实际着色、剔除、阴影与实例化由原three.js WebGPU实现。
import * as T from 'three/webgpu';
import {readMip} from './assets.mjs';

export async function createThree(canvas, fixture, directory, width, height) {
  const scene=new T.Scene(), p=fixture.camera.projection.Perspective;
  const camera=new T.PerspectiveCamera(p.vertical_fov_degrees,width/height,p.near,p.far);
  camera.position.fromArray(fixture.camera.position);camera.up.fromArray(fixture.camera.up);
  camera.lookAt(...fixture.camera.target);
  const renderer=new T.WebGPURenderer({canvas,antialias:true,samples:4,alpha:false,reversedDepthBuffer:true});
  renderer.setPixelRatio(1);renderer.setSize(width,height,false);renderer.toneMapping=T.ACESFilmicToneMapping;
  renderer.setClearColor(new T.Color(...fixture.clear_color.slice(0,3)),1);await renderer.init();
  if(!renderer.backend.isWebGPUBackend)throw Error('拒绝three.js WebGL回退');
  renderer.shadowMap.enabled=fixture.quality.shadows;renderer.shadowMap.type=T.PCFShadowMap;
  const meshes=new Map(),textures=new Map(),materials=new Map();
  for(const [key,mesh] of Object.entries(fixture.meshes)) {
    const geometry=new T.BufferGeometry();
    for(const [target,source,size] of [['position','positions',3],['normal','normals',3],['uv','uv',2],['tangent','tangents',4]])
      geometry.setAttribute(target,new T.Float32BufferAttribute(mesh[source].flat(),size));
    geometry.setIndex(mesh.indices);meshes.set(key,geometry);
  }
  for(const source of fixture.textures) {
    const mips=[];
    for(const mip of source.mips) {
      const data=await readMip(directory+'/'+mip.file,mip);
      mips.push({data,width:mip.width,height:mip.height});
    }
    const texture=new T.DataTexture(mips[0].data,mips[0].width,mips[0].height,T.RGBAFormat,T.UnsignedByteType);
    texture.colorSpace=source.srgb?T.SRGBColorSpace:T.NoColorSpace;texture.mipmaps=mips;
    texture.generateMipmaps=false;texture.flipY=false;texture.wrapS=T.RepeatWrapping;texture.wrapT=T.RepeatWrapping;
    texture.minFilter=T.LinearMipmapLinearFilter;texture.magFilter=T.LinearFilter;texture.anisotropy=1;
    texture.needsUpdate=true;textures.set(source.key,texture);
  }
  function material(key,surface,slots) {
    if(materials.has(key))return materials.get(key);
    if(surface.alpha_mode!=='OPAQUE'||surface.unlit)throw Error('当前同源基线只签收不透明Lit材料');
    const value=new T.MeshStandardNodeMaterial({color:new T.Color(...surface.base_color.slice(0,3)),
      metalness:surface.metallic,roughness:surface.roughness,
      emissive:new T.Color(...surface.emissive_color),emissiveIntensity:surface.emissive_strength,
      normalMap:slots.normal?textures.get(slots.normal):null,
      normalScale:new T.Vector2(surface.normal_scale,surface.normal_scale),
      side:surface.double_sided?T.DoubleSide:T.FrontSide});
    materials.set(key,value);return value;
  }
  for(const source of fixture.materials)material(source.key,source.surface,source.textures);
  const groups=new Map();
  for(const source of fixture.scene.objects) {
    const key=source.mesh_asset??source.shape,geometry=meshes.get(key);if(!geometry)throw Error('缺同源网格'+key);
    const slot=source.material.slots[0];
    const mat=slot?materials.get(slot):material('inline:'+source.id,source.material.inline_surface,source.material.inline_textures);
    if(!mat)throw Error('缺同源材质');
    const transform=new T.Object3D();transform.position.fromArray(source.position);transform.scale.fromArray(source.scale);
    if(source.rotation_degrees.some(v=>v!==0))throw Error('当前fixture旋转合同须显式扩展');
    transform.updateMatrix();
    if(fixture.case.startsWith('instances-')) {
      const groupKey=key+'|'+slot;let group=groups.get(groupKey);
      if(!group){group={geometry,mat,transforms:[],cast:source.cast_shadows};groups.set(groupKey,group);}
      group.transforms.push(transform.matrix.clone());
    }else {
      const mesh=new T.Mesh(geometry,mat);mesh.position.copy(transform.position);mesh.scale.copy(transform.scale);
      mesh.castShadow=source.cast_shadows;mesh.receiveShadow=true;scene.add(mesh);
    }
  }
  for(const group of groups.values()) {
    const mesh=new T.InstancedMesh(group.geometry,group.mat,group.transforms.length);
    group.transforms.forEach((matrix,i)=>mesh.setMatrixAt(i,matrix));mesh.instanceMatrix.needsUpdate=true;
    mesh.computeBoundingSphere();mesh.castShadow=group.cast;mesh.receiveShadow=true;scene.add(mesh);
  }
  for(const source of fixture.scene.lights.filter(light=>light.enabled)) {
    const color=new T.Color(...source.color);let light;
    if(source.kind==='Directional') {
      // Xor的方向照明以10,000 lx标尺进入原BRDF；局部灯沿另一个1,000标尺。
      light=new T.DirectionalLight(color,source.intensity/10000);
      light.position.set(...source.direction.map(v=>-v));light.target.position.set(0,0,0);
    }else if(source.kind==='Point')light=new T.PointLight(color,source.intensity/1000,source.range,2);
    else if(source.kind==='Spot') {
      const angle=T.MathUtils.degToRad(source.spot_outer_angle_degrees);
      const inner=Math.acos(Math.min(1,Math.cos(angle)+0.08));
      light=new T.SpotLight(color,source.intensity/1000,source.range,angle,1-inner/angle,2);
      light.target.position.set(...source.position.map((v,i)=>v+source.direction[i]));
    }else throw Error('未知灯类型');
    if(source.kind!=='Directional')light.position.fromArray(source.position);
    light.castShadow=Boolean(source.local_shadow?.enabled&&fixture.quality.shadows);
    if(light.castShadow){light.shadow.mapSize.set(512,512);light.shadow.camera.near=.05;light.shadow.camera.far=source.range;}
    scene.add(light);if(light.target)scene.add(light.target);
  }
  await renderer.compileAsync(scene,camera);
  const device=renderer.backend.device;
  if(!device?.queue)throw Error('three.js r187 WebGPU设备合同不符');
  return {draw:()=>renderer.render(scene,camera),
    maxDimension:device.limits.maxTextureDimension2D,
    resize:(w,h)=>{renderer.setSize(w,h,false);},
    setCamera:next=>{camera.position.fromArray(next.position);camera.up.fromArray(next.up);camera.lookAt(...next.target);
      camera.aspect=canvas.width/canvas.height;camera.updateProjectionMatrix();},
    setExposure:ev=>{renderer.toneMappingExposure=2**ev;},
    idle:()=>device.queue.onSubmittedWorkDone(),
    dispose:()=>{for(const value of meshes.values())value.dispose();for(const value of materials.values())value.dispose();
      for(const value of textures.values())value.dispose();renderer.dispose();},
    detail:()=>({version:T.REVISION,backend:renderer.backend.constructor.name,
    info:renderer.info,camera:{position:camera.position.toArray(),target:fixture.camera.target,projection:camera.projectionMatrix.toArray()},
    materials:materials.size,textures:[...textures.values()].map(t=>({width:t.image.width,height:t.image.height,mips:t.mipmaps.length})),
    differences:['three.js原BRDF/衰减/ACES/阴影过滤与Xor不同；为同输入能力成本对照，非像素等价画质认证']})};
}
