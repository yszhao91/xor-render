//! 地形选级复用原LOD同版params/selected票据；不添加第二可见目录。
use super::resources::LodVisibility;
impl LodVisibility {
    pub(in crate::canvas_wgpu::scene) fn terrain_graph_layout(
        &self,
        mask: u32,
    ) -> Result<
        Option<std::sync::Arc<crate::production::TerrainGraphLayout>>,
        crate::canvas_wgpu::CanvasRenderError,
    > {
        self.terrain
            .as_ref()
            .map(|t| t.graph_layout(mask))
            .transpose()
    }
    pub(in crate::canvas_wgpu::scene) fn bind_terrain(
        &mut self,
        device: &wgpu::Device,
        program: &std::sync::Arc<crate::canvas_wgpu::scene::terrain::TerrainPrograms>,
        input: super::LodInputBuffers<'_>,
    ) {
        if let Some(terrain) = &mut self.terrain {
            terrain.bind(
                device,
                program,
                input,
                crate::canvas_wgpu::scene::terrain::bindings::TerrainLodInputs {
                    sources: &self.sources,
                    errors: &self.errors,
                    selected: &self.selected,
                    params: &self.params,
                    leases: [
                        &self.leases[0],
                        &self.leases[1],
                        &self.leases[3],
                        &self.leases[7],
                    ],
                },
            );
        }
    }
    pub(in crate::canvas_wgpu::scene) fn encode_terrain(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut crate::canvas_wgpu::uploads::FrameUploads<'_>,
        view: u32,
        limit: u32,
    ) -> crate::production::RenderWorkStats {
        self.terrain.as_ref().map_or_else(Default::default, |t| {
            t.encode(encoder, uploads, view, self.layout.stride, limit)
        })
    }
}
