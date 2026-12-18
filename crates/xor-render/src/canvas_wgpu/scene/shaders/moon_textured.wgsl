// 月盘两个正式Cook角色；采样器Clamp、三线性；UV导数在任何非一致分支之前取得。
@group(1) @binding(0) var moon_color:texture_2d<f32>;
@group(1) @binding(1) var moon_phase_normal:texture_2d<f32>;
@group(1) @binding(2) var moon_sampler:sampler;
var<private> moon_dx:vec3f;
var<private> moon_dy:vec3f;

fn moon_radiance(tangent:vec3f,moon:vec3f,face:vec3f,to_sun:vec3f,day:f32)->vec4f {
    // 将天顶处的东/北基连续旋转到月盘，天顶不退化。只对地平线上月亮调用。
    let k=1.0/(1.0+moon.y);
    let right=vec3f(1.0-moon.x*moon.x*k,-moon.x,-moon.x*moon.z*k);
    let up=vec3f(-moon.x*moon.z*k,-moon.z,1.0-moon.z*moon.z*k);
    let uv=vec2f(0.5)+0.5*vec2f(dot(tangent,right),-dot(tangent,up));
    let inverse_diameter=0.5/0.00452;
    let dx=inverse_diameter*vec2f(dot(moon_dx,right),-dot(moon_dx,up));
    let dy=inverse_diameter*vec2f(dot(moon_dy,right),-dot(moon_dy,up));
    let albedo=textureSampleGrad(moon_color,moon_sampler,uv,dx,dy);
    let packed=textureSampleGrad(moon_phase_normal,moon_sampler,uv,dx,dy);
    // 实际源中心B≈5，左侧R≈238、上侧G≈237；保持完整负Z并在正确方向重建。
    let data=packed.rgb*2.0-vec3f(1);
    let world=-right*data.x+up*data.y+moon*data.z;
    let n=select(face,world*inverseSqrt(max(dot(world,world),1e-8)),dot(world,world)>1e-5);
    return vec4f(albedo.rgb*(0.018*(1.0-day)+max(dot(n,to_sun),0.0)),albedo.a);
}
fn moon_gradients(ray:vec3f) {
    moon_dx=dpdx(ray);
    moon_dy=dpdy(ray);
}

@fragment
fn fs_textured_sky(input:SkyOutput)->@location(0) vec4f {
    let ray=sky_world_direction(input);
    moon_gradients(ray);
    if (scene.depth_grid.w&7u)!=0u {return vec4f(0,0,0,1);}
    return preview_sky(input);
}
