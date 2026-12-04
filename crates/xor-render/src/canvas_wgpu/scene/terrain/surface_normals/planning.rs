//! 细法线与对象矩阵统一纯准入；同源纹理只收费一次，旧帧的活租约不退役。
use super::{
    NormalBindingKey, NormalBindingOwner, NormalSourceKey, NormalTextureOwner,
    SURFACE_UNIFORM_BYTES, SurfaceTransform, source,
};
use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::{ResourceBudget, ResourceLease},
    scene::{materials::budget_error, textures::MipUploadPlan},
    uploads::FrameUploads,
};
use crate::production::RenderMeshAsset;
use std::{collections::HashMap, sync::Arc};

pub(in crate::canvas_wgpu::scene) struct NormalRequest<'a> {
    pub key: NormalBindingKey,
    pub dimensions: [u32; 2],
    pub mesh: &'a RenderMeshAsset,
    pub transform: SurfaceTransform,
    pub ready: Option<Arc<NormalBindingOwner>>,
}
enum TextureAdmission {
    Ready(Arc<NormalTextureOwner>),
    Reserved {
        dimensions: [u32; 2],
        data: Arc<[u8]>,
        lease: ResourceLease,
    },
}
enum BindingAdmission {
    Ready(Arc<NormalBindingOwner>),
    Reserved {
        transform: SurfaceTransform,
        lease: ResourceLease,
    },
}
#[derive(Default)]
pub(in crate::canvas_wgpu) struct NormalPlan {
    textures: HashMap<NormalSourceKey, TextureAdmission>,
    bindings: HashMap<NormalBindingKey, BindingAdmission>,
    staging: u64,
}
pub(in crate::canvas_wgpu::scene) struct NormalCommit {
    pub owners: HashMap<NormalBindingKey, Arc<NormalBindingOwner>>,
    pub matrix_upload_bytes: u64,
}
impl NormalPlan {
    pub(in crate::canvas_wgpu::scene) fn plan(
        requests: Vec<NormalRequest<'_>>,
        budget: &ResourceBudget,
        texture_budget: &ResourceBudget,
        limits: &wgpu::Limits,
        cpu_limit: u64,
    ) -> Result<Self, CanvasRenderError> {
        if limits.max_uniform_buffer_binding_size < SURFACE_UNIFORM_BYTES
            || limits.max_buffer_size < SURFACE_UNIFORM_BYTES
        {
            return Err(source::invalid());
        }
        let mut plan = Self::default();
        let mut cold_bytes = 0_u64;
        for request in &requests {
            if request.key.source.surface_version != super::SURFACE_VERSION
                || request.transform.iter().flatten().any(|v| !v.is_finite())
            {
                return Err(source::invalid());
            }
            if let Some(ready) = &request.ready {
                if ready.texture.key != request.key.source {
                    return Err(source::invalid());
                }
                plan.textures
                    .entry(request.key.source.clone())
                    .or_insert_with(|| TextureAdmission::Ready(ready.texture.clone()));
            }
        }
        for request in requests {
            if plan.bindings.contains_key(&request.key) {
                continue;
            }
            if !plan.textures.contains_key(&request.key.source) {
                let bytes = u64::from(request.dimensions[0])
                    .checked_mul(u64::from(request.dimensions[1]))
                    .and_then(|n| n.checked_mul(16))
                    .ok_or_else(source::invalid)?;
                cold_bytes = cold_bytes.checked_add(bytes).ok_or_else(source::invalid)?;
                if cold_bytes > cpu_limit {
                    return Err(source::invalid());
                }
                let max_chunk = limits.max_buffer_size.min(16 * 1024 * 1024) / 4 * 4;
                let upload = MipUploadPlan::new_with_format(
                    request.dimensions,
                    0,
                    bytes,
                    limits,
                    max_chunk,
                    wgpu::TextureFormat::Rgba32Float,
                )?;
                plan.staging = plan
                    .staging
                    .checked_add(upload.staging_bytes)
                    .ok_or_else(source::invalid)?;
                let lease = reserve(texture_budget, bytes)?;
                let data = source::payload(request.mesh, request.dimensions, bytes)?;
                plan.textures.insert(
                    request.key.source.clone(),
                    TextureAdmission::Reserved {
                        dimensions: request.dimensions,
                        data,
                        lease,
                    },
                );
            }
            let admission = match request.ready {
                Some(owner) if same_transform(&owner.transform, &request.transform) => {
                    BindingAdmission::Ready(owner)
                }
                _ => BindingAdmission::Reserved {
                    transform: request.transform,
                    lease: reserve(budget, SURFACE_UNIFORM_BYTES)?,
                },
            };
            plan.bindings.insert(request.key, admission);
        }
        Ok(plan)
    }
    pub(in crate::canvas_wgpu) fn staging_bytes(&self) -> u64 {
        self.staging
    }
    pub(in crate::canvas_wgpu::scene) fn commit(
        self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
    ) -> NormalCommit {
        let textures: HashMap<_, _> = self
            .textures
            .into_iter()
            .map(|(key, admission)| {
                let texture = match admission {
                    TextureAdmission::Ready(owner) => owner,
                    TextureAdmission::Reserved {
                        dimensions,
                        data,
                        lease,
                    } => NormalTextureOwner::create(
                        device,
                        key.clone(),
                        dimensions,
                        lease,
                        &data,
                        encoder,
                        uploads,
                    ),
                };
                (key, texture)
            })
            .collect();
        let mut matrix_upload_bytes = 0;
        let owners = self
            .bindings
            .into_iter()
            .map(|(key, admission)| {
                let owner = match admission {
                    BindingAdmission::Ready(owner) => owner,
                    BindingAdmission::Reserved { transform, lease } => {
                        matrix_upload_bytes += SURFACE_UNIFORM_BYTES;
                        NormalBindingOwner::create(
                            device,
                            textures[&key.source].clone(),
                            transform,
                            lease,
                        )
                    }
                };
                (key, owner)
            })
            .collect();
        NormalCommit {
            owners,
            matrix_upload_bytes,
        }
    }
}
fn reserve(budget: &ResourceBudget, bytes: u64) -> Result<ResourceLease, CanvasRenderError> {
    budget
        .reserve(bytes)
        .map_err(|e| budget_error(e, bytes))?
        .lease(bytes)
        .map_err(|e| budget_error(e, bytes))
}
pub(super) fn same_transform(a: &SurfaceTransform, b: &SurfaceTransform) -> bool {
    a.iter()
        .flatten()
        .zip(b.iter().flatten())
        .all(|(a, b)| a.to_bits() == b.to_bits())
}
