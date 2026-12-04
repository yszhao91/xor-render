//! 原Cook fingerprint使用Debug：默认字段/顺序保持，不增加默认身份噪声。
use super::ModelImportSettings;
impl std::fmt::Debug for ModelImportSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut d = f.debug_struct("ModelImportSettings");
        d.field("dynamic", &self.dynamic)
            .field("import_materials", &self.import_materials)
            .field("import_textures", &self.import_textures)
            .field("import_animations", &self.import_animations)
            .field("generate_tangents", &self.generate_tangents)
            .field("tangent_policy", &self.tangent_policy)
            .field("merge_meshes", &self.merge_meshes)
            .field("scale", &self.scale)
            .field("scene_index", &self.scene_index)
            .field("texture_max_size", &self.texture_max_size)
            .field("texture_format", &self.texture_format)
            .field("normal_statistics", &self.normal_statistics);
        if self.mask_coverage != crate::MaterialMaskCoverage::HardCutoff {
            d.field("mask_coverage", &self.mask_coverage);
        }
        if self.preserve_static_metric {
            d.field("preserve_static_metric", &true);
        }
        d.finish()
    }
}
