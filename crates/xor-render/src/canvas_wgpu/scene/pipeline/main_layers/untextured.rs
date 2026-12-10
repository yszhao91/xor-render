//! 原Main族0的无贴图专门化；沿原预算、候选与最终身份发布，不创建另一缓存。
use super::{MainLayerDemand, MainLayerStage};
use crate::production::SpecularAaMode;

impl super::super::ScenePipelines {
    pub(super) fn requests_untextured(&self, demand: MainLayerDemand) -> bool {
        demand.untextured
            && self.main_layers[0].is_none()
            && matches!(
                self.material_quality,
                SpecularAaMode::Disabled | SpecularAaMode::Geometric
            )
            && self.builtin_source.is_some()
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
        u32::from(self.untextured) * (1 + u32::from(self.visible)) * if self.legacy { 8 } else { 4 }
    }

    pub(in crate::canvas_wgpu::scene) fn admit_untextured(&mut self, accepted: bool) {
        self.new[0] = self.untextured && accepted;
    }
}

/// 只替换已证明不存在的五个基础槽采样；保留Alpha/IOR/Debug/天气/环境/全部照明。
/// 从权威Shader正文派生，不复制BRDF、采样/光照模型或材质参数ABI。
pub(super) fn compose(mut source: String) -> String {
    // 原覆盖终点会统一LF；Windows源码的CRLF不能改变同一Shader的资格与替换。
    source = source.replace("\r\n", "\n");
    let original = include_str!("../../shaders/tangent_space.wgsl").replace("\r\n", "\n");
    assert_eq!(source.matches(&original).count(), 1);
    source = source.replace(&original, include_str!("untextured_normal.wgsl"));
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
    // 无法线资源的表面合同本来就返回此几何N；不能保留中性RGBA8造成的方向偏移。
    source
}

#[cfg(test)]
mod tests;
