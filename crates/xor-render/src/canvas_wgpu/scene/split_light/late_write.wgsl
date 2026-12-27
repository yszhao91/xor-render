// 仅已通过受光判定、无遮挡且干燥的表面可以省去湿度、两个暴露量。
// 三个响应中一个连续量原样存入 color.w。其余二元常量用整数标签精确恢复。
// 保持原三角形入射法线，PCF 在最终可见像素执行，原来的二元快路径已经返回。
if ground_exposure==1.0 && weather_sky_visibility==1.0 && weather_wetness==0.0 {
    let binary_thin=thin_direct_share==0.0 || thin_direct_share==1.0;
    let binary_metal=metallic==0.0 || metallic==1.0;
    if binary_thin && binary_metal {
        result.surface_color.w=occlusion;
        result.surface_response=vec4<f32>(incident_normal,10.0+2.0*metallic+thin_direct_share);
        return result;
    }
    if binary_thin && occlusion==1.0 {
        result.surface_color.w=metallic;
        result.surface_response=vec4<f32>(incident_normal,14.0+thin_direct_share);
        return result;
    }
    if binary_material {
        result.surface_color.w=thin_direct_share;
        result.surface_response=vec4<f32>(incident_normal,16.0+metallic);
        return result;
    }
}
