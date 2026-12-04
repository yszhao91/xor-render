use super::super::super::{
    RenderAssetPackageError as Error,
    io::{Reader, Writer},
};
use crate::production::{
    BloomConfig, EnvironmentUpdatePolicy, MaterialTextureEncodingPolicy,
    MaterialTextureResidencyPolicy, ProductionRendererConfig, RuntimeRenderOptions, SceneMsaaMode,
    ShadowQuality, SpatialAaMode, TonemapOperator,
};

/// 当前配置固定前缀；后续完整字段仍由同一严格Runtime构造器检查。
pub(in crate::production::asset_package) fn read(
    r: &mut Reader<'_>,
) -> Result<ProductionRendererConfig, Error> {
    let upload_staging_budget_bytes = r.u64()?;
    let max_pending_upload_frames = r.u32()?;
    let gpu_visibility = r.boolean()?;
    let gpu_spatial_visibility = r.boolean()?;
    let gpu_mesh_lod = r.boolean()?;
    let gpu_multi_draw = r.boolean()?;
    let mesh_lod_screen_error_pixels = r.f32()?;
    let gpu_occlusion_producer = r.boolean()?;
    let occlusion_producer_budget_bytes = r.u64()?;
    let gpu_scatter_uploads = r.boolean()?;
    let gpu_local_lights = r.boolean()?;
    let gpu_local_light_depth = r.boolean()?;
    let gpu_environment_ibl = r.boolean()?;
    let environment_budget_bytes = r.u64()?;
    let environment_max_evaluations = r.u64()?;
    let environment_update_policy = match r.u8()? {
        0 => EnvironmentUpdatePolicy::Immediate,
        1 => EnvironmentUpdatePolicy::Bounded,
        _ => return Err(unknown()),
    };
    let local_lighting_budget_bytes = r.u64()?;
    let target_budget_bytes = r.u64()?;
    let resident_texture_budget_bytes = r.u64()?;
    let tag = r.u8()?;
    let dimension = r.u32()?;
    let material_texture_residency = match (tag, dimension) {
        (0, 0) => MaterialTextureResidencyPolicy::Full,
        (1, 1..) => MaterialTextureResidencyPolicy::MaxDimension(dimension),
        (2, 0) => MaterialTextureResidencyPolicy::Auto,
        _ => return Err(unknown()),
    };
    let geometry_budget_bytes = r.u64()?;
    let geometry_page_bytes = r.u64()?;
    let scene_table_budget_bytes = r.u64()?;
    let mesh_lod_budget_bytes = r.u64()?;
    let default_directional_light_when_empty = r.boolean()?;
    let visibility_budget_bytes = r.u64()?;
    let shadow_quality = match r.u8()? {
        0 => ShadowQuality::Disabled,
        1 => ShadowQuality::Low,
        2 => ShadowQuality::Medium,
        3 => ShadowQuality::High,
        _ => return Err(unknown()),
    };
    let shadow_depth_bias = i32::from_le_bytes(r.take(4)?.try_into().unwrap());
    let shadow_normal_bias = r.f32()?;
    let exposure_ev = r.f32()?;
    let tonemap = match r.u8()? {
        0 => TonemapOperator::Aces,
        1 => TonemapOperator::Reinhard,
        _ => return Err(unknown()),
    };
    let bloom = BloomConfig {
        enabled: r.boolean()?,
        threshold: r.f32()?,
        knee: r.f32()?,
        intensity: r.f32()?,
    };
    let spatial_aa = match r.u8()? {
        0 => SpatialAaMode::Disabled,
        1 => SpatialAaMode::Fxaa,
        _ => return Err(unknown()),
    };
    let scene_msaa = match r.u8()? {
        0 => SceneMsaaMode::Disabled,
        1 => SceneMsaaMode::Msaa4x,
        2 => SceneMsaaMode::Msaa4xSampledPbr,
        _ => return Err(unknown()),
    };
    let material_texture_encoding = {
        match r.u8()? {
            0 => MaterialTextureEncodingPolicy::Rgba8,
            1 => MaterialTextureEncodingPolicy::PreferBc7,
            2 => MaterialTextureEncodingPolicy::RequireBc7,
            _ => return Err(unknown()),
        }
    };
    // 完整当前尾读取后由外层唯一严格new校验；不能先用默认软目标拒绝作者低预算。
    Ok(ProductionRendererConfig {
        upload_staging_budget_bytes,
        max_pending_upload_frames,
        gpu_visibility,
        gpu_spatial_visibility,
        gpu_mesh_lod,
        gpu_multi_draw,
        hlod_mode: Default::default(),
        mesh_lod_screen_error_pixels,
        gpu_occlusion_producer,
        gpu_occlusion_culling: false,
        occlusion_producer_budget_bytes,
        gpu_scatter_uploads,
        gpu_local_lights,
        gpu_local_light_depth,
        gpu_local_light_directory: false,
        gpu_environment_ibl,
        environment_budget_bytes,
        environment_max_evaluations,
        environment_update_policy,
        local_lighting_budget_bytes,
        target_budget_bytes,
        resident_texture_budget_bytes,
        material_texture_residency,
        material_texture_streaming: Default::default(),
        material_texture_encoding,
        geometry_budget_bytes,
        geometry_page_bytes,
        scene_table_budget_bytes,
        mesh_lod_budget_bytes,
        default_directional_light_when_empty,
        visibility_budget_bytes,
        shadow_quality,
        shadow_depth_bias,
        shadow_normal_bias,
        exposure_ev,
        tonemap,
        bloom,
        spatial_aa,
        temporal_aa: crate::production::TemporalAaMode::Disabled,
        specular_aa: Default::default(),
        specular_aa_settings: Default::default(),
        screen_ao: Default::default(),
        screen_ao_settings: Default::default(),
        debug_view: Default::default(),
        spatial_maintenance: Default::default(),
        spatial_maintenance_settings: Default::default(),
        scene_msaa,
        directional_shadow_mode: Default::default(),
        shadow_cascades: Default::default(),
        scene_optional_pipeline_limit: 64,
    })
}
pub(in crate::production::asset_package) fn write(
    w: &mut Writer,
    options: &RuntimeRenderOptions,
) -> Result<(), Error> {
    options
        .validate()
        .map_err(|e| Error::invalid("配置", "", e))?;
    let c = options.renderer_config();
    w.u64(c.upload_staging_budget_bytes)?;
    w.u32(c.max_pending_upload_frames)?;
    w.boolean(c.gpu_visibility)?;
    w.boolean(c.gpu_spatial_visibility)?;
    w.boolean(c.gpu_mesh_lod)?;
    w.boolean(c.gpu_multi_draw)?;
    w.f32(c.mesh_lod_screen_error_pixels)?;
    w.boolean(c.gpu_occlusion_producer)?;
    w.u64(c.occlusion_producer_budget_bytes)?;
    w.boolean(c.gpu_scatter_uploads)?;
    w.boolean(c.gpu_local_lights)?;
    w.boolean(c.gpu_local_light_depth)?;
    w.boolean(c.gpu_environment_ibl)?;
    w.u64(c.environment_budget_bytes)?;
    w.u64(c.environment_max_evaluations)?;
    w.u8(match c.environment_update_policy {
        EnvironmentUpdatePolicy::Immediate => 0,
        EnvironmentUpdatePolicy::Bounded => 1,
    })?;
    w.u64(c.local_lighting_budget_bytes)?;
    w.u64(c.target_budget_bytes)?;
    w.u64(c.resident_texture_budget_bytes)?;
    let (tag, dimension) = match c.material_texture_residency {
        MaterialTextureResidencyPolicy::Full => (0, 0),
        MaterialTextureResidencyPolicy::MaxDimension(d) => (1, d),
        MaterialTextureResidencyPolicy::Auto => (2, 0),
    };
    w.u8(tag)?;
    w.u32(dimension)?;
    w.u64(c.geometry_budget_bytes)?;
    w.u64(c.geometry_page_bytes)?;
    w.u64(c.scene_table_budget_bytes)?;
    w.u64(c.mesh_lod_budget_bytes)?;
    w.boolean(c.default_directional_light_when_empty)?;
    w.u64(c.visibility_budget_bytes)?;
    w.u8(match c.shadow_quality {
        ShadowQuality::Disabled => 0,
        ShadowQuality::Low => 1,
        ShadowQuality::Medium => 2,
        ShadowQuality::High => 3,
    })?;
    w.bytes(&c.shadow_depth_bias.to_le_bytes())?;
    w.f32(c.shadow_normal_bias)?;
    w.f32(c.exposure_ev)?;
    w.u8(match c.tonemap {
        TonemapOperator::Aces => 0,
        TonemapOperator::Reinhard => 1,
    })?;
    w.boolean(c.bloom.enabled)?;
    w.f32(c.bloom.threshold)?;
    w.f32(c.bloom.knee)?;
    w.f32(c.bloom.intensity)?;
    w.u8(match c.spatial_aa {
        SpatialAaMode::Disabled => 0,
        SpatialAaMode::Fxaa => 1,
    })?;
    w.u8(match c.scene_msaa {
        SceneMsaaMode::Disabled => 0,
        SceneMsaaMode::Msaa4x => 1,
        SceneMsaaMode::Msaa4xSampledPbr => 2,
    })?;

    w.u8(match c.material_texture_encoding {
        MaterialTextureEncodingPolicy::Rgba8 => 0,
        MaterialTextureEncodingPolicy::PreferBc7 => 1,
        MaterialTextureEncodingPolicy::RequireBc7 => 2,
    })?;

    Ok(())
}
fn unknown() -> Error {
    Error::invalid("配置", "", "未知或非规范enum参数")
}
