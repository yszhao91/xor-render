// 单次散射GGX/相关Smith与Lambert；perceptual roughness由调用方限制到[.04,1]。
const PI: f32 = 3.14159265359;

// 反射率与HDR辐射亮度不同：兼容作者颜色/实例tint后，有效PBR反射率须在[0,1]。
// 在实际消费者限制乘积，不能只校验单个材质因子而漏掉实例颜色；发光/unlit不走这里。
fn physical_reflectance(base: vec3<f32>) -> vec3<f32> {
    return clamp(base, vec3<f32>(0.0), vec3<f32>(1.0));
}

// 作者非负反射率先乘[0,1]纹理，零通道不进入溢出乘积。
// 两个正因子均>=1时结果已饱和，避免MAX作者值×选择Tint生成Inf。
fn reflectance_channel(tint: f32, author: f32, sampled: f32) -> f32 {
    let x = max(tint, 0.0);
    let y = max(author, 0.0) * clamp(sampled, 0.0, 1.0);
    if x >= 1.0 && y >= 1.0 { return 1.0; }
    return min(x * y, 1.0);
}

fn material_reflectance(tint: vec3<f32>, author: vec3<f32>, sampled: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        reflectance_channel(tint.x, author.x, sampled.x),
        reflectance_channel(tint.y, author.y, sampled.y),
        reflectance_channel(tint.z, author.z, sampled.z),
    );
}

// 先按最大分量缩放，避免有限方向在平方求长度时溢出或下溢。
fn unit_direction(value: vec3<f32>) -> vec3<f32> {
    let magnitude = max(max(abs(value.x), abs(value.y)), abs(value.z));
    if magnitude == 0.0 { return vec3<f32>(0.0); }
    return normalize(value / magnitude);
}

fn distribution_ggx(normal: vec3<f32>, half_vector: vec3<f32>, roughness: f32) -> f32 {
    let ndoth = dot(normal, half_vector);
    if ndoth < 0.0 { return 0.0; }
    let alpha = roughness * roughness;
    // Filament的cross恒等式避免1-NoH²消减；f32完整峰不夹到16F上限。
    let perpendicular = cross(normal, half_vector);
    let projected = alpha * clamp(ndoth, 0.0, 1.0);
    let ratio = alpha / (dot(perpendicular, perpendicular) + projected * projected);
    return ratio * ratio / PI;
}

fn visibility_ggx_correlated(ndotv: f32, ndotl: f32, roughness: f32) -> f32 {
    if ndotv <= 0.0 || ndotl <= 0.0 { return 0.0; }
    let alpha = roughness * roughness;
    let a2 = alpha * alpha;
    let v = sqrt(ndotv * ndotv * (1.0 - a2) + a2);
    let l = sqrt(ndotl * ndotl * (1.0 - a2) + a2);
    return 0.5 / (ndotl * v + ndotv * l);
}

// 直接计算V*NoL，分支内比值不大于1，避免掠射中先产生巨大的V再乘回NoL。
fn visibility_times_cosine(ndotv: f32, ndotl: f32, roughness: f32) -> f32 {
    let alpha = roughness * roughness;
    let a2 = alpha * alpha;
    let v = sqrt(ndotv * ndotv * (1.0 - a2) + a2);
    let l = sqrt(ndotl * ndotl * (1.0 - a2) + a2);
    // 调用方已排除零余弦。先选小/大比值，再选择权重，保留两侧原有乘加顺序。
    let ratio = min(ndotv,ndotl) / max(ndotv,ndotl);
    let front = ndotv >= ndotl;
    let lv = select(v,ratio * v,front);
    let vl = select(ratio * l,l,front);
    return select(0.5,0.5 * ratio,front) / (lv + vl);
}

fn fresnel_schlick(cos_theta: f32, f0: vec3<f32>) -> vec3<f32> {
    return f0 + (vec3<f32>(1.0) - f0) * pow(clamp(1.0 - cos_theta, 0.0, 1.0), 5.0);
}

// 仅方向光求值期间有效，默认零。保留原高光、环境、局部光及各种涂层的组合入口。
var<private> thin_direct_share:f32;
fn evaluate_light(base: vec3<f32>, normal: vec3<f32>, view: vec3<f32>, light: vec3<f32>,
    radiance: vec3<f32>, metallic: f32, roughness: f32, optics:SpecularSurface) -> vec3<f32> {
    let ndotl = clamp(dot(normal, light), 0.0, 1.0);
    let ndotv = clamp(dot(normal, view), 0.0, 1.0);
    // 无厚度漫透用入射侧的余弦，背面没有镜面项。对置方向用V-L求半向，不计算零长V+L。
    if thin_direct_share>0.0 && ndotv>0.0 && dot(normal,light)<0.0 {
        let h=unit_direction(view-light);
        let cosine=clamp(dot(h,view),0.0,1.0);
        var reflected=fresnel_schlick(cosine,vec3<f32>(0.04));
        if optics.enabled {
            reflected=vec3<f32>(largest_specular(dielectric_specular_fresnel(optics,cosine)));
        }
        let projected=clamp(-dot(normal,light),0.0,1.0);
        return (vec3<f32>(1.0)-reflected)*(1.0-metallic)*physical_reflectance(base)
            * (thin_direct_share*projected/PI)*radiance;
    }
    // 同时保护相反方向的零半向量，不让0/0再交给颜色clamp处理。
    if ndotl == 0.0 || ndotv == 0.0 { return vec3<f32>(0.0); }
    let half_vector = unit_direction(view + light);
    let reflectance = physical_reflectance(base);
    let f0 = mix(vec3<f32>(0.04), reflectance, metallic);
    var fresnel = fresnel_schlick(dot(half_vector, view), f0);
    var dielectric=vec3<f32>(0.0);
    if optics.enabled {
        dielectric=dielectric_specular_fresnel(optics,dot(half_vector,view));
        let metal=fresnel_schlick(dot(half_vector,view),reflectance);
        fresnel=mix(dielectric,metal,metallic);
    }
    let distribution = distribution_ggx(normal, half_vector, roughness);
    let specular = distribution * visibility_times_cosine(ndotv, ndotl, roughness) * fresnel;
    // None逐式保留原公式；新扩展按KHR max(RGB)转标量，不产生反色漫反射。
    var diffuse = (vec3<f32>(1.0) - fresnel) * (1.0 - metallic) * reflectance * ndotl / PI;
    if optics.enabled {diffuse=(1.0-largest_specular(dielectric))*(1.0-metallic)*reflectance*ndotl/PI;}
    diffuse*=1.0-thin_direct_share;
    return (diffuse + specular) * radiance;
}
