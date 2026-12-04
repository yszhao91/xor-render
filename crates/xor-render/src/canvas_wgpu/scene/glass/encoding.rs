//! 背景只有实际图Pass写入；独立view/mip usage scope避免同时读写同attachment。
use super::super::{SceneRenderer, targets::FrameTargets};
use crate::{canvas_wgpu::uploads::FrameUploads, production::RenderWorkStats};
impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn prepare_glass_background_bindings(
        &mut self,
        device: &wgpu::Device,
    ) {
        if !self.glass.active {
            return;
        }
        let p = self.glass.program.as_ref().expect("背景两个PSO已联合准入");
        let u = self.glass.uniforms.as_ref().unwrap();
        let d = self.glass.metric.as_ref().unwrap();
        for v in &mut self.glass.views {
            for i in 0..4 {
                if self.pipelines.glass_layouts()[i].is_none() {
                    continue;
                }
                v.bindings[i] = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Xor same-view opaque background"),
                    layout: self.pipelines.glass_background_layout(i),
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&v.background.color_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(&v.background.depth_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Sampler(&p.sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: &u.buffer,
                                offset: 0,
                                size: wgpu::BufferSize::new(32),
                            }),
                        },
                        wgpu::BindGroupEntry {
                            binding: 4,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: &d.buffer,
                                offset: 0,
                                size: wgpu::BufferSize::new(64),
                            }),
                        },
                    ],
                }));
            }
        }
    }
    pub(in crate::canvas_wgpu::scene) fn encode_glass_snapshot(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        targets: &FrameTargets,
    ) -> RenderWorkStats {
        let mut work = RenderWorkStats::default();
        if !self.glass.active {
            return work;
        }
        let p = self.glass.program.as_ref().unwrap();
        let u = self.glass.uniforms.as_ref().unwrap();
        for (row, v) in self.glass.views.iter().enumerate() {
            let b = &v.background;
            for l in &b.leases {
                uploads.retain_frame_resource(l.clone());
            }
            uploads.retain_frame_resource(u.lease.clone());
            targets.retain_resources(uploads);
            let source = targets.glass_source(super::super::targets::AttachmentRole::Hdr);
            encoder.copy_texture_to_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: source.texture(),
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: v.packet.rect[0],
                        y: v.packet.rect[1],
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyTextureInfo {
                    texture: &b.color,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::Extent3d {
                    width: b.extent.width,
                    height: b.extent.height,
                    depth_or_array_layers: 1,
                },
            );
            work.texture_copy_commands += 1;
            work.texture_copy_bytes += u64::from(b.extent.width) * u64::from(b.extent.height) * 8;
            let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Xor opaque depth source"),
                layout: &p.depth_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&targets.depth),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &u.buffer,
                            offset: 0,
                            size: wgpu::BufferSize::new(32),
                        }),
                    },
                ],
            });
            let mut pass = full_pass(encoder, &b.depth_view, "Xor same-view opaque depth");
            pass.set_pipeline(&p.depth);
            pass.set_bind_group(0, &bg, &[(row as u64 * u.stride) as u32]);
            pass.draw(0..3, 0..1);
            work.fullscreen();
            work.pipeline_bind_calls += 1;
            work.resource_bind_calls += 1;
        }
        work
    }
    pub(in crate::canvas_wgpu::scene) fn encode_glass_pyramid(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
    ) -> RenderWorkStats {
        let mut work = RenderWorkStats::default();
        if !self.glass.active {
            return work;
        }
        let p = self.glass.program.as_ref().unwrap();
        for v in &self.glass.views {
            uploads.retain_frame_resource(v.background.leases[0].clone());
            for mip in 1..v.background.extent.mip_count {
                let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Xor previous rough mip only"),
                    layout: &p.pyramid_layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(
                            &v.background.levels[mip as usize - 1],
                        ),
                    }],
                });
                let mut pass = full_pass(
                    encoder,
                    &v.background.levels[mip as usize],
                    "Xor NPOT rough mip",
                );
                pass.set_pipeline(&p.pyramid);
                pass.set_bind_group(0, &bg, &[]);
                pass.draw(0..3, 0..1);
                work.fullscreen();
                work.pipeline_bind_calls += 1;
                work.resource_bind_calls += 1;
            }
        }
        work
    }
}
fn full_pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    label: &str,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}
