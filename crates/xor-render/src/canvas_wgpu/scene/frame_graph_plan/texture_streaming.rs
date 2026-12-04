//! 新片与真实journal重放合并；图缓存保同一次候选分配票据。
use super::{SceneFrameGraphPlan, SceneRenderer};
use crate::{
    canvas_wgpu::{
        CanvasRenderError, resource_budget::ResourceLease, scene::textures::TextureStreamingPlan,
        uploads::MaterialTextureReplayWrite,
    },
    production::{
        MaterialGraphTextureFormat, TextureStreamingGraphLayout, TextureStreamingGraphTexture,
    },
};
use std::sync::Arc;
impl SceneRenderer {
    /// 父级在原begin之后取replay facts；取消encoder的同域Copy仍由原journal真实重放。
    pub(in crate::canvas_wgpu) fn plan_texture_streaming_frame_graph(
        &self,
        plan: SceneFrameGraphPlan,
        streaming: &TextureStreamingPlan,
        replay: &[MaterialTextureReplayWrite],
    ) -> Result<(SceneFrameGraphPlan, Vec<ResourceLease>), CanvasRenderError> {
        let current = match &plan {
            SceneFrameGraphPlan::NoRender => {
                return Ok((plan, self.texture_streaming_graph_owners.clone()));
            }
            SceneFrameGraphPlan::Reuse => &self.graph,
            SceneFrameGraphPlan::Replace(graph) => graph,
        };
        let mut writes = Vec::new();
        let mut owners = Vec::new();
        for write in replay {
            // query严格筛MaterialTexture receipt；该封闭域只使用本Canvas同一resident预算。
            // id不得扩展到Lightmap/ENV/其它Canvas匹配；真实lease仍随日志与owners保活。
            push(
                &mut writes,
                &mut owners,
                &write.lease,
                write.extent,
                write.mip_count,
                write.format,
            )?;
        }
        for write in streaming.graph_writes() {
            push(
                &mut writes,
                &mut owners,
                &write.lease,
                write.extent,
                write.mip_count,
                write.format,
            )?;
        }
        let layout = Arc::new(TextureStreamingGraphLayout::new(writes).map_err(|_| invalid())?);
        let owners_match = self.texture_streaming_graph_owners.len() == owners.len()
            && self
                .texture_streaming_graph_owners
                .iter()
                .zip(&owners)
                .all(|(old, next)| old.same_allocation(next));
        if current.texture_streaming_layout().as_ref() == layout.as_ref() && owners_match {
            return Ok((plan, owners));
        }
        let mut config = self.config;
        config.gpu_visibility = self.visibility.is_some()
            || current.mesh_lod_state() == crate::production::MeshLodGraphState::Render;
        config.gpu_spatial_visibility = self.diagnostics.capabilities.gpu_spatial_visibility;
        config.gpu_local_lights = self.local_lighting.compute.is_some();
        current
            .clone()
            .with_texture_streaming_resources(config, layout)
            .map(|graph| (SceneFrameGraphPlan::Replace(Box::new(graph)), owners))
            .map_err(|_| invalid())
    }
    /// Render联合图提交后移交；NoRender不调用、不清旧owner，日志仍按原完成规则退休。
    pub(in crate::canvas_wgpu) fn commit_texture_streaming_graph_owners(
        &mut self,
        owners: Vec<ResourceLease>,
    ) {
        assert_eq!(
            owners.len(),
            self.graph.texture_streaming_layout().writes().len()
        );
        assert!(
            owners
                .iter()
                .zip(self.graph.texture_streaming_layout().writes())
                .all(|(owner, texture)| owner.id() == texture.allocation_id
                    && owner.bytes() == texture.logical_bytes)
        );
        self.texture_streaming_graph_owners = owners;
    }
}
fn invalid() -> CanvasRenderError {
    CanvasRenderError::InvalidTextureResidency {
        texture_key: "<streaming-frame-graph>".into(),
        reason: "候选流送新片/重放实际目标无法与联合图同票据配对",
    }
}
fn push(
    writes: &mut Vec<TextureStreamingGraphTexture>,
    owners: &mut Vec<ResourceLease>,
    lease: &ResourceLease,
    extent: [u32; 2],
    mip_count: u32,
    format: wgpu::TextureFormat,
) -> Result<(), CanvasRenderError> {
    let format = match format {
        wgpu::TextureFormat::Rgba8Unorm => MaterialGraphTextureFormat::Rgba8Unorm,
        wgpu::TextureFormat::Rgba8UnormSrgb => MaterialGraphTextureFormat::Rgba8UnormSrgb,
        wgpu::TextureFormat::Rgba16Float => MaterialGraphTextureFormat::Rgba16Float,
        wgpu::TextureFormat::Bc7RgbaUnorm => MaterialGraphTextureFormat::Bc7RgbaUnorm,
        wgpu::TextureFormat::Bc7RgbaUnormSrgb => MaterialGraphTextureFormat::Bc7RgbaUnormSrgb,
        _ => return Err(invalid()),
    };
    let value = TextureStreamingGraphTexture {
        allocation_id: lease.id(),
        logical_bytes: lease.bytes(),
        extent,
        mip_count,
        format,
    };
    if let Some(index) = owners.iter().position(|old| old.same_allocation(lease)) {
        return if writes[index] == value {
            Ok(())
        } else {
            Err(invalid())
        };
    }
    owners.push(lease.clone());
    writes.push(value);
    Ok(())
}
