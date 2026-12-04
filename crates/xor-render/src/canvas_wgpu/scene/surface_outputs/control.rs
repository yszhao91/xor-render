//! 静态Surface同样走唯一摘要稀疏构造核，Control只是variant身份的一位。
use super::{author::SurfaceAuthorDescriptor, programs::SurfaceProducerProgram};
use crate::{
    canvas::CanvasAuxiliaryOutputs,
    canvas_wgpu::scene::{material_programs::ProgramCapacityLease, ScenePipelines},
};
use std::sync::Arc;
pub(super) struct PairRequest {
    pub outputs: CanvasAuxiliaryOutputs,
    pub temporal_aa: bool,
    pub identity_layout: Option<Arc<wgpu::BindGroupLayout>>,
    pub normal: Option<SurfaceAuthorDescriptor>,
    pub capacity: Option<ProgramCapacityLease>,
}
pub(super) fn create_pair(
    device: &wgpu::Device,
    pipelines: &ScenePipelines,
    request: PairRequest,
) -> Result<SurfaceProducerProgram, crate::canvas_wgpu::CanvasRenderError> {
    super::raster::create_author(
        device,
        pipelines,
        request.outputs,
        request.temporal_aa,
        request.identity_layout,
        false,
        request
            .normal
            .map(|descriptor| super::author::SurfaceAuthorInput {
                descriptor,
                capacity: request.capacity,
            }),
    )
}
