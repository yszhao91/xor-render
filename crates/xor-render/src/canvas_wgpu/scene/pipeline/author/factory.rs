//! 原有限族共用一个PSO构造核；Control只切源码/材质布局，不复制位置或PBR算法。
use super::{AuthorFamily, AuthorProgramOwner, SurfacePipelines, TransparentPipelines};
use crate::canvas_wgpu::{
    scene::material_programs::{ProgramConsumer, ProgramShaderPatch},
    CanvasRenderError,
};
use std::sync::Arc;
pub(super) struct PreparedFamily {
    resource_key: usize,
    surface: SurfacePipelines,
    transparent: Option<TransparentPipelines>,
    material_layout: wgpu::BindGroupLayout,
}
pub(super) fn prepare(
    device: &wgpu::Device,
    p: &super::super::ScenePipelines,
    program: &xor_asset::CompiledMaterialProgram,
    group: super::AuthorVariantKey,
    patch: ProgramShaderPatch,
    missing: &[super::AuthorVariantKey],
) -> Result<Vec<(super::AuthorVariantKey, PreparedFamily)>, CanvasRenderError> {
    let k = group.family;
    let resource_key = resource_key(k, program);
    let source = super::super::source_surface_layers::compose_with_lightmaps(
        p.storage_instances,
        p.environment_flavor != super::super::EnvironmentPipelineFlavor::LegacyModes,
        p.shadow_cascades,
        p.material_quality,
        (k & 7) as u8,
        k & 8 != 0,
        k & 16 != 0,
        k & 32 != 0,
        k & 64 != 0,
        k & 128 != 0,
    );
    let source = super::super::super::material_programs::append_sampling_bindings(
        source,
        (resource_key & !k & 15) as u8,
    );
    let source = patch.apply(source, ProgramConsumer::Main, p.storage_instances)?;
    let source = source.map_host(|host| {
        let host = if k & 256 != 0 {
            super::super::super::wind::shader::compose(host)
        } else {
            host
        };
        crate::canvas_wgpu::scene::pipeline::finalize_surface_source(
            device,
            &crate::canvas_wgpu::scene::fog::source::finalize(&host),
        )
    });
    #[cfg(test)]
    let observation_group = crate::canvas_wgpu::scene::program_preparation::test_observation::group(
        || {
            serde_json::json!({
                "consumer":"Main","program_digest":program.digest(),"native":program.as_wgsl().is_some(),
                "storage":p.storage_instances,"wind":k&256!=0,"dynamic":null,"taa":null,
                "family":k,"resource_family":resource_key,"controlled":group.controlled,
                "missing_keys":missing.iter().map(|v|serde_json::json!({"raster":v.raster,"role":format!("{:?}",v.role)})).collect::<Vec<_>>()
            })
        },
    );
    #[cfg(test)]
    let source = source.with_test_observation(observation_group);
    let shader_source = source.into_gpu(Some(program), p.shader_target)?;
    #[cfg(test)]
    let observation = crate::canvas_wgpu::scene::program_preparation::test_observation::begin_api(
        "module",
        observation_group,
        || serde_json::json!({"consumer":"Main","program_digest":program.digest()}),
    );
    // 最后一个可信文本变换之后才链接作者IR；同粗group仍只建一个Shader供实际缺槽。
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Xor author material graph finite family"),
        source: shader_source,
    });
    #[cfg(test)]
    crate::canvas_wgpu::scene::program_preparation::test_observation::finish(
        observation,
        true,
        || serde_json::json!({"shader":crate::canvas_wgpu::scene::program_preparation::test_observation::shader(&shader)}),
    );
    let stats = p.material_quality == crate::production::SpecularAaMode::GeometricAndTexture;
    let material_layout = if group.controlled {
        super::super::main_layers::bindings::controlled_material_layout(device, stats, resource_key)
    } else {
        super::super::main_layers::bindings::material_layout(device, stats, resource_key)
    };
    let lighting_layout = super::super::lighting_layout::lighting_layout_with_reflection_probes(
        device,
        p.environment_flavor,
        p.shadow_cascades,
        k & 8 != 0,
        k & 16 != 0,
        k & 32 != 0,
        k & 64 != 0,
    );
    let layout = super::super::main_layers::preparation::pipeline_layout(
        device,
        p,
        k,
        &material_layout,
        &lighting_layout,
        None,
    );
    let legacy = p.environment_flavor == super::super::EnvironmentPipelineFlavor::LegacyModes;
    let visible_layout = missing
        .iter()
        .any(|key| key.role == super::AuthorRasterRole::Visible)
        .then(|| {
            let draw = crate::canvas_wgpu::scene::visibility::raster::draw_layout(device);
            super::super::main_layers::preparation::pipeline_layout(
                device,
                p,
                k,
                &material_layout,
                &lighting_layout,
                Some(&draw),
            )
        });
    Ok(missing
        .iter()
        .map(|key| {
            let transparent = key.role == super::AuthorRasterRole::Transparent;
            let visible = key.role == super::AuthorRasterRole::Visible;
            let actual_layout = if visible {
                visible_layout.as_ref().expect("实际Visible布局")
            } else {
                &layout
            };
            let surface = if transparent {
                SurfacePipelines::empty(legacy)
            } else {
                SurfacePipelines::single(
                    device,
                    &shader,
                    actual_layout,
                    key.raster,
                    visible,
                    legacy,
                    p.surface_sample_count(),
                )
            };
            let transparent = transparent.then(|| {
                TransparentPipelines::single(
                    device,
                    &shader,
                    &layout,
                    key.raster,
                    legacy,
                    p.surface_sample_count(),
                )
            });
            (
                *key,
                PreparedFamily {
                    resource_key,
                    surface,
                    transparent,
                    material_layout: material_layout.clone(),
                },
            )
        })
        .collect())
}

impl PreparedFamily {
    pub(super) fn handles(&self) -> Vec<wgpu::RenderPipeline> {
        let mut handles = self.surface.handles();
        if let Some(transparent) = &self.transparent {
            handles.extend(transparent.handles());
        }
        handles
    }
    pub(super) fn publish(self, owner: Arc<AuthorProgramOwner>) -> Arc<AuthorFamily> {
        Arc::new(AuthorFamily {
            resource_key: self.resource_key,
            surface: self.surface,
            transparent: self.transparent,
            material_layout: self.material_layout,
            owner,
        })
    }
}
pub(super) fn available_slots(k: usize) -> u16 {
    31 | if k & 1 != 0 { 7 << 5 } else { 0 }
        | if k & 2 != 0 { 3 << 8 } else { 0 }
        | if k & 4 != 0 { 3 << 10 } else { 0 }
        | if k & 8 != 0 { 7 << 12 } else { 0 }
}

/// 渲染bit4只决定屏幕透射；语义采样可以单独补原group1资源，不能占用visible group3。
pub(super) fn resource_key(k: usize, program: &xor_asset::CompiledMaterialProgram) -> usize {
    let mask = program.texture_mask();
    k | if mask & (7 << 5) != 0 { 1 } else { 0 }
        | if mask & (3 << 8) != 0 { 2 } else { 0 }
        | if mask & (3 << 10) != 0 { 4 } else { 0 }
        | if mask & (7 << 12) != 0 { 8 } else { 0 }
}
