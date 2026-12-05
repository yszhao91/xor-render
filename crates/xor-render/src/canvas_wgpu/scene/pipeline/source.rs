//! 直接属性、对象表与可见索引入口的统一 Shader 组装和校验。
#[cfg(test)]
pub(in crate::canvas_wgpu::scene) fn shader_source(storage: bool) -> String {
    shader_source_with_environment(storage, true)
}

#[cfg(test)]
pub(super) fn shader_source_with_environment(storage: bool, full_environment: bool) -> String {
    shader_source_with_shadow_mode(storage, full_environment, false)
}

pub(in crate::canvas_wgpu::scene) fn shader_source_with_shadow_mode(
    storage: bool,
    full_environment: bool,
    cascades: bool,
) -> String {
    shader_source_with_material_statistics(storage, full_environment, cascades, false)
}

/// 明确新统计材质族；旧入口保持相同源和绑定，不隐式启用额外采样。
pub(in crate::canvas_wgpu::scene) fn shader_source_with_material_statistics(
    storage: bool,
    full_environment: bool,
    cascades: bool,
    statistics: bool,
) -> String {
    shader_source_with_material_quality(
        storage,
        full_environment,
        cascades,
        if statistics {
            crate::production::SpecularAaMode::GeometricAndTexture
        } else {
            crate::production::SpecularAaMode::Disabled
        },
    )
}

/// 质量族只改变真实消费；旧几何/mQ保持原源，足迹只借原normal绑定。
pub(in crate::canvas_wgpu::scene) fn shader_source_with_material_quality(
    storage: bool,
    full_environment: bool,
    cascades: bool,
    quality: crate::production::SpecularAaMode,
) -> String {
    let statistics = quality == crate::production::SpecularAaMode::GeometricAndTexture;
    let footprint = quality == crate::production::SpecularAaMode::TextureFootprint;
    let input = if storage {
        include_str!("../shaders/instance_storage.wgsl")
    } else {
        include_str!("../shaders/instance_attributes.wgsl")
    };
    [
        include_str!("../shaders/object_metadata.wgsl"),
        include_str!("../shaders/instance_layout.wgsl"),
        input,
        include_str!("../shaders/hdr_units.wgsl"),
        include_str!("../shaders/display_transform.wgsl"),
        include_str!("../shaders/brdf.wgsl"),
        include_str!("../shaders/specular_parameters.wgsl"),
        include_str!("../shaders/shared_position.wgsl"),
        include_str!("../shaders/scene_uniform.wgsl"),
        include_str!("../shaders/cloud_field.wgsl"),
        include_str!("../shaders/moon_analytic.wgsl"),
        include_str!("../shaders/atmosphere.wgsl"),
        include_str!("../shaders/weather_lighting.wgsl"),
        include_str!("../shaders/sky.wgsl"),
        include_str!("../shaders/material_parameters.wgsl"),
        include_str!("../shaders/scene_geometry.wgsl"),
        include_str!("../shaders/debug_view.wgsl"),
        include_str!("../shaders/shadow_receiver.wgsl"),
        if cascades {
            concat!(
                include_str!("../shaders/shadow_cascades_layout.wgsl"),
                "\n",
                include_str!("../shaders/shadow_cascades.wgsl")
            )
        } else {
            include_str!("../shaders/shadow_single.wgsl")
        },
        if storage {
            include_str!("../shaders/material_storage.wgsl")
        } else {
            include_str!("../shaders/material_attributes.wgsl")
        },
        if storage {
            include_str!("../shaders/named_parameters_storage.wgsl")
        } else {
            include_str!("../shaders/named_parameters_attributes.wgsl")
        },
        if statistics || footprint {
            include_str!("../shaders/material_sampling_statistics.wgsl")
        } else {
            include_str!("../shaders/material_sampling.wgsl")
        },
        include_str!("../alpha_coverage/hard_mask.wgsl"),
        include_str!("../shaders/alpha_mask.wgsl"),
        include_str!("../shaders/view_direction.wgsl"),
        include_str!("../shaders/height_fog_math.wgsl"),
        include_str!("../shaders/height_fog.wgsl"),
        include_str!("../shaders/stable_normal.wgsl"),
        include_str!("../shaders/specular_aa.wgsl"),
        include_str!("../shelter/stub.wgsl"),
        include_str!("../shaders/surface_weather.wgsl"),
        if statistics {
            concat!(
                include_str!("../shaders/normal_moments.wgsl"),
                "\n",
                include_str!("../shaders/surface_normal_frame.wgsl"),
                "\n",
                include_str!("../shaders/normal_moment_sampling.wgsl")
            )
        } else if footprint {
            concat!(
                include_str!("../shaders/surface_normal_frame.wgsl"),
                "\n",
                include_str!("../shaders/normal_sampling_math.wgsl"),
                "\n",
                include_str!("../shaders/normal_sampling_footprint.wgsl")
            )
        } else {
            include_str!("../shaders/tangent_space.wgsl")
        },
        if full_environment {
            include_str!("../shaders/environment.wgsl")
        } else {
            include_str!("../shaders/environment_legacy.wgsl")
        },
        include_str!("../shaders/local_light_brdf.wgsl"),
        include_str!("../shaders/local_shadow_disabled.wgsl"),
        include_str!("../shaders/light_layout.wgsl"),
        include_str!("../light_clusters/depth.wgsl"),
        if storage {
            include_str!("../shaders/local_lights_storage.wgsl")
        } else {
            include_str!("../shaders/local_lights_uniform.wgsl")
        },
        if statistics || footprint {
            include_str!("../shaders/scene_surface_statistics.wgsl")
        } else {
            include_str!("../shaders/scene_surface.wgsl")
        },
        if storage {
            concat!(
                include_str!("../shaders/visibility_vertex.wgsl"),
                "\n",
                include_str!("../occlusion/shaders/seed_depth.wgsl")
            )
        } else {
            ""
        },
    ]
    .join("\n")
}

pub(in crate::canvas_wgpu::scene) fn shader_source_with_clearcoat(
    storage: bool,
    full: bool,
    cascades: bool,
    quality: crate::production::SpecularAaMode,
) -> String {
    super::source_coating::compose(storage, full, cascades, quality)
}

#[cfg(test)]
#[path = "source_tests.rs"]
mod tests;

/// 两图族保留同一base/coat算法，只绑定实际新增作者采样域。
pub(in crate::canvas_wgpu::scene) fn shader_source_with_specular(
    storage: bool,
    full: bool,
    cascades: bool,
    quality: crate::production::SpecularAaMode,
    coated: bool,
) -> String {
    let source = if coated {
        shader_source_with_clearcoat(storage, full, cascades, quality)
    } else {
        shader_source_with_material_quality(storage, full, cascades, quality)
    };
    let marker = "let optics=material_specular(material);";
    assert!(source.contains(marker));
    [
        source.replace(
            marker,
            "let optics=sample_material_specular(input,material,uv_dx,uv_dy);",
        ),
        include_str!("../shaders/specular_sampling.wgsl").into(),
    ]
    .join("\n")
}
