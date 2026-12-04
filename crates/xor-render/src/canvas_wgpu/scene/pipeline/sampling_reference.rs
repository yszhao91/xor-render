//! 仅GPU合同使用：完整生产FS/ShadowMask，Full来源配各槽独立LOD下限。
use super::{EnvironmentPipelineFlavor, ScenePipelines};
use crate::production::ProductionRendererConfig;

impl ScenePipelines {
    pub(in crate::canvas_wgpu::scene) fn test_sampling_reference(
        device: &wgpu::Device,
        config: ProductionRendererConfig,
        flavor: EnvironmentPipelineFlavor,
    ) -> Self {
        let mut source = super::source::shader_source_with_shadow_mode(
            super::super::instance_binding::storage_instances(device),
            flavor != EnvironmentPipelineFlavor::LegacyModes,
            config.uses_shadow_cascades(),
        );
        // 精确定位五个textureSampleGrad调用；不改变UV、材质、BRDF或discard算法。
        for (slot, name) in [
            "base_color",
            "normal",
            "metallic_roughness",
            "occlusion",
            "emissive",
        ]
        .iter()
        .enumerate()
        {
            let sampler = if slot == 0 {
                "material_sampler".to_owned()
            } else {
                format!("{name}_sampler")
            };
            assert_eq!(
                source
                    .matches(&format!("textureSampleGrad({name}_texture, {sampler},"))
                    .count(),
                if slot == 0 { 2 } else { 1 },
                "reference必须替换真实Surface/Normal/Mask全部采样点"
            );
            source = source.replace(
                &format!("textureSampleGrad({name}_texture, {sampler},"),
                &format!("textureSampleGrad({name}_texture, reference_sampler_{slot},"),
            );
            source += &format!(
                "\n@group(1) @binding({}) var reference_sampler_{slot}: sampler;\n",
                slot + 12
            );
        }
        let mut entries = super::bindings::material_entries(device);
        entries.extend((12..=16).map(|binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        }));
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("E52 Full来源各槽LOD clamp reference布局"),
            entries: &entries,
        });
        Self::assemble(device, config, flavor, source, material_layout, None)
    }
}
