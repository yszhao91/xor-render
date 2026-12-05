//! 固定15槽沿原Texture/Sampler/仿射矩阵和驻留尾，无新的GPU绑定。
/// 只追加原引擎Owner的资源声明，不借光学族引入屏幕透射等无关消费者。
pub(in crate::canvas_wgpu::scene) fn append_bindings(mut source: String, family: u8) -> String {
    for (active, library, first_function) in [
        (
            family & 1 != 0,
            include_str!("../../shaders/clearcoat_sampling.wgsl"),
            "fn coat_slot_uv(",
        ),
        (
            family & 2 != 0,
            include_str!("../../shaders/specular_sampling.wgsl"),
            "fn specular_slot_uv(",
        ),
        (
            family & 4 != 0,
            include_str!("../../shaders/glass_sampling.wgsl"),
            "fn glass_uv(",
        ),
        (
            family & 8 != 0,
            include_str!("../../shaders/surface_layer_sampling.wgsl"),
            "fn surface_slot_uv(",
        ),
    ] {
        if active {
            let (declarations, _) = library
                .split_once(first_function)
                .expect("原采样Owner声明边界");
            source.push_str(declarations);
        }
    }
    source
}

pub(super) fn original_uv(slot: u32, name: &str) -> String {
    let (matrix, _, _, _) = slot_info(slot);
    format!(
        "let {name}=select(input.uv.xy,input.uv.zw,{matrix}.tex_coord==1u);let {name}_dx=select(uv_dx.xy,uv_dx.zw,{matrix}.tex_coord==1u);let {name}_dy=select(uv_dy.xy,uv_dy.zw,{matrix}.tex_coord==1u);\n"
    )
}
pub(super) fn function(slot: u32) -> String {
    let (matrix, texture, sampler, scale) = slot_info(slot);
    format!(
        "fn ag_sample_{slot}(raw:vec2<f32>,dx:vec2<f32>,dy:vec2<f32>,explicit_uv:u32)->AuthorSample{{\nlet c={matrix};let p=vec2<f32>(dot(c.row_x.xy,raw)+c.row_x.z,dot(c.row_y.xy,raw)+c.row_y.z);let gx=vec2<f32>(dot(c.row_x.xy,dx),dot(c.row_y.xy,dx))*{scale};let gy=vec2<f32>(dot(c.row_x.xy,dy),dot(c.row_y.xy,dy))*{scale};if !ag_finite2(p)||!ag_finite2(gx)||!ag_finite2(gy){{return AuthorSample(vec4<f32>(0.0),false);}}return AuthorSample(textureSampleGrad({texture},{sampler},p,gx,gy),true);}}\n"
    )
}
pub(super) fn slot_info(slot: u32) -> (String, &'static str, &'static str, &'static str) {
    let (bank, index, texture, sampler, scale) = match slot {
        0 => (
            "material_sampling.coordinates",
            0,
            "base_color_texture",
            "material_sampler",
            "material_sampling.scale_01.xy",
        ),
        1 => (
            "material_sampling.coordinates",
            1,
            "normal_texture",
            "normal_sampler",
            "material_sampling.scale_01.zw",
        ),
        2 => (
            "material_sampling.coordinates",
            2,
            "metallic_roughness_texture",
            "metallic_roughness_sampler",
            "material_sampling.scale_23.xy",
        ),
        3 => (
            "material_sampling.coordinates",
            3,
            "occlusion_texture",
            "occlusion_sampler",
            "material_sampling.scale_23.zw",
        ),
        4 => (
            "material_sampling.coordinates",
            4,
            "emissive_texture",
            "emissive_sampler",
            "material_sampling.scale_4_pad.xy",
        ),
        5 => (
            "coat_sampling.coordinates",
            0,
            "coat_factor_texture",
            "coat_factor_sampler",
            "coat_sampling.factor_roughness_scale.xy",
        ),
        6 => (
            "coat_sampling.coordinates",
            1,
            "coat_roughness_texture",
            "coat_roughness_sampler",
            "coat_sampling.factor_roughness_scale.zw",
        ),
        7 => (
            "coat_sampling.coordinates",
            2,
            "coat_normal_texture",
            "coat_normal_sampler",
            "coat_sampling.normal_scale",
        ),
        8 => (
            "specular_sampling.coordinates",
            0,
            "specular_factor_texture",
            "specular_factor_sampler",
            "specular_sampling.scales.xy",
        ),
        9 => (
            "specular_sampling.coordinates",
            1,
            "specular_color_texture",
            "specular_color_sampler",
            "specular_sampling.scales.zw",
        ),
        10 => (
            "glass_sampling.uv",
            0,
            "transmission_texture",
            "transmission_sampler",
            "glass_sampling.scales.xy",
        ),
        11 => (
            "glass_sampling.uv",
            1,
            "thickness_texture",
            "thickness_sampler",
            "glass_sampling.scales.zw",
        ),
        12 => (
            "surface_sampling.coordinates",
            0,
            "anisotropy_texture",
            "anisotropy_sampler",
            "surface_sampling.scale0.xy",
        ),
        13 => (
            "surface_sampling.coordinates",
            1,
            "sheen_color_texture",
            "sheen_color_sampler",
            "surface_sampling.scale0.zw",
        ),
        14 => (
            "surface_sampling.coordinates",
            2,
            "sheen_roughness_texture",
            "sheen_roughness_sampler",
            "surface_sampling.scale1",
        ),
        _ => unreachable!("固定15槽已由资产编译器和可达门验证"),
    };
    (format!("{bank}[{index}u]"), texture, sampler, scale)
}

/// 槽目录唯一映射同时确定对应Owner的作者mip元数据，绝不反推NPOT尺寸。
pub(super) fn source_mips(slot: u32) -> String {
    let (matrix, _, _, _) = slot_info(slot);
    let (bank, index) = matrix.split_once('.').expect("原十五槽Owner字段");
    let index = index.split_once('[').expect("原十五槽索引").1;
    format!("{bank}.source_mips[{index}")
}
