//! 真实VB/IB+GPU选出的drawrefs+Scene变换表；全Canvas坐标保持原Viewport映射。
use crate::canvas_wgpu::scene::{
    pipeline::passes::CAMERA_DEPTH_CLEAR, resources::geometry_pages::GeometryPages,
};
use crate::canvas_wgpu::{scene::occlusion::state::OcclusionProducer, uploads::FrameUploads};

impl OcclusionProducer {
    /// caller负责按原SceneUniform slot的动态offset绑定；不得用CPU新VP代替实际主图VP。
    #[allow(clippy::too_many_arguments)]
    pub(in crate::canvas_wgpu::scene) fn encode_depth(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        slot: u32,
        scene_group: &wgpu::BindGroup,
        scene_offset: u32,
        geometry: &GeometryPages,
        timestamps: Option<wgpu::RenderPassTimestampWrites<'_>>,
    ) -> u32 {
        if !self.active {
            return 0;
        }
        let index = self
            .frame_views
            .iter()
            .position(|v| v.slot == slot)
            .expect("实际slot来自已提交计划");
        let view = &self.views[index];
        // depth是本Pass真实写；完整HZB/params凭证由随后实际Compute读取时保留。
        uploads.retain_frame_resource(view.leases[0].clone());
        if let Some(catalog) = &self.catalog {
            catalog.retain(uploads, &[2, 3, 4]);
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("HZB当前Opaque实际geometry depth seed"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &view.depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(CAMERA_DEPTH_CLEAR),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: timestamps,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let [x, y, width, height] = self.frame_views[index].rect;
        pass.set_viewport(x as f32, y as f32, width as f32, height as f32, 0.0, 1.0);
        pass.set_scissor_rect(x, y, width, height);
        pass.set_bind_group(0, scene_group, &[scene_offset]);
        let mut draws = 0;
        if let Some(catalog) = &self.catalog {
            let pipelines = self.pipelines.as_ref().unwrap();
            for (bin, item) in catalog.plan.bins.iter().enumerate() {
                let page = catalog.plan.pages[bin];
                // 只核对本Pass真正消费的页；不把aggregate容量当成单Buffer，也不扫全目录。
                assert_eq!(
                    geometry.capacities()[page.0 as usize],
                    catalog.plan.page_capacities[bin]
                );
                geometry.bind(page, &mut pass, uploads);
                let variant = (item.double_sided | (item.mirrored << 1)) as usize;
                pass.set_pipeline(&pipelines.depth[variant]);
                pass.set_bind_group(
                    3,
                    &catalog.draw,
                    &[(bin as u64 * catalog.plan.stride) as u32],
                );
                pass.draw_indexed_indirect(&catalog.buffers[3], bin as u64 * 20);
                draws += 1;
            }
        }
        drop(pass);
        self.mark_recorded();
        draws
    }
}
