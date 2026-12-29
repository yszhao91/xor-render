//! 原Main族0的无贴图专门化；沿原预算、候选与最终身份发布，不创建另一缓存。
use super::{MainLayerDemand, MainLayerStage};
use crate::production::{SceneMsaaMode, SpecularAaMode};

impl super::super::ScenePipelines {
    pub(in crate::canvas_wgpu::scene) fn cluster_depth(&self) -> Option<&wgpu::RenderPipeline> {
        self.main_layers[0].as_ref()?.depth_only.as_ref()
    }
    pub(super) fn requests_untextured(&self, demand: MainLayerDemand) -> bool {
        demand.untextured
            && (!self.specializes_default_optics() || demand.untextured_default)
            && self.main_layers[0].is_none()
            && matches!(
                self.material_quality,
                SpecularAaMode::Disabled | SpecularAaMode::Geometric
            )
            && self.builtin_source.is_some()
    }

    /// 同采样实测只支持像素频率收益；完整逐样本保留原光学Shader。
    pub(in crate::canvas_wgpu::scene) fn specializes_default_optics(&self) -> bool {
        self.scene_msaa != SceneMsaaMode::Msaa4xSampleShading
    }

    /// 布局与通用基础族一致，资源/参数行仍沿原material owner绑定。
    pub(in crate::canvas_wgpu::scene) fn untextured_surface(
        &self,
        visible: bool,
    ) -> Option<&super::SurfacePipelines> {
        self.main_layers[0].as_ref().map(|family| {
            family
                .visible
                .as_ref()
                .filter(|_| visible)
                .unwrap_or(&family.surface)
        })
    }
}

impl MainLayerStage {
    /// 可选收益优化占用同一PSO余量；不足时保持同质量通用路径。
    pub(in crate::canvas_wgpu::scene) fn untextured_count(&self) -> u32 {
        u32::from(self.untextured)
            * ((1 + u32::from(self.visible)) * if self.legacy { 8 } else { 4 }
                + u32::from(self.visible))
    }

    pub(in crate::canvas_wgpu::scene) fn admit_untextured(&mut self, accepted: bool) {
        self.new[0] = self.untextured && accepted;
    }
}

/// 裁掉已证明不存在的基础采样；进一步默认光学裁剪由批次及固定采样模式共同准入。
/// 从权威Shader正文派生，不复制BRDF、采样/光照模型或材质参数ABI。
pub(super) fn compose(source: String, default_optics: bool) -> String {
    // 曲面有少数 8 位量化差异，默认产品和发行构建均不启用候选。
    let direct_study = cfg!(debug_assertions)
        && std::env::var_os("XOR_RENDER_DIRECT_STUDY").is_some_and(|v| v == "opaque-v1");
    specialize(source, default_optics, direct_study)
}

fn specialize(mut source: String, default_optics: bool, direct_study: bool) -> String {
    // 原覆盖终点会统一LF；Windows源码的CRLF不能改变同一Shader的资格与替换。
    source = source.replace("\r\n", "\n");
    let original = include_str!("../../shaders/tangent_space.wgsl").replace("\r\n", "\n");
    assert_eq!(source.matches(&original).count(), 1);
    source = source.replace(&original, include_str!("untextured_normal.wgsl"));
    let optics = "return material_specular_samples(material,1.0,vec3<f32>(1.0));";
    assert_eq!(
        source.matches(optics).count(),
        1,
        "默认光学必须来自原内建入口"
    );
    if default_optics {
        source = source.replace(
            optics,
            "return SpecularSurface(vec3<f32>(0.04),vec3<f32>(1.0),false);",
        );
    }
    let mut from = 0;
    while let Some(offset) = source[from..].find("textureSampleGrad(") {
        let start = from + offset;
        let arguments = start + "textureSampleGrad(".len();
        let mut depth = 1;
        let mut end = arguments;
        for byte in source[arguments..].bytes() {
            end += 1;
            match byte {
                b'(' => depth += 1,
                b')' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                break;
            }
        }
        assert_eq!(depth, 0, "内建Shader采样表达式必须完整");
        let base_slot = [
            "base_color_texture,",
            "metallic_roughness_texture,",
            "occlusion_texture,",
            "emissive_texture,",
        ]
        .iter()
        .any(|name| source[arguments..].starts_with(name));
        if !base_slot {
            from = end;
            continue;
        }
        let neutral = "vec4<f32>(1.0)";
        source.replace_range(start..end, neutral);
        from = start + neutral.len();
    }
    // 主图 k=0 没有附加光学层、贴图、AO、光照贴图及作者程序。
    // 含探针或旧版环境布局时完整执行环境与局部光。只在主入口插入，不能影响表面输出。
    if direct_study
        && default_optics
        && source.contains("var<uniform> environment:")
        && !source.contains("probe_header")
        && !source.contains("fn xor_study(")
    {
        let main = source.find("fn fs_scene(").expect("基础材质主图入口");
        let body = &source[main..];
        let offset = body
            .find("    let deposition = weather_deposition(")
            .expect("主图必须在天气求值前完成覆盖和导数");
        assert!(!body[..offset].contains("fn fs_surface("));
        source.insert_str(main + offset, include_str!("direct_only.wgsl"));
    }
    // 无法线资源的表面合同本来就返回此几何N；不能保留中性RGBA8造成的方向偏移。
    // 深度预写与主图共用同一不变 VS。禁止把 Mask 或概率覆盖送入此入口。
    source.push_str("\n@fragment fn fs_cluster_depth() {}\n");
    source
}

#[cfg(test)]
mod tests;
