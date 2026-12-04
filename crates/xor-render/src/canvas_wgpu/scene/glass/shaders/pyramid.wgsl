// 从已量化的上一层按真实面积过滤；NPOT边缘不丢texel，也不越view取样。
@group(0) @binding(0) var source:texture_2d<f32>;
@fragment fn fs_main(@builtin(position) position:vec4<f32>)->@location(0) vec4<f32>{
    let size=textureDimensions(source);let next=max(size/2u,vec2(1u));
    let lo=floor(position.xy)*vec2<f32>(size)/vec2<f32>(next);
    let hi=(floor(position.xy)+vec2(1.0))*vec2<f32>(size)/vec2<f32>(next);
    var total=vec4(0.0);var weight=0.0;
    for(var y=i32(floor(lo.y));y<i32(ceil(hi.y));y++){
        for(var x=i32(floor(lo.x));x<i32(ceil(hi.x));x++){
            let area=max(0.0,min(hi.x,f32(x+1))-max(lo.x,f32(x)))*max(0.0,min(hi.y,f32(y+1))-max(lo.y,f32(y)));
            total+=textureLoad(source,vec2(x,y),0)*area;weight+=area;
        }
    }
    return total/weight;
}
