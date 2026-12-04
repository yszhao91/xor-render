//! StaticUv0选项规范和真实冷容量边界；零预算保持零。
use super::super::texture_importer::TextureFormat;
use super::*;
use crate::TextureNormalStatistics;
use std::borrow::Cow;
#[derive(Clone)]
pub struct ModelImportSettings {
    /// 显式动态配方；旧默认仍拒绝皮肤与选中动画。
    pub dynamic: bool,
    /// 静态 v5 在烘焙时留存可用的真实度量，供场景或实例覆写体积材质。
    pub preserve_static_metric: bool,
    pub import_materials: bool,
    pub import_textures: bool,
    pub import_animations: bool,
    pub generate_tangents: bool,
    pub tangent_policy: ModelTangentPolicy,
    pub merge_meshes: bool,
    pub scale: f32,
    pub scene_index: Option<u32>,
    pub texture_max_size: u32,
    pub texture_format: TextureFormat,
    /// 显式原源法线矩；仅实际法线图片用途生成，旧默认不增加侧载。
    pub normal_statistics: TextureNormalStatistics,
    /// 显式Mask概率导入，只支持静态UV0，原阈值/因子保持。
    pub mask_coverage: crate::MaterialMaskCoverage,
}
impl Default for ModelImportSettings {
    fn default() -> Self {
        Self {
            dynamic: false,
            preserve_static_metric: false,
            import_materials: true,
            import_textures: true,
            import_animations: true,
            generate_tangents: true,
            tangent_policy: ModelTangentPolicy::Strict,
            merge_meshes: false,
            scale: 1.0,
            scene_index: None,
            texture_max_size: 4096,
            texture_format: TextureFormat::Rgba8,
            normal_statistics: TextureNormalStatistics::Disabled,
            mask_coverage: crate::MaterialMaskCoverage::HardCutoff,
        }
    }
}
impl ModelImportSettings {
    pub(super) fn validate(&self) -> XorResult<()> {
        if self.dynamic && self.preserve_static_metric {
            return Err(XorError::message("动态模型不能捕获静态烘焙度量"));
        }
        if self.mask_coverage == crate::MaterialMaskCoverage::AreaHash && self.dynamic {
            return Err(XorError::message("面积AlphaHash首批只支持静态UV0 Mask"));
        }
        if !self.scale.is_finite() || self.scale == 0.0 {
            return Err(XorError::message("模型导入scale必须有限且非零"));
        }
        if !self.import_materials || !self.import_textures || self.merge_meshes {
            return Err(XorError::message(
                "StaticUv0要求完整材质/图片且不允许merge_meshes；不能静默丢弃作者语义",
            ));
        }
        if !matches!(
            self.texture_format,
            TextureFormat::Rgba8 | TextureFormat::Bc7
        ) {
            return Err(XorError::message("模型图片只允许RGBA8或实际BC7编码器"));
        }
        Ok(())
    }
}
/// 逻辑全活数据/载荷边界，不冒称第三方解码器或分配器RSS峰值。
#[derive(Debug, Clone, Copy)]
pub struct ModelImportLimits {
    pub max_source_bytes: u64,
    pub max_output_bytes: u64,
    pub max_json_bytes: u64,
    pub max_records: u32,
    pub max_node_depth: u32,
    pub max_working_bytes: u64,
}
impl Default for ModelImportLimits {
    fn default() -> Self {
        Self {
            max_source_bytes: 1 << 30,
            max_output_bytes: 1 << 30,
            max_json_bytes: 16 << 20,
            max_records: 65536,
            max_node_depth: 64,
            max_working_bytes: 1 << 30,
        }
    }
}
pub(super) fn parse(
    defaults: &ModelImportSettings,
    options: &ImportOptions,
) -> XorResult<ModelImportSettings> {
    let mut s = defaults.clone();
    for (key, value) in &options.metadata {
        match key.as_str() {
            "model_profile" => {
                s.preserve_static_metric = value == "static-uv01-v5";
                s.dynamic = match value.as_str() {
                    "static-uv0-v2" | "static-uv01-v4" | "static-uv01-v5" => false,
                    "skinned-uv01-v1" => true,
                    _ => return Err(XorError::message("模型profile不支持")),
                }
            }
            "import_materials" => s.import_materials = boolean(value)?,
            "import_textures" => s.import_textures = boolean(value)?,
            "import_animations" => s.import_animations = boolean(value)?,
            "generate_tangents" => s.generate_tangents = boolean(value)?,
            "tangent_policy" => s.tangent_policy = value.parse()?,
            "merge_meshes" => s.merge_meshes = boolean(value)?,
            "scale" => {
                s.scale = value
                    .parse()
                    .map_err(|_| XorError::message("模型scale无效"))?
            }
            "scene_index" => {
                s.scene_index = Some(
                    value
                        .parse()
                        .map_err(|_| XorError::message("scene_index必须为u32"))?,
                )
            }
            "texture_max_size" => {
                s.texture_max_size = value
                    .parse()
                    .map_err(|_| XorError::message("texture_max_size必须为u32"))?
            }
            "normal_statistics" => {
                s.normal_statistics = TextureNormalStatistics::from_metadata(Some(value))?;
            }
            "mask_coverage" => {
                s.mask_coverage = crate::MaterialMaskCoverage::from_metadata(Some(value))?
            }
            "texture_format" => {
                s.texture_format = match value.as_str() {
                    "rgba8" => TextureFormat::Rgba8,
                    "bc7" => TextureFormat::Bc7,
                    _ => return Err(XorError::message("模型texture_format无效")),
                }
            }
            _ => return Err(XorError::message(format!("StaticUv0未知模型选项: {key}"))),
        }
    }
    if options.compression_quality.is_some_and(|q| q != 80) {
        return Err(XorError::message("模型BC配方固定quality=80"));
    }
    s.validate()?;
    Ok(s)
}
pub(super) fn normalize<'a>(
    defaults: &ModelImportSettings,
    options: &'a ImportOptions,
) -> XorResult<Cow<'a, ImportOptions>> {
    let s = parse(defaults, options)?;
    let mut normalized = options.clone();
    for (key, value) in [
        (
            "model_profile",
            if s.dynamic {
                "skinned-uv01-v1"
            } else if s.preserve_static_metric {
                "static-uv01-v5"
            } else {
                "static-uv01-v4"
            }
            .into(),
        ),
        ("import_materials", s.import_materials.to_string()),
        ("import_textures", s.import_textures.to_string()),
        ("import_animations", s.import_animations.to_string()),
        ("generate_tangents", s.generate_tangents.to_string()),
        ("tangent_policy", s.tangent_policy.as_str().into()),
        ("merge_meshes", s.merge_meshes.to_string()),
        ("scale", s.scale.to_string()),
        ("texture_max_size", s.texture_max_size.to_string()),
        (
            "texture_format",
            if s.texture_format == TextureFormat::Bc7 {
                "bc7"
            } else {
                "rgba8"
            }
            .into(),
        ),
    ] {
        normalized.metadata.insert(key.into(), value);
    }
    match s.normal_statistics.metadata_value() {
        Some(value) => {
            normalized
                .metadata
                .insert("normal_statistics".into(), value.into());
        }
        None if defaults.normal_statistics != TextureNormalStatistics::Disabled => {
            // 非默认factory的关闭覆盖不能被同事务parse恢复为MomentsV1。
            normalized
                .metadata
                .insert("normal_statistics".into(), "disabled".into());
        }
        None => {
            normalized.metadata.remove("normal_statistics");
        }
    }
    if let Some(index) = s.scene_index {
        normalized
            .metadata
            .insert("scene_index".into(), index.to_string());
    }
    match s.mask_coverage.metadata_value() {
        Some(value) => {
            normalized
                .metadata
                .insert("mask_coverage".into(), value.into());
        }
        None if defaults.mask_coverage != crate::MaterialMaskCoverage::HardCutoff => {
            normalized
                .metadata
                .insert("mask_coverage".into(), "hard_cutoff".into());
        }
        None => {
            normalized.metadata.remove("mask_coverage");
        }
    }
    Ok(Cow::Owned(normalized))
}
fn boolean(value: &str) -> XorResult<bool> {
    match value {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(XorError::message("模型bool必须为true或false")),
    }
}
mod debug;
