//! 实际请求Device的提前门禁；弱Attributes设备不能以零速度冒充完整刚体运动。
use super::super::ScenePipelines;
use crate::{canvas::CanvasAuxiliaryOutputs, canvas_wgpu::CanvasRenderError};

pub(super) fn validate(
    device: &wgpu::Device,
    pipelines: &ScenePipelines,
    outputs: CanvasAuxiliaryOutputs,
) -> Result<(), CanvasRenderError> {
    validate_limits(
        &device.limits(),
        pipelines.storage_instances,
        pipelines.visible.is_some(),
        outputs,
    )
}

pub(super) fn validate_limits(
    limits: &wgpu::Limits,
    storage_instances: bool,
    visible: bool,
    outputs: CanvasAuxiliaryOutputs,
) -> Result<(), CanvasRenderError> {
    if !outputs.motion_vectors {
        return Ok(());
    }
    // 四对象表、可见列表、可选ID，加独立previous和当前LOD selected；最多八槽。
    let storage = if storage_instances {
        4 + u32::from(visible) + u32::from(outputs.object_id) + 2
    } else {
        2
    };
    // uniform限制按两stage实际最大值：Storage是VS三，Attributes的FS四。
    let uniforms = if storage_instances {
        2 + u32::from(visible)
    } else {
        5
    };
    let bytes_per_sample = resolve_bytes_per_sample(outputs);
    for (limit, required, available) in [
        (
            "max_storage_buffers_per_shader_stage",
            u64::from(storage),
            u64::from(limits.max_storage_buffers_per_shader_stage),
        ),
        (
            "max_bindings_per_bind_group",
            13,
            u64::from(limits.max_bindings_per_bind_group),
        ),
        (
            "max_uniform_buffers_per_shader_stage",
            u64::from(uniforms.max(3)),
            u64::from(limits.max_uniform_buffers_per_shader_stage),
        ),
        (
            "max_dynamic_uniform_buffers_per_pipeline_layout",
            u64::from(2 + u32::from(visible)),
            u64::from(limits.max_dynamic_uniform_buffers_per_pipeline_layout),
        ),
        (
            "max_inter_stage_shader_variables",
            12,
            u64::from(limits.max_inter_stage_shader_variables),
        ),
        (
            "max_color_attachment_bytes_per_sample",
            u64::from(bytes_per_sample),
            u64::from(limits.max_color_attachment_bytes_per_sample),
        ),
        (
            "max_color_attachments",
            4,
            u64::from(limits.max_color_attachments),
        ),
    ] {
        if available < required {
            return Err(CanvasRenderError::UnsupportedMotionVectors {
                limit,
                required,
                available,
            });
        }
    }
    Ok(())
}

fn resolve_bytes_per_sample(outputs: CanvasAuxiliaryOutputs) -> u32 {
    // 与wgpu29公开格式成本/分量对齐同源；源MRT的成本不高于解析MRT。
    [
        outputs.depth.then_some(wgpu::TextureFormat::R32Float),
        outputs
            .normal_roughness
            .then_some(wgpu::TextureFormat::Rgba16Float),
        outputs.object_id.then_some(wgpu::TextureFormat::R32Uint),
        Some(wgpu::TextureFormat::Rgba16Float),
    ]
    .into_iter()
    .flatten()
    .fold(0, |bytes: u32, format| {
        bytes.next_multiple_of(
            format
                .target_component_alignment()
                .expect("固定格式须可作颜色附件"),
        ) + format
            .target_pixel_byte_cost()
            .expect("固定格式须有实际sample成本")
    })
}

impl super::super::SceneRenderer {
    /// trackedContext的真实VERTEX_STORAGE在任何帧资源/Pool更新前准入。
    pub(in crate::canvas_wgpu) fn validate_motion_admission(
        &self,
        device: &wgpu::Device,
        views: &crate::canvas_wgpu::views::FrameViewsPlan,
        vertex_storage: bool,
    ) -> Result<(), CanvasRenderError> {
        let outputs = views.auxiliary_outputs();
        if !outputs.motion_vectors {
            return Ok(());
        }
        if !vertex_storage {
            return Err(CanvasRenderError::UnsupportedMotionVectors {
                limit: "VERTEX_STORAGE",
                required: 1,
                available: 0,
            });
        }
        validate(device, &self.pipelines, outputs)?;
        super::temporal_limits::validate(
            &device.limits(),
            outputs,
            views.views().iter().any(|v| v.temporal_aa),
        )
    }
}
