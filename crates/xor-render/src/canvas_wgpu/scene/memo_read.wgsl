let memo_pixel=vec2<i32>(input.position.xy);
let tag=textureLoad(memo_tag,memo_pixel,0);
// 无附件时绑定 R8 AO，其 z 恒为零。合法标签从 1 开始，不用 epsilon 混合遮挡边界。
if input.material_slot<16777216u && tag.z==f32(input.material_slot+1u) && tag.y==input.position.z && (tag.w>0.0)==front {
    let a=textureLoad(memo_albedo,memo_pixel,0);
    let b=textureLoad(memo_normal,memo_pixel,0);
    author_result.base=a.rgb;
    author_result.metallic=a.w;
    author_result.normal=b.xyz;
    author_result.roughness=b.w;
    author_result.occlusion=tag.x;
    author_result.connected=u32(abs(tag.w))-1u;
} else {
