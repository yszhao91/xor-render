//! 只借同帧真实HDR/解析Depth；不创建或上传CPU伪造图像。
use super::{uniform::ViewUniform, PreparedScenePost};
use crate::canvas_wgpu::{
    resource_budget::ResourceLease,
    scene::{
        targets::{AttachmentAllocation, AttachmentRole},
        SceneRenderer,
    },
};
use std::{num::NonZeroU64, sync::Arc};
pub(super) struct AuthorPostBindings {
    pub program: PreparedScenePost,
    pub source: wgpu::Texture,
    pub source_lease: ResourceLease,
    pub depth: Arc<AttachmentAllocation>,
    pub output: Arc<AttachmentAllocation>,
    pub uniform: Option<Arc<ViewUniform>>,
    pub groups: Vec<(u32, wgpu::BindGroup)>,
}
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn prepare_author_post_bindings(&mut self, device: &wgpu::Device) {
        let Some(output) = self.author_post.output.clone() else {
            return;
        };
        let targets = self.targets.as_ref().expect("Post计划同版主附件");
        let (source, source_view, source_lease) =
            if let Some(color) = self.temporal_color_bindings() {
                let (texture, view) = color.candidate_color();
                (
                    texture.clone(),
                    view.clone(),
                    color.candidate_color_source().1.clone(),
                )
            } else {
                let hdr = targets
                    .allocation(AttachmentRole::Hdr)
                    .expect("主HDR真实分配");
                (
                    hdr.texture().clone(),
                    hdr.view().clone(),
                    hdr.lease().clone(),
                )
            };
        let depth = targets
            .allocation(AttachmentRole::AuxiliaryDepth)
            .expect("Post有效视图已请求解析深度")
            .clone();
        assert!(
            !source_lease.same_allocation(output.lease())
                && !depth.lease().same_allocation(output.lease()),
            "Post必须读写不同的真实allocation"
        );
        let program = self
            .author_post
            .program
            .as_ref()
            .expect("已发布同次Post程序")
            .clone();
        // 新分配由同次已核AttachmentKey创建；复用项同Owner key完全相等。
        crate::canvas_wgpu::compute::validate_scene_post_inputs(
            &program.program.owner.context,
            &source,
            depth.texture(),
            output.texture(),
            [targets.width, targets.height],
        )
        .expect("计划/创建Owner保证真实附件描述与usage不漂移");
        let uniform = self.author_post.uniform.clone();
        let previous = self.author_post.bindings.take();
        let can_reuse = previous.as_ref().is_some_and(|old| {
            old.program.program.same_owner(&program.program)
                && old.source_lease.same_allocation(&source_lease)
                && old.depth.lease().same_allocation(depth.lease())
                && match (&old.uniform, &uniform) {
                    (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                    (None, None) => true,
                    _ => false,
                }
        });
        let mut groups = if can_reuse {
            previous.unwrap().groups
        } else {
            Vec::new()
        };
        if let Some(layout) = program.program.owner.layouts.first().filter(|_| !can_reuse) {
            // output_slot仍由同一16view计划固定，Uniform offset使用真实Device对齐。
            for slot in 0..if uniform.is_some() { 16u32 } else { 1 } {
                let enabled = uniform
                    .as_ref()
                    .is_none_or(|u| u.rows[slot as usize].is_some());
                if !enabled {
                    continue;
                }
                let entries = program
                    .program
                    .owner
                    .bindings
                    .iter()
                    .map(|b| {
                        let resource = match b.binding {
                            0 => wgpu::BindingResource::TextureView(&source_view),
                            1 => wgpu::BindingResource::TextureView(depth.view()),
                            2 => {
                                let u = uniform.as_ref().expect("View2已获准实际Uniform");
                                wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                    buffer: &u.buffer,
                                    offset: u.stride * u64::from(slot),
                                    size: NonZeroU64::new(xor_asset::SCENE_POST_VIEW_BYTES),
                                })
                            }
                            _ => unreachable!("ScenePost资源目录在共同工厂前已完整验证"),
                        };
                        wgpu::BindGroupEntry {
                            binding: b.binding,
                            resource,
                        }
                    })
                    .collect::<Vec<_>>();
                groups.push((
                    slot,
                    device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("Xor borrowed ScenePost inputs"),
                        layout,
                        entries: &entries,
                    }),
                ));
            }
        }
        self.author_post.bindings = Some(AuthorPostBindings {
            program,
            source,
            source_lease,
            depth,
            output,
            uniform,
            groups,
        });
    }
    pub(in crate::canvas_wgpu::scene) fn author_post_hdr_source(
        &self,
    ) -> Option<(&wgpu::Texture, &ResourceLease)> {
        self.author_post
            .output
            .as_ref()
            .map(|o| (o.texture(), o.lease()))
    }
}
