//! 后端纯准入后用真票据建立颜色图目录；直到commit不创建任何Texture或Buffer。
use super::super::snapshot::OwnedBuffer;
use super::{
    bindings::TemporalColorBindingsSnapshot,
    budget::{ColorLayout, ColorLeases},
    owner::{ColorCandidate, ColorSnapshot, OwnedColorTexture},
};
use crate::{
    canvas_wgpu::{
        resource_budget::ResourceBudget,
        uploads::{DeferredStagingPlan, FrameUploads},
        views::FrameViewsPlan,
        CanvasRenderError,
    },
    production::{
        TemporalColorGraphFormat as F, TemporalColorGraphLayout, TemporalColorGraphTexture,
        TemporalGraphBuffer, TemporalGraphBufferUsage,
    },
};
use std::sync::{atomic::AtomicBool, Arc};

pub(in crate::canvas_wgpu::scene::temporal) struct TemporalColorPlan {
    layout: ColorLayout,
    leases: ColorLeases,
    staging: DeferredStagingPlan,
    epoch: u64,
    graph: Arc<TemporalColorGraphLayout>,
}
impl TemporalColorPlan {
    pub(in crate::canvas_wgpu::scene::temporal) fn plan(
        device: &wgpu::Device,
        uploads: &FrameUploads<'_>,
        views: &FrameViewsPlan,
        input: super::TemporalColorInputs,
        epoch: u64,
        budget: &ResourceBudget,
        pool: &mut crate::canvas_wgpu::scene::targets::AttachmentPool,
    ) -> Result<Option<Self>, CanvasRenderError> {
        let mask = views
            .views()
            .iter()
            .filter(|view| view.temporal_aa)
            .fold(0u32, |mask, view| mask | (1u32 << view.output_slot));
        if mask == 0 {
            return Ok(None);
        }
        let layout = ColorLayout::new(&device.limits(), input.host_extent)?;
        // 额外历史按本帧真实云通道准入。实验开关不改变无云及多视图预算。
        let layout = if input.cloud.is_some() && super::transport::enabled() {
            layout.with_transport()
        } else {
            layout
        };
        let leases = ColorLeases::admit(layout, budget, pool)?;
        let staging = uploads.plan_deferred(layout.view_bytes)?;
        let descriptor = |row: &[crate::canvas_wgpu::resource_budget::ResourceLease; 4]| {
            std::array::from_fn(|index| TemporalColorGraphTexture {
                allocation_id: row[index].id(),
                logical_bytes: row[index].bytes(),
                extent: layout.extent,
                format: [F::Rgba16Float, F::R32Float, F::R32Uint, F::R8Unorm][index],
            })
        };
        let mut graph = TemporalColorGraphLayout::new(
            mask,
            descriptor(&leases.input),
            descriptor(&leases.candidate),
            TemporalGraphBuffer {
                allocation_id: leases.uniform.id(),
                logical_bytes: leases.uniform.bytes(),
                usage: TemporalGraphBufferUsage::UniformCopyDestination,
            },
        )
        .map_err(|error| CanvasRenderError::ProgramPreparationFailed {
            stage: "纯TAA全活图目录",
            reason: error.to_string(),
        })?;
        graph.clouds = input.cloud.is_some();
        if let (Some(pair), Some((extent, logical_bytes))) = (&leases.transport, layout.transport) {
            graph.transport = Some(pair.each_ref().map(|lease| TemporalColorGraphTexture {
                allocation_id: lease.id(),
                extent,
                logical_bytes,
                format: F::Rgba16Float,
            }));
        }
        Ok(Some(Self {
            layout,
            leases,
            staging,
            epoch,
            graph: Arc::new(graph),
        }))
    }
    pub(in crate::canvas_wgpu::scene::temporal) fn graph(&self) -> &Arc<TemporalColorGraphLayout> {
        &self.graph
    }
    pub(in crate::canvas_wgpu::scene::temporal) fn resource_leases(
        &self,
    ) -> Vec<crate::canvas_wgpu::resource_budget::ResourceLease> {
        self.leases
            .input
            .iter()
            .chain(&self.leases.candidate)
            .chain(self.leases.transport.iter().flatten())
            .chain(std::iter::once(&self.leases.uniform))
            .cloned()
            .collect()
    }
    pub(in crate::canvas_wgpu::scene::temporal) fn commit(
        self,
        device: &wgpu::Device,
    ) -> (ColorSnapshot, ColorCandidate) {
        let formats = [
            wgpu::TextureFormat::Rgba16Float,
            wgpu::TextureFormat::R32Float,
            wgpu::TextureFormat::R32Uint,
            wgpu::TextureFormat::R8Unorm,
        ];
        let candidate: [OwnedColorTexture; 4] = self
            .leases
            .candidate
            .into_iter()
            .enumerate()
            .map(|(index, lease)| {
                OwnedColorTexture::new(
                    device,
                    self.layout.extent,
                    formats[index],
                    lease,
                    index == 0,
                )
            })
            .collect::<Vec<_>>()
            .try_into()
            .unwrap();
        let inputs: [OwnedColorTexture; 4] = self
            .leases
            .input
            .into_iter()
            .enumerate()
            .map(|(index, lease)| {
                OwnedColorTexture::new(device, self.layout.extent, formats[index], lease, false)
            })
            .collect::<Vec<_>>()
            .try_into()
            .unwrap();
        let transport = self.leases.transport.map(|[read, write]| {
            let extent = self.layout.transport.unwrap().0;
            [
                OwnedColorTexture::new(device, extent, formats[0], read, false),
                OwnedColorTexture::new(device, extent, formats[0], write, true),
            ]
        });
        let snapshot = ColorSnapshot {
            transport: transport.as_ref().map(|pair| pair[1].clone()),
            traced: false,
            surfaces: candidate,
            epoch: self.epoch,
            extent: self.layout.extent,
        };
        let bindings = TemporalColorBindingsSnapshot {
            clouds: self.graph.clouds,
            cloud_slot: self.graph.active_view_mask().trailing_zeros(),
            inputs,
            transport,
            output: snapshot.surfaces[0].clone(),
            uniform: OwnedBuffer::new(
                device,
                "Xor TAA late256 uniforms",
                self.leases.uniform,
                wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            ),
            stride: self.layout.view_stride,
        };
        (
            snapshot,
            ColorCandidate {
                bindings,
                staging: Some(self.staging.commit(device)),
                layout: self.layout,
                resolved: AtomicBool::new(false),
                copied: false,
            },
        )
    }
}
