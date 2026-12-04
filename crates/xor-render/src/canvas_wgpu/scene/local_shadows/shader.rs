//! 局部Raster沿原对象/材质Mask源，只替换独立光矩阵与投射政策。
pub(in crate::canvas_wgpu::scene) fn source(
    storage: bool,
    quality: crate::production::SpecularAaMode,
) -> String {
    let source =
        super::super::pipeline::shader_source_with_material_quality(storage, true, false, quality);
    let shadow = include_str!("../shaders/shadow_single.wgsl");
    assert!(source.contains(shadow), "同源Single影片段必须存在");
    let source = source.replace(shadow, include_str!("raster.wgsl"));
    source.replace(
        "instance.shadow_flags, scene.light_counts.z, scene.directional_radiance.mask",
        "instance.shadow_flags, local_shadow_raster.masks.x, local_shadow_raster.masks.y",
    )
}
