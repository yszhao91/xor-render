//! 所有未来buffer/小暂存提前完整准入；不会提交时才借额度。
use super::{ParticleState, abi, owner::OwnedBuffer};
use crate::{
    canvas::RenderCanvasProfile,
    canvas_scene::*,
    canvas_wgpu::{
        CanvasRenderError,
        resource_budget::{ResourceBudget, ResourceLease},
        uploads::{DeferredStagingPlan, FrameUploads},
        views::FrameViewsPlan,
    },
};
use std::sync::Arc;
/// 原场景、视图和宿主时钟的借用输入；雾为同版只读派生值，不持作者状态。
pub(in crate::canvas_wgpu::scene) struct ParticlePlanInputs<'a> {
    pub scene: &'a CanvasSceneSnapshot,
    pub views: &'a FrameViewsPlan,
    pub time: f64,
    pub fog: super::super::fog::FogUniform,
}
pub(in crate::canvas_wgpu) struct PlannedEmitter {
    pub emitter: CanvasParticleEmitter,
    pub leases: [ResourceLease; 6],
    pub stride: u64,
    pub staging: DeferredStagingPlan,
    pub fog: super::super::fog::FogUniform,
}
pub(in crate::canvas_wgpu) enum ParticleFramePlan {
    NoRender,
    Render {
        emitters: Vec<PlannedEmitter>,
        time: f64,
    },
}
pub(in crate::canvas_wgpu) fn invalid(id: &str, reason: &'static str) -> CanvasRenderError {
    CanvasRenderError::InvalidParticleEmitter {
        emitter_id: id.into(),
        reason: reason.into(),
    }
}
impl ParticleState {
    pub(in crate::canvas_wgpu) fn plan(
        &self,
        device: &wgpu::Device,
        inputs: ParticlePlanInputs<'_>,
        uploads: &FrameUploads<'_>,
        budgets: (&ResourceBudget, &ResourceBudget),
    ) -> Result<ParticleFramePlan, CanvasRenderError> {
        let ParticlePlanInputs {
            scene,
            views,
            time,
            fog,
        } = inputs;
        let (tables, targets) = budgets;
        validate_particle_emitters(&scene.particle_emitters).map_err(|e| invalid("", e.0))?;
        if !time.is_finite() || time < 0.0 {
            return Err(invalid("", "宿主模拟时间必须有限且非负"));
        }
        if !views
            .views()
            .iter()
            .any(|v| v.profile != RenderCanvasProfile::Cad)
        {
            return Ok(ParticleFramePlan::NoRender);
        }
        let demanded = scene
            .particle_emitters
            .iter()
            .filter(|e| {
                views.views().iter().any(|v| {
                    v.profile != RenderCanvasProfile::Cad && v.cull_mask & e.layers.bits() != 0
                })
            })
            .collect::<Vec<_>>();
        if !demanded.is_empty() {
            validate_limits(&device.limits(), &demanded)?;
        }
        let alignment = u64::from(device.limits().min_uniform_buffer_offset_alignment);
        if alignment == 0 || !alignment.is_power_of_two() {
            return Err(invalid("", "粒子Uniform对齐无效"));
        }
        let stride = abi::VIEW_BYTES.div_ceil(alignment) * alignment;
        if !demanded.is_empty() && stride * 16 > device.limits().max_buffer_size {
            return Err(CanvasRenderError::SceneBufferCapacityExceeded {
                resource: "粒子同版16view Uniform银行",
                required_bytes: stride * 16,
                max_bytes: device.limits().max_buffer_size,
            });
        }
        let table_bytes = demanded
            .iter()
            .try_fold(0u64, |n, e| {
                n.checked_add(u64::from(e.parameters.capacity) * 132 + 16)
            })
            .ok_or(CanvasRenderError::FrameTargetCapacityOverflow)?;
        let target_bytes = (abi::CONTROL_BYTES + stride * 16)
            .checked_mul(demanded.len() as u64)
            .ok_or(CanvasRenderError::FrameTargetCapacityOverflow)?;
        let reserve = |budget: &ResourceBudget, bytes| {
            budget
                .reserve(bytes)
                .map_err(|_| CanvasRenderError::GpuResourceBudgetExceeded {
                    resource: "粒子原账本candidate+input+实际UB",
                    requested_bytes: bytes,
                    reserved_bytes: budget.used_bytes(),
                    max_bytes: budget.limit_bytes(),
                })
        };
        let mut table = reserve(tables, table_bytes)?;
        let mut target = reserve(targets, target_bytes)?;
        let mut emitters = Vec::with_capacity(demanded.len());
        for e in demanded {
            let c = u64::from(e.parameters.capacity);
            let leases = [
                table.lease(c * 64).expect("整批已准入"),
                table.lease(c * 64).expect("整批已准入"),
                table.lease(c * 4).expect("整批已准入"),
                table.lease(16).expect("整批已准入"),
                target.lease(96).expect("整批已准入"),
                target.lease(stride * 16).expect("整批已准入"),
            ];
            emitters.push(PlannedEmitter {
                emitter: e.clone(),
                fog,
                leases,
                stride,
                staging: uploads.plan_deferred(96)?,
            });
        }
        Ok(ParticleFramePlan::Render { emitters, time })
    }
}
impl ParticleFramePlan {
    pub(in crate::canvas_wgpu) fn needs_program(&self) -> bool {
        matches!(self,Self::Render {emitters,..} if !emitters.is_empty())
    }
    pub(in crate::canvas_wgpu) fn graph_layout(
        &self,
    ) -> Arc<crate::production::ParticleGraphLayout> {
        let list = match self {
            Self::NoRender => &[][..],
            Self::Render { emitters, .. } => emitters.as_slice(),
        };
        Arc::new(
            crate::production::ParticleGraphLayout::new(
                list.iter()
                    .map(|p| crate::production::ParticleGraphEmitter {
                        capacity: p.emitter.parameters.capacity,
                        buffers: std::array::from_fn(|i| crate::production::ParticleGraphBuffer {
                            allocation_id: p.leases[i].id(),
                            logical_bytes: p.leases[i].bytes(),
                        }),
                        view_stride: p.stride,
                    })
                    .collect(),
            )
            .expect("同实际预付尺寸的有界粒子目录"),
        )
    }
}
fn validate_limits(
    l: &wgpu::Limits,
    emitters: &[&CanvasParticleEmitter],
) -> Result<(), CanvasRenderError> {
    let largest = emitters
        .iter()
        .map(|e| u64::from(e.parameters.capacity) * abi::PARTICLE_BYTES)
        .max()
        .unwrap_or(0);
    for (resource, required_bytes, max_bytes) in [
        (
            "粒子Storage大小",
            largest,
            l.max_storage_buffer_binding_size,
        ),
        ("粒子Buffer容量", largest, l.max_buffer_size),
        (
            "粒子Compute Storage数",
            3,
            u64::from(l.max_storage_buffers_per_shader_stage),
        ),
        (
            "粒子Uniform大小",
            abi::VIEW_BYTES,
            l.max_uniform_buffer_binding_size,
        ),
        (
            "粒子Uniform数",
            1,
            u64::from(l.max_uniform_buffers_per_shader_stage),
        ),
        ("粒子绑定目录", 4, u64::from(l.max_bindings_per_bind_group)),
        (
            "粒子Workgroup",
            64,
            u64::from(l.max_compute_workgroup_size_x),
        ),
        (
            "粒子Workgroup invocation",
            64,
            u64::from(l.max_compute_invocations_per_workgroup),
        ),
        (
            "粒子DispatchX",
            largest.div_ceil(64 * 64),
            u64::from(l.max_compute_workgroups_per_dimension),
        ),
        (
            "粒子软深度采样",
            1,
            u64::from(l.max_sampled_textures_per_shader_stage),
        ),
    ] {
        if required_bytes > max_bytes {
            return Err(CanvasRenderError::SceneBufferCapacityExceeded {
                resource,
                required_bytes,
                max_bytes,
            });
        }
    }
    Ok(())
}
pub(super) fn create(
    device: &wgpu::Device,
    p: PlannedEmitter,
    views: &FrameViewsPlan,
) -> (
    super::owner::ParticleBuffers,
    CanvasParticleEmitter,
    crate::canvas_wgpu::uploads::DeferredStaging,
) {
    let [input, output, live, indirect, control, view] = p.leases;
    let storage =
        wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST;
    let mut data = vec![0u8; view.bytes() as usize];
    for v in views.views() {
        let offset = v.output_slot as usize * p.stride as usize;
        data[offset..offset + abi::VIEW_BYTES as usize]
            .copy_from_slice(&abi::view(&p.emitter, v, p.fog));
    }
    let args = [6u32, 0, 0, 0];
    let buffers = super::owner::ParticleBuffers {
        input: OwnedBuffer::new(device, input, storage, None),
        output: OwnedBuffer::new(device, output, storage, None),
        live: OwnedBuffer::new(device, live, storage, None),
        indirect: OwnedBuffer::new(
            device,
            indirect,
            storage | wgpu::BufferUsages::INDIRECT,
            Some(bytemuck::bytes_of(&args)),
        ),
        control: OwnedBuffer::new(
            device,
            control,
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            None,
        ),
        view: OwnedBuffer::new(device, view, wgpu::BufferUsages::UNIFORM, Some(&data)),
    };
    (buffers, p.emitter, p.staging.commit(device))
}
