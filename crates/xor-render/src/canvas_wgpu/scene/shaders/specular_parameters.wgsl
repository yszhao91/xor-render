// KHR静态作者参数；两贴图族只替换统一采样函数，不复制另一个BRDF。
struct SpecularSurface { f0:vec3<f32>, f90:vec3<f32>, enabled:bool, }
// raw作者与贴图恰好合成一次；程序只覆盖这里的有效值，不能再回乘原贴图。
struct SpecularValues { factor:f32, color:vec3<f32>, ior:f32, enabled:bool, }
fn material_specular_values(material:MaterialParams, factor_sample:f32, color_sample:vec3<f32>)->SpecularValues {
    return SpecularValues(material.specular.w*clamp(factor_sample,0.0,1.0),
        material.specular.xyz*clamp(color_sample,vec3<f32>(0.0),vec3<f32>(1.0)),
        material.optics.x,material.optics.y>0.5);
}
fn specular_surface(values:SpecularValues)->SpecularSurface {
    let weight=values.factor;
    let color=values.color;
    let ior=values.ior;
    // 最大有限IOR无需先求平方商；默认明确.04，IOR0按规范方向无关1。
    var reflectance=1.0;
    if ior != 0.0 {
        let ratio=1.0-2.0/(ior+1.0);
        reflectance=ratio*ratio;
        if ior==1.5 {reflectance=0.04;}
    }
    let f0=min(reflectance*color,vec3<f32>(1.0))*weight;
    var f90=vec3<f32>(weight);
    if ior==0.0 {f90=f0;}
    return SpecularSurface(f0,f90,values.enabled);
}
fn material_specular_samples(material:MaterialParams, factor_sample:f32, color_sample:vec3<f32>)->SpecularSurface {
    return specular_surface(material_specular_values(material,factor_sample,color_sample));
}
fn material_specular(material:MaterialParams)->SpecularSurface {
    return material_specular_samples(material,1.0,vec3<f32>(1.0));
}
fn dielectric_specular_fresnel(surface:SpecularSurface,cos_theta:f32)->vec3<f32> {
    return surface.f0+(surface.f90-surface.f0)*pow(clamp(1.0-abs(cos_theta),0.0,1.0),5.0);
}
fn largest_specular(value:vec3<f32>)->f32{return max(max(value.x,value.y),value.z);}
