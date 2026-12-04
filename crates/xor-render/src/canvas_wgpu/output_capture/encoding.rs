//! Copy只读取实际已完成的同帧附件；选择性请求不会凭空生成AOV。
use super::{CanvasCaptureError as Error, CanvasFrameCapture, layout::Plane};
use crate::canvas_wgpu::{WgpuCanvasOutputConsumer, WgpuCanvasSurfaceOutput};
use crate::production::{OutputCaptureGraphCopy, OutputCaptureGraphLayout, OutputCaptureGraphRole};
impl WgpuCanvasOutputConsumer for CanvasFrameCapture {
    fn needs_view_metadata(&self) -> bool {
        true
    }
    fn bind_frame_graph(
        &mut self,
        graph: &crate::production::CompiledProductionGraph,
        config: crate::production::ProductionRendererConfig,
    ) {
        self.source_graph = Some((graph.clone(), config));
    }
    fn encode(
        &mut self,
        _device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        outputs: &[WgpuCanvasSurfaceOutput<'_>],
    ) {
        let mut state = self.owner.encoded.lock().expect("私有捕获状态锁");
        let Some(output) = outputs
            .iter()
            .find(|v| v.metadata.view_id == self.request.view_id)
        else {
            state.error = Some("本帧没有有效捕获视图");
            return;
        };
        if state.surface
            || output.metadata.rect != self.request.rect
            || output.metadata.target_extent != self.request.target_extent
        {
            state.error = Some("捕获区域或帧重复");
            return;
        }
        let textures = [
            None,
            output.linear_hdr_texture(),
            output.depth_texture(),
            output.normal_roughness_texture(),
            output.object_id_texture(),
        ];
        for (i, texture) in textures.iter().enumerate().skip(1) {
            if self.layout.planes[i].is_some() && texture.is_none() {
                state.error = Some("选定真实附件缺失");
                return;
            }
        }
        state.metadata = Some(output.metadata.clone());
        if self.request.channels.object_id {
            let Some(ids) = output.source_objects else {
                state.error = Some("对象ID缺同版目录");
                return;
            };
            state.ids = Some(ids.clone());
            state
                .source_leases
                .push(output.identity_lease.expect("ID实际票据").clone());
        }
        for (i, texture) in textures.into_iter().enumerate().skip(1) {
            if let Some(plane) = self.layout.planes[i] {
                copy(
                    encoder,
                    texture.expect("选定附件"),
                    &self.owner.buffer,
                    plane,
                    &self.request,
                );
                let lease = if i == 1 {
                    output.linear_hdr.expect("实际Post来源").1
                } else {
                    output.aov_leases[i - 2].expect("实际辅助票据")
                };
                state.source_leases.push(lease.clone());
            }
        }
        state.surface = true;
    }
}
impl CanvasFrameCapture {
    pub(super) fn encode_sdr(&mut self, encoder: &mut wgpu::CommandEncoder) {
        if let Some(plane) = self.layout.planes[0] {
            copy(
                encoder,
                &self.owner.output,
                &self.owner.buffer,
                plane,
                &self.request,
            );
        }
        self.owner.encoded.lock().expect("私有捕获状态锁").sdr = true;
    }
    pub(super) fn finish_graph(&mut self) -> Result<(), Error> {
        let mut state = self.owner.encoded.lock().expect("私有捕获状态锁");
        if let Some(reason) = state.error {
            return Err(Error::Invalid(reason));
        }
        let (graph, config) = self
            .source_graph
            .take()
            .ok_or(Error::Invalid("缺同帧生产图"))?;
        let mut source_index = usize::from(self.request.channels.object_id);
        let mut copies = Vec::with_capacity(5);
        for (i, plane) in self.layout.planes.iter().enumerate() {
            let Some(p) = plane else {
                continue;
            };
            let lease = if i == 0 {
                &self.owner.output_lease
            } else {
                let l = &state.source_leases[source_index];
                source_index += 1;
                l
            };
            copies.push(OutputCaptureGraphCopy {
                role: OutputCaptureGraphRole::ALL[i],
                source_allocation_id: lease.id(),
                source_bytes: lease.bytes(),
                source_extent: self.request.target_extent,
                rect: [
                    self.request.rect.x,
                    self.request.rect.y,
                    self.request.rect.width,
                    self.request.rect.height,
                ],
                mip_level: 0,
                array_layer: 0,
                buffer_offset: p.gpu_offset,
                bytes_per_row: p.padded_row,
                bytes_per_texel: p.bpp,
            });
        }
        let layout =
            OutputCaptureGraphLayout::new(self.owner.gpu_lease.id(), self.layout.gpu_bytes, copies)
                .map_err(|_| Error::Invalid("真实Copy目录不合法"))?;
        state.graph = Some(
            graph
                .with_output_capture_resources(config, layout)
                .map_err(Error::Graph)?,
        );
        Ok(())
    }
}
fn copy(
    encoder: &mut wgpu::CommandEncoder,
    texture: &wgpu::Texture,
    buffer: &wgpu::Buffer,
    p: Plane,
    r: &super::CanvasCaptureRequest,
) {
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d {
                x: r.rect.x,
                y: r.rect.y,
                z: 0,
            },
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: p.gpu_offset,
                bytes_per_row: Some(p.padded_row),
                rows_per_image: Some(r.rect.height),
            },
        },
        wgpu::Extent3d {
            width: r.rect.width,
            height: r.rect.height,
            depth_or_array_layers: 1,
        },
    );
}
