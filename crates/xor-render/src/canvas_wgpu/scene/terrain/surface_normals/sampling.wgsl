// 同源fine normal不随GeoMip索引切换。RGBA32F通过texelLoad手动双线性，无filterable能力依赖。
@group(1) @binding(50) var terrain_fine_normals:texture_2d<f32>;
struct TerrainSurfaceTransform { normal:mat4x4<f32>, model:mat4x4<f32>, extent:vec4<f32> }
@group(1) @binding(51) var<uniform> terrain_surface_transform:TerrainSurfaceTransform;
fn ag_terrain_base_normal(uv:vec2<f32>,fallback:vec3<f32>)->vec3<f32> {
    let dimensions=textureDimensions(terrain_fine_normals);
    if any(dimensions<=vec2<u32>(1u)) {return fallback;}
    let point=clamp(uv,vec2<f32>(0.0),vec2<f32>(1.0))*vec2<f32>(dimensions-vec2<u32>(1u));
    let lo=vec2<i32>(floor(point));let hi=min(lo+vec2<i32>(1),vec2<i32>(dimensions)-vec2<i32>(1));
    let f=fract(point);
    let a=textureLoad(terrain_fine_normals,lo,0).xyz;
    let b=textureLoad(terrain_fine_normals,vec2<i32>(hi.x,lo.y),0).xyz;
    let c=textureLoad(terrain_fine_normals,vec2<i32>(lo.x,hi.y),0).xyz;
    let d=textureLoad(terrain_fine_normals,hi,0).xyz;
    let local=mix(mix(a,b,f.x),mix(c,d,f.x),f.y);
    return normalize((terrain_surface_transform.normal*vec4<f32>(local,0.0)).xyz);
}
fn ag_terrain_surface_normal(uv:vec2<f32>,original:vec3<f32>,front:bool)->vec3<f32> {
    if any(textureDimensions(terrain_fine_normals)<=vec2<u32>(1u)) {return original;}
    let normal=ag_terrain_base_normal(uv,original);
    return select(-normal,normal,front);
}

// 只重建材质坐标，不更改Raster/Depth/Shadow/lighting的真实几何位置。
fn ag_terrain_material_position(uv:vec2<f32>,fallback:vec3<f32>)->vec3<f32> {
    let dimensions=textureDimensions(terrain_fine_normals);
    if any(dimensions<=vec2<u32>(1u)) {return fallback;}
    let bounded=clamp(uv,vec2<f32>(0.0),vec2<f32>(1.0));
    let point=bounded*vec2<f32>(dimensions-vec2<u32>(1u));
    let lo=min(vec2<i32>(floor(point)),vec2<i32>(dimensions)-vec2<i32>(2));
    let hi=lo+vec2<i32>(1);let f=point-vec2<f32>(lo);
    let a=textureLoad(terrain_fine_normals,lo,0).a;
    let b=textureLoad(terrain_fine_normals,vec2<i32>(hi.x,lo.y),0).a;
    let c=textureLoad(terrain_fine_normals,vec2<i32>(lo.x,hi.y),0).a;
    let d=textureLoad(terrain_fine_normals,hi,0).a;
    // 原fine grid [a,c,b]/[b,c,d]，对角线为f.x+f.y=1，不能双线性抹平。
    let height=select(b*(1.0-f.y)+c*(1.0-f.x)+d*(f.x+f.y-1.0),
        a*(1.0-f.x-f.y)+b*f.x+c*f.y,f.x+f.y<=1.0);
    let xz=(bounded-vec2<f32>(0.5))*terrain_surface_transform.extent.xz;
    return (terrain_surface_transform.model*vec4<f32>(xz.x,height,xz.y,1.0)).xyz;
}
