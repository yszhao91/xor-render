// 当前帧每view独立HZB；textureLoad无Sampler，不引入第九Storage。
struct OcclusionQueryParams { vp: mat4x4<f32>, rect: vec4<f32>, extent: vec4<u32> }
@group(1) @binding(0) var occlusion_hzb: texture_2d<f32>;
@group(1) @binding(1) var<uniform> occlusion_query: OcclusionQueryParams;

fn occ_projection_error(row: vec4<f32>, absolute_corner: vec4<f32>, point_error: f32) -> f32 {
    return 0.000001668933 * dot(abs(row), absolute_corner) + point_error * dot(abs(row.xyz),vec3<f32>(1.0));
}

fn occlusion_visible(bound: Bounds) -> bool {
    // 未证明边界/形变、巨大投影或非法盒一律保留。
    if !visibility_bound_valid(bound) || !(bound.extent.w > 0.0 && bound.extent.w < 1e20) { return true; }
    var lower = vec3<f32>(1e30);
    var upper = vec3<f32>(-1e30);
    let rows = transpose(occlusion_query.vp);
    for (var i = 0u; i < 8u; i += 1u) {
        let sign = vec3<f32>(select(-1.0,1.0,(i&1u)!=0u),select(-1.0,1.0,(i&2u)!=0u),select(-1.0,1.0,(i&4u)!=0u));
        let corner = vec4<f32>(bound.center.xyz + sign*bound.extent.xyz,1.0);
        let clip = occlusion_query.vp * corner;
        // gamma14覆盖点积7操作、界自身的舍入及center±extent的舍入。
        let point_error = bound.extent.w + 0.000001668933 * max(max(abs(corner.x),abs(corner.y)),abs(corner.z));
        // 投影固定四轴；按常量分量组装误差，避免FXC为间接写向量而展开整个角点循环。
        let absolute_corner = abs(corner);
        let error = vec4<f32>(
            occ_projection_error(rows[0],absolute_corner,point_error),
            occ_projection_error(rows[1],absolute_corner,point_error),
            occ_projection_error(rows[2],absolute_corner,point_error),
            occ_projection_error(rows[3],absolute_corner,point_error));
        let lo = clip-error;
        let hi = clip+error;
        // ReverseZ近面w-z，远面z。任意触面/负w或投影不确定都不查询。
        if !occ_finite(lo) || !occ_finite(hi) || lo.w <= 0.0000000001 || lo.z <= 0.0 || hi.z >= lo.w { return true; }
        let x = occ_ratio(lo.x,hi.x,lo.w,hi.w);
        let y = occ_ratio(lo.y,hi.y,lo.w,hi.w);
        let z = occ_ratio(lo.z,hi.z,lo.w,hi.w);
        lower = min(lower,vec3<f32>(x.x,y.x,z.x));
        upper = max(upper,vec3<f32>(x.y,y.y,z.y));
    }
    if any(lower.xy <= vec2<f32>(-1.0)) || any(upper.xy >= vec2<f32>(1.0)) { return true; }
    // Raster像素覆盖闭包：整像素cell包含样本位置/边缘量化，不把clamp越界当可见性证明。
    let r = occlusion_query.rect;
    let lo_pixel = floor(r.xy + vec2<f32>(lower.x*0.5+0.5,0.5-upper.y*0.5)*r.zw)-vec2<f32>(1.0);
    let hi_pixel = ceil(r.xy + vec2<f32>(upper.x*0.5+0.5,0.5-lower.y*0.5)*r.zw)+vec2<f32>(1.0);
    if any(lo_pixel < r.xy) || any(hi_pixel >= r.xy+r.zw) { return true; }
    var first = vec2<u32>(lo_pixel);
    var last = vec2<u32>(hi_pixel);
    var level = 0u;
    // NPOT floor链以真实父映射选级；末3child归末parent，不用归一UV猜地址。
    loop {
        if all(last-first <= vec2<u32>(1u)) || level+1u >= occlusion_query.extent.z { break; }
        level += 1u;
        let size = textureDimensions(occlusion_hzb,i32(level));
        first = min(first/2u,size-vec2<u32>(1u));
        last = min(last/2u,size-vec2<u32>(1u));
    }
    var farthest = 1.0;
    for (var y=first.y; y<=last.y; y+=1u) {
        for (var x=first.x; x<=last.x; x+=1u) {
            let d=textureLoad(occlusion_hzb,vec2<i32>(i32(x),i32(y)),i32(level)).r;
            if !(d>0.0 && d<=1.0) { return true; }
            farthest = min(farthest,d);
        }
    }
    // 有限f32深度插值域保留16ULP误差带；等深/接触及空覆盖始终保留。
    // 这是当前Native Depth32约定的有界实现，完整跨驱动Raster证明仍需独立证据。
    let nearest = occ_up(upper.z + 16.0*0.00000011920928955078125);
    return !(nearest < occ_down(farthest));
}
