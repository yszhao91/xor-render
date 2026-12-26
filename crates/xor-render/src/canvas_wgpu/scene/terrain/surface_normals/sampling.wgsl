// 同源fine normal不随GeoMip索引切换。RGBA32F通过texelLoad手动双线性，无filterable能力依赖。
@group(1) @binding(50) var terrain_fine_normals:texture_2d<f32>;
struct TerrainSurfaceTransform { normal:mat4x4<f32>, model:mat4x4<f32>, extent:vec4<f32> }
@group(1) @binding(51) var<uniform> terrain_surface_transform:TerrainSurfaceTransform;
// 一个片元只加载同一格的四个 RGBA32F 样本。RGB 在格内双线性插值，A 保持原三角划分。
// 只重建材质坐标，不更改光栅、深度、阴影和照明使用的真实几何位置。
struct AgTerrainFrame { position:vec3<f32>, base:vec3<f32>, fine:bool }
fn ag_terrain_frame(uv:vec2<f32>,position:vec3<f32>,base:vec3<f32>)->AgTerrainFrame {
    let dimensions=textureDimensions(terrain_fine_normals);
    if any(dimensions<=vec2<u32>(1u)) {return AgTerrainFrame(position,base,false);}
    let bounded=clamp(uv,vec2<f32>(0.0),vec2<f32>(1.0));
    let point=bounded*vec2<f32>(dimensions-vec2<u32>(1u));
    // 最大边界由最后一格的右/下端点表示，f=1，避免读到下一个图块。
    let lo=min(vec2<i32>(floor(point)),vec2<i32>(dimensions)-vec2<i32>(2));
    let hi=lo+vec2<i32>(1);let f=point-vec2<f32>(lo);
    let a=textureLoad(terrain_fine_normals,lo,0);
    let b=textureLoad(terrain_fine_normals,vec2<i32>(hi.x,lo.y),0);
    let c=textureLoad(terrain_fine_normals,vec2<i32>(lo.x,hi.y),0);
    let d=textureLoad(terrain_fine_normals,hi,0);
    let local=mix(mix(a.xyz,b.xyz,f.x),mix(c.xyz,d.xyz,f.x),f.y);
    let normal=normalize((terrain_surface_transform.normal*vec4<f32>(local,0.0)).xyz);
    let height=select(b.a*(1.0-f.y)+c.a*(1.0-f.x)+d.a*(f.x+f.y-1.0),
        a.a*(1.0-f.x-f.y)+b.a*f.x+c.a*f.y,f.x+f.y<=1.0);
    let xz=(bounded-vec2<f32>(0.5))*terrain_surface_transform.extent.xz;
    let world=(terrain_surface_transform.model*vec4<f32>(xz.x,height,xz.y,1.0)).xyz;
    return AgTerrainFrame(world,normal,true);
}
fn ag_terrain_surface_normal(frame:AgTerrainFrame,original:vec3<f32>,front:bool)->vec3<f32> {
    return select(original,select(-frame.base,frame.base,front),frame.fine);
}
