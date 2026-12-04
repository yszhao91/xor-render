//! 资源候选共享原resident和上传账本，全部reserve后才创建实际Texture/View/Sampler。
use super::{
    super::{
        request::{BoundResource, RequestShape},
        types::*,
        ComputeError as E,
    },
    shape::ImageShapes,
};
use crate::canvas_wgpu::{
    resource_budget::ResourceLease,
    uploads::{DeferredStaging, DeferredStagingPlan},
    WgpuCanvasRenderer,
};
use std::sync::{Arc, Mutex};
pub(in crate::canvas_wgpu::compute) struct TextureOwner {
    pub texture: wgpu::Texture,
    pub lease: ResourceLease,
}
pub(in crate::canvas_wgpu::compute) struct ImageUpload {
    pub texture: usize,
    pub mip: u32,
    pub extent: wgpu::Extent3d,
    pub pitch: u32,
    pub staging: Arc<Mutex<DeferredStaging>>,
}
pub(in crate::canvas_wgpu::compute) struct ImageOwners {
    pub textures: Vec<TextureOwner>,
    pub views: Vec<wgpu::TextureView>,
    pub samplers: Vec<wgpu::Sampler>,
    pub uploads: Vec<ImageUpload>,
}
#[derive(Default)]
pub(in crate::canvas_wgpu::compute) struct ImageReservations {
    pub leases: Vec<ResourceLease>,
    pub uploads: Vec<Vec<DeferredStagingPlan>>,
}
impl ImageReservations {
    pub fn reserve(renderer: &WgpuCanvasRenderer, shapes: &ImageShapes) -> Result<Self, E> {
        let mut out = Self::default();
        out.leases
            .try_reserve_exact(shapes.textures.len())
            .map_err(|_| E::Invalid("Texture票据目录分配失败".into()))?;
        out.uploads
            .try_reserve_exact(shapes.textures.len())
            .map_err(|_| E::Invalid("Texture上传票据目录分配失败".into()))?;
        if shapes.textures.is_empty() {
            return Ok(out);
        }
        let mut total = renderer
            .scene
            .compute_texture_budget()
            .reserve(shapes.bytes)?;
        for t in &shapes.textures {
            out.leases.push(total.lease(t.bytes)?);
            let mut uploads = Vec::new();
            uploads
                .try_reserve_exact(t.mips.len())
                .map_err(|_| E::Invalid("mip上传计划目录分配失败".into()))?;
            for m in &t.mips {
                uploads.push(renderer.upload_pool.plan_deferred(m.upload_bytes)?);
            }
            out.uploads.push(uploads);
        }
        Ok(out)
    }
    pub fn create(
        self,
        device: &wgpu::Device,
        shape: &RequestShape,
        r: &ComputeDispatchRequest,
        program: &super::super::owner::ProgramOwner,
    ) -> ImageOwners {
        let mut textures = Vec::new();
        let mut uploads = Vec::new();
        for (i, ((t, lease), plans)) in shape
            .images
            .textures
            .iter()
            .zip(self.leases)
            .zip(self.uploads)
            .enumerate()
        {
            let mut usage = wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC;
            for (b, meta) in shape.bindings.iter().zip(&program.bindings) {
                if matches!(b.resource,BoundResource::Texture{index,..}if index==i) {
                    usage |= if matches!(meta.ty, Some(wgpu::BindingType::StorageTexture { .. })) {
                        wgpu::TextureUsages::STORAGE_BINDING
                    } else {
                        wgpu::TextureUsages::TEXTURE_BINDING
                    };
                }
            }
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Xor author Compute versioned texture"),
                size: extent(t.extent),
                mip_level_count: t.mips.len() as u32,
                sample_count: 1,
                dimension: match t.dimension {
                    ComputeTextureDimension::D2 => wgpu::TextureDimension::D2,
                    ComputeTextureDimension::D3 => wgpu::TextureDimension::D3,
                },
                format: t.format.gpu(),
                usage,
                view_formats: &[],
            });
            for (level, (m, plan)) in t.mips.iter().zip(plans).enumerate() {
                let mut staging = plan.commit(device);
                staging.initialize_rows(
                    &r.textures[t.input].mips[level],
                    m.row,
                    m.pitch,
                    u64::from(m.extent[1]) * u64::from(m.extent[2]),
                );
                uploads.push(ImageUpload {
                    texture: i,
                    mip: level as u32,
                    extent: extent(m.extent),
                    pitch: m.pitch,
                    staging: Arc::new(Mutex::new(staging)),
                });
            }
            textures.push(TextureOwner { texture, lease });
        }
        let mut views = Vec::new();
        for (b, meta) in shape.bindings.iter().zip(&program.bindings) {
            if let BoundResource::Texture { index, view, .. } = b.resource {
                let usage = if matches!(meta.ty, Some(wgpu::BindingType::StorageTexture { .. })) {
                    wgpu::TextureUsages::STORAGE_BINDING
                } else {
                    wgpu::TextureUsages::TEXTURE_BINDING
                };
                views.push(super::view::create(&textures[index].texture, view, usage));
            }
        }
        let samplers = shape
            .images
            .samplers
            .iter()
            .map(|i| super::sampler::create(device, &r.samplers[*i]))
            .collect();
        ImageOwners {
            textures,
            views,
            samplers,
            uploads,
        }
    }
}
pub(in crate::canvas_wgpu::compute) fn extent(v: [u32; 3]) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width: v[0],
        height: v[1],
        depth_or_array_layers: v[2],
    }
}
