//! 首次同时请求基础和直射时，一次解析、校验同一模块。后续缺槽和诊断仍可独立创建。
use super::*;

fn join(source: &mut String, neutral: bool) {
    let mut entry = String::new();
    append(&mut entry, "", neutral);
    for (from, to) in [("vs_scene_visible", "vs_sun"), ("fs_scene", "fs_sun")] {
        assert_eq!(entry.matches(from).count(), 1);
        entry = entry.replace(from, to);
    }
    source.push_str(&entry);
}

impl MainLayerStage {
    pub(in crate::canvas_wgpu::scene::pipeline::main_layers) fn join_sun(
        &self,
        source: &mut String,
    ) -> bool {
        if self.sun_slots == 0
            || !study().is_empty()
            || (cfg!(debug_assertions)
                && ["XOR_RENDER_HDR_STUDY", "XOR_RENDER_SPLIT_SUN"]
                    .iter()
                    .any(|key| std::env::var_os(key).is_some()))
        {
            return false;
        }
        join(source, self.neutral_rgb);
        true
    }
}

impl MainLayerStage {
    pub(in crate::canvas_wgpu::scene::pipeline::main_layers) fn sun_pipelines(
        &self,
        device: &wgpu::Device,
        p: &ScenePipelines,
        material: &wgpu::BindGroupLayout,
        lighting: &wgpu::BindGroupLayout,
        joined: Option<&wgpu::ShaderModule>,
    ) -> Option<SurfacePipelines> {
        if self.sun_slots == 0 {
            return None;
        }
        let draw = visibility::raster::draw_layout(device);
        let pl = pipeline_layout(device, p, 0, material, lighting, Some(&draw));
        if let Some(module) = joined {
            return Some(SurfacePipelines::joined_sun(
                device,
                module,
                &pl,
                self.sun_slots,
            ));
        }
        let source =
            super::super::untextured::compose(p.builtin_source.as_ref().unwrap().to_string(), true);
        let source = independent(source, &study(), self.neutral_rgb);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Xor opaque sunlight"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        Some(SurfacePipelines::for_layer(
            device,
            &shader,
            &pl,
            true,
            false,
            1,
            true,
            self.sun_slots,
        ))
    }
}

#[test]
fn both_entries_share_bindings() {
    use crate::canvas_wgpu::scene::{alpha_coverage, fog, pipeline};
    let source = pipeline::shader_source_with_material_quality(
        true,
        true,
        false,
        crate::production::SpecularAaMode::Geometric,
    );
    for neutral in [false, true] {
        let mut base = super::super::untextured::compose(
            fog::source::finalize(&alpha_coverage::source::compose(&source, true)),
            true,
        );
        join(&mut base, neutral);
        let module = wgpu::naga::front::wgsl::parse_str(&base).unwrap();
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
        for name in ["vs_scene_visible", "fs_scene", "vs_sun", "fs_sun"] {
            assert_eq!(
                module
                    .entry_points
                    .iter()
                    .filter(|e| e.name == name)
                    .count(),
                1
            );
        }
    }
}
