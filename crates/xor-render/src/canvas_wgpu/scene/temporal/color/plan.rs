//! 后端纯准入后用真票据建立颜色图目录；直到commit不创建任何Texture或Buffer。
use super::super::snapshot::OwnedBuffer;
use super::{
    bindings::TemporalColorBindingsSnapshot,
    budget::{ColorLayout, ColorLeases},
    owner::{ColorCandidate, ColorSnapshot, OwnedColorTexture},
};
use crate::{
    canvas_wgpu::{
        CanvasRenderError,
        resource_budget::ResourceBudget,
        uploads::{DeferredStagingPlan, FrameUploads},
        views::FrameViewsPlan,
    },
    production::{
        TemporalColorGraphFormat as F, TemporalColorGraphLayout, TemporalColorGraphTexture,
        TemporalGraphBuffer, TemporalGraphBufferUsage,
    },
};
use std::sync::{Arc, atomic::AtomicBool};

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
        let snapshot = ColorSnapshot {
            surfaces: candidate,
            epoch: self.epoch,
            extent: self.layout.extent,
        };
        let bindings = TemporalColorBindingsSnapshot {
            clouds: self.graph.clouds,
            inputs,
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
