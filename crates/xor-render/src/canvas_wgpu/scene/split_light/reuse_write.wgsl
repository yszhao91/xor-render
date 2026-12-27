let binary_thin=thin_direct_share==0.0 || thin_direct_share==1.0;
if binary_thin && ground_exposure==1.0 && weather_sky_visibility==1.0 {
    result.surface_response=vec4<f32>(shadow_weight,occlusion,weather_wetness,18.0+thin_direct_share);
} else if binary_thin && (metallic==0.0 || metallic==1.0)
          && (ground_exposure==1.0 || weather_sky_visibility==1.0) {
    let keep_ground=weather_sky_visibility==1.0;
    result.surface_color.w=select(weather_sky_visibility,ground_exposure,keep_ground);
    let tag=20.0+select(0.0,4.0,keep_ground)+metallic*2.0+thin_direct_share;
    result.surface_response=vec4<f32>(shadow_weight,occlusion,weather_wetness,tag);
} else {
    result.surface_response=vec4<f32>(shadow_weight,occlusion,weather_wetness,thin_direct_share);
}
