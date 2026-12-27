// 10..13 携带连续遮蔽，14..15 携带连续金属度，16..17 携带连续薄片透射。
if response.w>=10.0 {
    let kind=u32(response.w)-10u;
    metallic=select(f32((kind>>1u)&1u),color.w,kind>=4u);
    thin=f32(kind&1u);
    if kind>=6u {
        metallic=thin;
        thin=color.w;
    }
    occlusion=select(color.w*ao,ao,kind>=4u);
    weather_wetness=0.0;
    visibility=shadow_visibility(hit.xyz,response.xyz,normalize(-scene.directional_direction.xyz));
} else
