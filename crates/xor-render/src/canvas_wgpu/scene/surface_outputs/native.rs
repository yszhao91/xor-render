//! 原共享输出的LineList变体；Main与ID同位置/图元/ReverseZ/sample_count。
use super::{
    super::{pipeline, ScenePipelines},
    programs::SurfaceProducerProgram,
};
use crate::{
    canvas::CanvasAuxiliaryOutputs,
    canvas_wgpu::{uploads::FrameUploads, CanvasRenderError},
    production::RenderWorkStats,
};
use std::sync::Arc;

pub(in crate::canvas_wgpu::scene) fn validate_outputs(
    native: bool,
    o: CanvasAuxiliaryOutputs,
    taa: bool,
) -> Result<(), CanvasRenderError> {
    if native && (o.normal_roughness || o.motion_vectors || taa) {
        return Err(CanvasRenderError::UnsupportedNativePrimitive {
            feature: "原生线首片支持真实ID/depth，normal/motion/TAA尚未接入",
        });
    }
    Ok(())
}
#[derive(Clone)]
pub(super) struct NativeLineProgram {
    pub(super) pipeline: wgpu::RenderPipeline,
    pub(super) identity_layout: Arc<wgpu::BindGroupLayout>,
}
pub(super) fn create(
    device: &wgpu::Device,
    p: &ScenePipelines,
    o: CanvasAuxiliaryOutputs,
    identity: &Arc<wgpu::BindGroupLayout>,
) -> NativeLineProgram {
    let source = super::shader::source(p, o, false);
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Xor native source identity shader"),
        source: wgpu::ShaderSource::Wgsl(
            crate::canvas_wgpu::scene::pipeline::finalize_surface_source(device, &source).into(),
        ),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Xor native source identity layout"),
        bind_group_layouts: &[
            Some(&p.uniform_layout),
            Some(&p.material_layout),
            Some(identity.as_ref()),
        ],
        immediate_size: 0,
    });
    let id_attributes = [wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Uint32,
        offset: 0,
        shader_location: 14,
    }];
    let mut buffers = pipeline::passes::vertex_buffers(device);
    if o.object_id && !p.storage_instances {
        buffers.push(wgpu::VertexBufferLayout {
            array_stride: 4,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &id_attributes,
        });
    }
    let targets = if o.object_id {
        vec![
            None,
            Some(super::raster::target(wgpu::TextureFormat::Rg16Uint)),
        ]
    } else {
        Vec::new()
    };
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Xor native source ID/depth LineList"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_surface"),
            compilation_options: Default::default(),
            buffers: &buffers,
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_native_surface"),
            compilation_options: Default::default(),
            targets: &targets,
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::LineList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(pipeline::passes::camera_depth_state(true)),
        multisample: wgpu::MultisampleState {
            count: p.surface_sample_count(),
            ..Default::default()
        },
        multiview_mask: None,
        cache: None,
    });
    NativeLineProgram {
        pipeline,
        identity_layout: identity.clone(),
    }
}
impl super::super::SceneRenderer {
    pub(super) fn draw_native_surface_outputs<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        uploads: &mut FrameUploads<'_>,
        program: &'a SurfaceProducerProgram,
        view: &crate::canvas_wgpu::views::FrameView,
    ) -> RenderWorkStats {
        if !self.mesh.has_authored_lines {
            return Default::default();
        }
        let materials = self.materials.as_ref().expect("同版实际材质库");
        pass.set_bind_group(
            0,
            self.light_binding(view.output_slot as usize).gpu(),
            &[self.view_uniforms.offset(view.output_slot)],
        );
        if let Some(empty) = &program.empty_identity {
            pass.set_bind_group(2, empty, &[]);
        } else if program.outputs.object_id {
            self.surface_identity.as_ref().unwrap().bind(pass, uploads);
        }
        pass.set_pipeline(
            program
                .native_lines
                .as_ref()
                .expect("同一原程序事务已准入Native ID/depth"),
        );
        let mut work = RenderWorkStats {
            pipeline_bind_calls: 1,
            resource_bind_calls: 2,
            ..Default::default()
        };
        if program.outputs.object_id && !self.pipelines.storage_instances {
            self.surface_identity
                .as_ref()
                .unwrap()
                .bind_slot(pass, uploads, 2);
        }
        for (batch, geometry, instances) in self.mesh.authored_line_draws() {
            if !batch.draw_domain.visible_in(view.profile) {
                continue;
            }
            pass.set_bind_group(
                1,
                materials.bind_group_with_resources(&batch.material_key, uploads),
                &[],
            );
            self.geometry_pages.bind(geometry.page, pass, uploads);
            pass.draw_indexed(geometry.edges.clone(), 0, instances.clone());
            work.resource_bind_calls += 1;
            work.geometry_page_bind_calls += 1;
            work.indexed(
                geometry.edges.end - geometry.edges.start,
                instances.end - instances.start,
                true,
            );
        }
        work
    }
}

#[cfg(test)]
mod tests;
