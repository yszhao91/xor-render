var result: SurfaceValues;
// 深度测试和写入与实际 ScreenSurface 完全同一片元，透明、未连接及扩展输出不能命中。
if (author_result.connected & ~55u)==0u && input.material_slot<16777216u && material.transmission.w<=0.5 {
    result.albedo_metal=vec4<f32>(author_result.base,author_result.metallic);
    result.direction_rough=vec4<f32>(author_result.normal,author_result.roughness);
    result.memo_key=vec4<f32>(author_result.occlusion,input.position.z,f32(input.material_slot+1u),select(-1.0,1.0,front)*f32(author_result.connected+1u));
}
