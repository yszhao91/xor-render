// 屏幕附件在本帧先写后读。零标签包括未生成、透射、扩展材质和不满足无损编码的像素。
    let memo_pixel=vec2<i32>(input.position.xy);
    let tag=textureLoad(memo_tag,memo_pixel,0);
    let key=bitcast<u32>(tag.z);
    let draw_id=input.interaction_lighting.x>>3u;
    let same_depth=tag.y==input.position.z;
    let memo_hit=tag.z!=0.0 && same_depth && draw_id==(((key&0x7fffffffu)-0x00800000u)>>6u)
        && (tag.z>0.0)==front && debug_view_mode()==0u && material.flags.w != -2.0;
    var sampled:vec4<f32>;
    var sampled_pbr=vec4<f32>(1.0);
    var normal:vec3<f32>;
    var roughness:f32;
    var deposition:vec4<f32>;
    var coverage=1.0;
    let reads=material_reads();
    var resolved_base:vec3<f32>;
    var resolved_metal=0.0;
    if memo_hit {
        let a=textureLoad(memo_albedo,memo_pixel,0);
        let b=textureLoad(memo_normal,memo_pixel,0);
        let extra=vec3<f32>(a.w,tag.x,tag.w);
        resolved_base=a.rgb;
        normal=b.xyz;
        roughness=b.w;
        resolved_metal=memo_scalar(extra,key,1u,0.0);
        sampled_pbr.r=memo_scalar(extra,key,2u,1.0);
        sampled.a=memo_scalar(extra,key,4u,0.0);
        weather_wetness=memo_scalar(extra,key,8u,0.0);
        ground_exposure=memo_scalar(extra,key,16u,1.0);
        weather_sky_visibility=memo_scalar(extra,key,32u,1.0);
        weather_receiver=input.world_position;
    } else {
